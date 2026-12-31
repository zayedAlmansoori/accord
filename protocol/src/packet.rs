//! One job, two trusted local adapters. Workers receive only decoded payloads.
use crate::secure::key;
use anyhow::{anyhow, ensure, Result};
use chacha20poly1305::{AeadInPlace, ChaCha20Poly1305, KeyInit};
use std::{io::Read, time::Instant};
use zeroize::Zeroizing;

const HEADER: usize = 16;
const TAG: usize = 16;
pub const OVERHEAD: usize = HEADER + 1 + TAG;
pub const MAX_PAYLOAD: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Chat = 1,
    Binary = 2,
    Job = 3,
    Progress = 4,
    Result = 5,
    Cancel = 6,
}

impl TryFrom<u8> for Kind {
    type Error = anyhow::Error;
    fn try_from(v: u8) -> Result<Self> {
        use Kind::*;
        [Chat, Binary, Job, Progress, Result, Cancel]
            .into_iter()
            .find(|k| *k as u8 == v)
            .ok_or_else(|| anyhow!("unknown packet type"))
    }
}

/// Empty means deny all. This grants message delivery only, never tool access.
#[derive(Clone, Copy, Default)]
pub struct Grant(u8);
impl Grant {
    pub fn allow(self, kind: Kind) -> Self {
        Self(self.0 | (1 << kind as u8))
    }
    fn check(self, kind: Kind) -> Result<()> {
        ensure!(self.0 & (1 << kind as u8) != 0, "packet denied");
        Ok(())
    }
}

struct Direction {
    cipher: ChaCha20Poly1305,
    next: u64,
    grant: Grant,
}

pub struct Endpoint {
    tx: Direction,
    rx: Direction,
    expires: Instant,
}

/// Create fresh, non-cloneable endpoints. One pair represents exactly one job.
/// Never duplicate live endpoint state across a process fork or snapshot.
pub fn pair(a_to_b: Grant, b_to_a: Grant, expires: Instant) -> (Endpoint, Endpoint) {
    let direction = |grant| {
        let secret = key();
        let make = || Direction {
            cipher: ChaCha20Poly1305::new((&*secret).into()),
            next: 0,
            grant,
        };
        (make(), make())
    };
    let (at, br) = direction(a_to_b);
    let (bt, ar) = direction(b_to_a);
    (
        Endpoint {
            tx: at,
            rx: ar,
            expires,
        },
        Endpoint {
            tx: bt,
            rx: br,
            expires,
        },
    )
}

/// Authenticated message. The backing buffer is wiped on drop.
pub struct Message {
    kind: Kind,
    bytes: Zeroizing<Vec<u8>>,
}
impl Message {
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn payload(&self) -> &[u8] {
        &self.bytes[HEADER + 1..]
    }
}

fn length(header: &[u8], expected: u64) -> Result<usize> {
    ensure!(
        header.len() == HEADER && &header[..4] == b"ACB1",
        "bad header"
    );
    let len = u32::from_be_bytes(header[4..8].try_into()?) as usize;
    ensure!(len <= MAX_PAYLOAD, "packet too large");
    ensure!(
        header[8..] == expected.to_be_bytes() && expected < u64::MAX,
        "unexpected sequence"
    );
    Ok(len + OVERHEAD)
}

