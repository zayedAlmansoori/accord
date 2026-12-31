//! Local trusted dispatcher. Only the host supplies client configurations.
use accord_gateway::transport;
use accord_protocol::secure;
use anyhow::{ensure, Result};
use serde_json::Value;
use std::{
    io::{self, Read},
    time::{Duration, Instant},
};
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("gateway") {
        return transport::gateway();
    }
    let mut raw = Vec::new();
    io::stdin().take(262145).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 262144, "request too large");
    let request: Value = serde_json::from_slice(&raw)?;
    let cfg = &request["config"];
    transport::validate(cfg)?;
    let dir = tempfile::tempdir()?;
    let id = secure::digest(&raw);
    let response = transport::call(
        cfg,
        &format!("v6/expert/{id}"),
        &request["prompt"],
        &dir.path().join("stop"),
        Instant::now() + Duration::from_secs(200),
    )?;
    println!("{}", serde_json::to_string(&response)?);
    Ok(())
}
