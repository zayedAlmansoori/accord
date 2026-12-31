//! Offline process-level checks for the adapter contract and session cleanup.
use accord_gateway::transport;
use accord_protocol::handshake::Format::*;
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    env, fs, io,
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("gateway") => return transport::gateway(),
        Some("open") => println!("{}", json!({"id":"fixture","access":"read"})),
        Some("close") => fs::write(&args[2], b"closed")?,
        Some("answer") => {
            fs::write(&args[2], b"ran")?;
            let input: Value = serde_json::from_reader(io::stdin())?;
            ensure!(input["question"] == "six times seven");
            println!(
                "{}",
                json!({"route":{"origin":"fixture","name":"calculator"},"answer":"{\"value\":42}"})
            );
        }
        None => run()?,
        _ => anyhow::bail!("unexpected fixture"),
    }
    Ok(())
}
fn run() -> Result<()> {
    let exe = env::current_exe()?;
    for case in [
        "success",
        "wrong-provider",
        "wrong-model",
        "wrong-policy",
        "cancelled",
        "bad-format",
    ] {
        let dir = tempfile::tempdir()?;
        let ran = dir.path().join("ran");
        let closed = dir.path().join("closed");
        let stop = dir.path().join("stop");
        let mut config = json!({
            "kind":"json","body":{"question":"{prompt}"},"path":["answer"],
            "argv":[exe,"answer",ran],
            "open":{"argv":[exe,"open"],"id":"id","body":{},"expect":{"access":"read"}},
            "close":[exe,"close",closed],
            "binding":{"runtime":"sample","provider":"fixture","model":"calculator",
                       "provider_pointer":"/route/origin","model_pointer":"/route/name"}
        });
        match case {
            "wrong-provider" => config["binding"]["provider"] = json!("other"),
            "wrong-model" => config["binding"]["model"] = json!("other"),
            "wrong-policy" => config["open"]["expect"]["access"] = json!("write"),
            "cancelled" => fs::write(&stop, b"stop")?,
            _ => {}
        }
        let input = if case == "bad-format" {
            json!(42)
        } else {
            json!("six times seven")
        };
        let answer = transport::negotiated(
            &config,
            "v6/test",
            &input,
            &stop,
            Instant::now() + Duration::from_secs(5),
            (Text, Json),
        );
        if case == "success" {
            let (result, receipt) = answer?;
            ensure!(result == json!({"value":42}));
            ensure!(receipt["runtime"] == "sample" && receipt["response"] == "json");
        } else {
            ensure!(answer.is_err(), "{case} accepted");
        }
        ensure!(
            ran.exists() == matches!(case, "success" | "wrong-provider" | "wrong-model"),
            "{case} execution"
        );
        ensure!(
            closed.exists() == (!matches!(case, "cancelled" | "bad-format")),
            "{case} cleanup"
        );
        println!("passed {case}");
    }
    Ok(())
}