impl Endpoint {
    /// Keep the ciphertext until delivery. Retransmit those bytes verbatim.
    pub fn seal(&mut self, kind: Kind, payload: &[u8]) -> Result<Vec<u8>> {
        ensure!(Instant::now() < self.expires, "channel expired");
        self.tx.grant.check(kind)?;
        ensure!(payload.len() <= MAX_PAYLOAD, "packet too large");
        let seq = self.tx.next;
        self.tx.next = seq
            .checked_add(1)
            .ok_or_else(|| anyhow!("channel exhausted"))?;
        let mut frame = Vec::with_capacity(payload.len() + OVERHEAD);
        frame.extend_from_slice(b"ACB1");
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&seq.to_be_bytes());
        frame.push(kind as u8);
        frame.extend_from_slice(payload);
        let (head, body) = frame.split_at_mut(HEADER);
        // The final 12 header bytes contain length and a unique per-key sequence.
        let tag = self
            .tx
            .cipher
            .encrypt_in_place_detached((&head[4..]).into(), head, body)
            .map_err(|_| anyhow!("packet encryption failed"))?;
        frame.extend_from_slice(&tag);
        Ok(frame)
    }

    /// Authenticate before dispatch. Only successful delivery advances the receiver.
    pub fn open(&mut self, frame: Vec<u8>) -> Result<Message> {
        ensure!(Instant::now() < self.expires, "channel expired");
        ensure!(
            (OVERHEAD..=MAX_PAYLOAD + OVERHEAD).contains(&frame.len()),
            "bad packet size"
        );
        ensure!(
            length(&frame[..HEADER], self.rx.next)? == frame.len(),
            "bad packet length"
        );
        let mut bytes = Zeroizing::new(frame);
        let end = bytes.len() - TAG;
        let (data, tag) = bytes.split_at_mut(end);
        let (head, body) = data.split_at_mut(HEADER);
        self.rx
            .cipher
            .decrypt_in_place_detached((&head[4..]).into(), head, body, (&*tag).into())
            .map_err(|_| anyhow!("packet authentication failed"))?;
        let kind = Kind::try_from(body[0])?;
        self.rx.grant.check(kind)?;
        bytes.truncate(end);
        self.rx.next += 1;
        Ok(Message { kind, bytes })
    }

    /// One bounded record. The host must set I/O deadlines and close a broken stream.
    pub fn read_from(&mut self, input: &mut impl Read) -> Result<Message> {
        ensure!(Instant::now() < self.expires, "channel expired");
        let mut head = [0u8; HEADER];
        input.read_exact(&mut head)?;
        let mut frame = vec![0; length(&head, self.rx.next)?];
        frame[..HEADER].copy_from_slice(&head);
        input.read_exact(&mut frame[HEADER..])?;
        self.open(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn channel() -> (Endpoint, Endpoint) {
        pair(
            Grant::default().allow(Kind::Binary),
            Grant::default().allow(Kind::Result),
            Instant::now() + Duration::from_secs(60),
        )
    }

    #[test]
    fn role_checks_apply_at_both_ends() -> Result<()> {
        let (mut a, mut b) = channel();
        assert!(a.seal(Kind::Result, b"").is_err());
        assert!(b.seal(Kind::Job, b"").is_err());
        let frame = a.seal(Kind::Binary, b"blob")?;
        b.rx.grant = Grant::default();
        assert!(b.open(frame).is_err());
        assert_eq!(b.rx.next, 0);
        Ok(())
    }

    #[test]
    fn replay_order_direction_and_job_isolation() -> Result<()> {
        let (mut a, mut b) = channel();
        let (_, mut other) = channel();
        let first = a.seal(Kind::Binary, b"first")?;
        let second = a.seal(Kind::Binary, b"second")?;
        assert!(other.open(first.clone()).is_err());
        assert!(a.open(first.clone()).is_err());
        assert!(b.open(second.clone()).is_err());
        assert_eq!(b.open(first.clone())?.payload(), b"first");
        assert!(b.open(first).is_err());
        assert_eq!(b.open(second)?.payload(), b"second");
        assert_eq!(a.open(b.seal(Kind::Result, b"done")?)?.kind(), Kind::Result);
        Ok(())
    }

    #[test]
    fn every_byte_is_checked_and_truncation_fails() -> Result<()> {
        let (mut a, mut b) = channel();
        let packet = a.seal(Kind::Binary, b"example")?;
        for i in 0..packet.len() {
            let mut altered = packet.clone();
            altered[i] ^= 1;
            assert!(b.open(altered).is_err());
            assert!(b.read_from(&mut &packet[..i]).is_err());
        }
        let mut extended = packet.clone();
        extended.push(0);
        assert!(b.open(extended).is_err());
        assert_eq!(b.open(packet)?.payload(), b"example");
        Ok(())
    }

    #[test]
    fn limits_expiry_and_counter_exhaustion() -> Result<()> {
        let (mut a, mut b) = channel();
        assert!(a.seal(Kind::Binary, &vec![0; MAX_PAYLOAD + 1]).is_err());
        let mut head = *b"ACB1............";
        head[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        head[8..].fill(0);
        assert!(b.read_from(&mut &head[..]).is_err());
        let frame = a.seal(Kind::Binary, b"")?;
        b.expires = Instant::now();
        assert!(b.open(frame).is_err());
        assert!(b.seal(Kind::Result, b"").is_err());
        a.tx.next = u64::MAX;
        assert!(a.seal(Kind::Binary, b"").is_err());
        Ok(())
    }

    #[test]
    fn consecutive_raw_records() -> Result<()> {
        let (mut a, mut b) = channel();
        let payload: Vec<u8> = (0..=255).cycle().take(65536).collect();
        let mut stream = a.seal(Kind::Binary, &payload)?;
        assert_eq!(stream.len(), payload.len() + OVERHEAD);
        stream.extend(a.seal(Kind::Binary, b"")?);
        let mut reader = stream.as_slice();
        assert_eq!(b.read_from(&mut reader)?.payload(), payload);
        assert_eq!(b.read_from(&mut reader)?.payload(), b"");
        assert!(reader.is_empty());
        Ok(())
    }
}
