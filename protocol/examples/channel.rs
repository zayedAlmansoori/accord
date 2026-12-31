//! A host provisions a fresh channel, then passes one end to each trusted adapter.
use accord_protocol::packet::{pair, Grant, Kind, OVERHEAD};
use anyhow::{ensure, Result};
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    use Kind::*;
    let submit = Grant::default()
        .allow(Job)
        .allow(Binary)
        .allow(Chat)
        .allow(Cancel);
    let reply = Grant::default()
        .allow(Progress)
        .allow(Kind::Result)
        .allow(Chat);
    let (mut client, mut worker) = pair(submit, reply, Instant::now() + Duration::from_secs(10));
    let mut wire = client.seal(Job, b"count bytes")?;
    let bytes: Vec<u8> = (0..=255).cycle().take(65536).collect();
    let frame = client.seal(Binary, &bytes)?;
    ensure!(frame.len() == bytes.len() + OVERHEAD);
    wire.extend(frame);
    let mut reader = wire.as_slice();
    let job = worker.read_from(&mut reader)?;
    ensure!(job.kind() == Job && job.payload() == b"count bytes");
    let file = worker.read_from(&mut reader)?;
    ensure!(file.kind() == Binary && file.payload() == bytes);
    let count = (file.payload().len() as u64).to_be_bytes();
    let reply = client.open(worker.seal(Kind::Result, &count)?)?;
    ensure!(reply.kind() == Kind::Result && reply.payload() == count);
    println!(
        "Verified {} bytes with {} bytes of framing",
        bytes.len(),
        OVERHEAD
    );
    Ok(())
}
