//! Opt-in receipts for one job per authenticated packet pair. The trusted
//! adapter sends Received after admission and Generated only on a terminal
//! provider event. A lost receipt never authorizes another side effect.
use crate::{
    packet::{Kind, Message},
    secure::digest,
};
use anyhow::{ensure, Result};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unknown,
    Received,
    Generated,
    Rejected,
    Verified,
}
pub struct Receipt {
    start: Instant,
    state: State,
    fingerprint: Option<String>,
    received: Option<Duration>,
    generated: Option<Duration>,
    finished: Option<Duration>,
}
pub const RECEIVED: &[u8] = b"accord.received/1";
pub fn generated(body: &[u8]) -> Vec<u8> {
    format!("accord.generated/1:{}", digest(body)).into_bytes()
}
impl Default for Receipt {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            state: State::Unknown,
            fingerprint: None,
            received: None,
            generated: None,
            finished: None,
        }
    }
}
impl Receipt {
    pub fn state(&self) -> State {
        self.state
    }
    pub fn elapsed(&self) -> [Option<Duration>; 3] {
        [self.received, self.generated, self.finished]
    }
    /// Invalid ordering terminates this job. Never substitute model-authored
    /// progress text for the adapter's dedicated Progress packets.
    pub fn progress(&mut self, m: &Message) -> Result<()> {
        ensure!(
            matches!(self.state, State::Unknown | State::Received),
            "unexpected progress"
        );
        let old = self.state;
        self.state = State::Rejected;
        ensure!(m.kind() == Kind::Progress, "expected progress");
        if old == State::Unknown {
            ensure!(m.payload() == RECEIVED, "missing receipt");
            self.received = Some(self.start.elapsed());
            self.state = State::Received;
        } else {
            let hash = std::str::from_utf8(m.payload())?
                .strip_prefix("accord.generated/1:")
                .ok_or_else(|| anyhow::anyhow!("missing generation"))?;
            ensure!(
                hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid digest"
            );
            self.fingerprint = Some(hash.into());
            self.generated = Some(self.start.elapsed());
            self.state = State::Generated;
        }
        Ok(())
    }
    /// A trusted application verifier is mandatory even with an intact body.
    pub fn finish(&mut self, m: &Message, verify: impl FnOnce(&[u8]) -> bool) -> Result<()> {
        ensure!(
            !matches!(self.state, State::Rejected | State::Verified),
            "terminal receipt"
        );
        let ready = self.state == State::Generated;
        self.state = State::Rejected;
        self.finished = Some(self.start.elapsed());
        ensure!(
            ready && m.kind() == Kind::Result && !m.payload().is_empty(),
            "incomplete"
        );
        ensure!(
            self.fingerprint.as_deref() == Some(digest(m.payload()).as_str()),
            "changed result"
        );
        ensure!(verify(m.payload()), "unverified");
        self.state = State::Verified;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{pair, Grant};
    #[test]
    fn substitution_and_order() -> Result<()> {
        let (mut tx, mut rx) = pair(
            Grant::default().allow(Kind::Progress).allow(Kind::Result),
            Grant::default(),
            Instant::now() + Duration::from_secs(3),
        );
        let mut send = |kind, b: &[u8]| rx.open(tx.seal(kind, b)?);
        let mut r = Receipt::default();
        assert!(r
            .progress(&send(Kind::Progress, &generated(b"ok"))?)
            .is_err());
        assert_eq!(r.state(), State::Rejected);
        let mut r = Receipt::default();
        r.progress(&send(Kind::Progress, RECEIVED)?)?;
        assert_eq!(r.state(), State::Received);
        r.progress(&send(Kind::Progress, &generated(b"ok"))?)?;
        assert!(r.finish(&send(Kind::Result, b"no")?, |_| true).is_err());
        assert!(r.finish(&send(Kind::Result, b"ok")?, |_| true).is_err());
        assert!(r.elapsed().iter().all(Option::is_some));
        Ok(())
    }
}
