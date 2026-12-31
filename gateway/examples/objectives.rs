//! Pipe a trusted host adapter JSON on stdin. No client configuration is logged.
use accord_gateway::transport;
use accord_protocol::{handshake::Format::Text, objective::*};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    env, io,
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("gateway") {
        return transport::gateway();
    }
    let c: Value = serde_json::from_reader(io::stdin().lock())?;
    transport::validate(&c)?;
    ensure!(c["timeout"] == 180);
    let root = tempfile::tempdir()?;
    let stop = root.path().join("STOP");
    let cases = [
        (
            "What is seventeen multiplied by twenty-three? Reply with decimal digits only.",
            (17 * 23).to_string(),
        ),
        (
            "Read these records: A=74, B=93, A=52. Return only the most recent value of A.",
            "52".to_string(),
        ),
        (
            "Count distinct integers in [8,2,2,9,8,4,9]. Reply only with the count in digits.",
            "4".to_string(),
        ),
    ];
    let mut success = 0;
    for (id, (question, expected)) in cases.iter().enumerate() {
        let mut receipts = vec![];
        let end = Instant::now() + Duration::from_secs(360);
        // Budget unit for this smoke is serialized bytes at the local gateway.
        // No inference context size is inferred from this transport check.
        let prompt = json!(question);
        let bytes = serde_json::to_vec(&prompt)?.len() as u64;
        let report = resolve(
            Access::ReadOnly,
            end,
            || stop.try_exists().unwrap_or(true),
            |_| Plan {
                epoch: "gateway-v1".into(),
                measured_epoch: "gateway-v1".into(),
                advertised: None,
                verified: Some(131072),
                input: bytes,
                output: 32,
                supported: true,
                clear: true,
            },
            |_, attempt| {
                let result = transport::negotiated(
                    &c,
                    &format!("v6/smoke/{id}/{attempt}"),
                    &prompt,
                    &stop,
                    end.min(Instant::now() + Duration::from_secs(180)),
                    (Text, Text),
                );
                match result {
                    Ok((Value::String(s), receipt)) => {
                        receipts.push(
                            json!({"identity":receipt["identity"],"runtime":receipt["runtime"]}),
                        );
                        Reply::Complete(s)
                    }
                    _ => Reply::Lost,
                }
            },
            |s| s.trim() == expected,
        );
        success += usize::from(report.status == Status::Verified);
        println!(
            "{}",
            json!({"case":id,"sends":report.sends,"status":format!("{:?}",report.status),
            "issues":format!("{:?}",report.issues),"receipts":receipts})
        );
    }
    ensure!(success == cases.len(), "unverified objectives");
    Ok(())
}
