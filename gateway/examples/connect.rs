//! Local host input only. The trusted adapter configuration contains commands.
//! Never accept the configuration from a model or an untrusted caller.
use accord_gateway::transport;
use accord_protocol::handshake::Format;
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, Read},
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("gateway") {
        return transport::gateway();
    }
    let input: Value = serde_json::from_reader(io::stdin().lock().take(8_388_609))?;
    let dir = tempfile::tempdir()?;
    let parse = |s: &Value| -> Result<Format> {
        Ok(match s.as_str() {
            Some("text") => Format::Text,
            Some("json") => Format::Json,
            _ => anyhow::bail!("choose text or json"),
        })
    };
    let request = parse(&input["format"])?;
    let response = input
        .get("response")
        .map(parse)
        .transpose()?
        .unwrap_or(request);
    let start = Instant::now();
    let (answer, receipt) = transport::negotiated(
        &input["config"],
        "v6/check",
        &input["prompt"],
        &dir.path().join("STOP"),
        start + Duration::from_secs(308),
        (request, response),
    )?;
    ensure!(receipt["session"].is_string(), "missing receipt");
    println!(
        "{}",
        json!({"receipt":receipt,"result":answer,"total_us":start.elapsed().as_micros() as u64})
    );
    Ok(())
}
