//! Trusted local JSONL host for the budget benchmark. Never expose as a service.
use accord_protocol::{
    budget::*,
    handshake::{Format, Profile},
    secure::{digest, key},
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, BufRead, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

fn number(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().context("missing count")
}
fn emit(v: Value) -> Result<()> {
    println!("{v}");
    io::stdout().flush()?;
    Ok(())
}
fn main() -> Result<()> {
    let root = PathBuf::from(env::args().nth(1).context("private profile folder")?);
    let mut lines = io::stdin().lock().lines();
    while let Some(line) = lines.next() {
        let v: Value = serde_json::from_str(&line?)?;
        let epoch = v["epoch"].as_str().context("epoch")?;
        let class = v["class"].as_str().context("class")?;
        let limits = Limits {
            context: number(&v, "context")?,
            input: number(&v, "input_cap")?,
            output: number(&v, "max")?,
            overhead: number(&v, "overhead")?,
            minimum: number(&v, "min")?,
        };
        let path = root.join(digest(serde_json::to_string(&(epoch, class))?.as_bytes()));
        let load = || History::load(&path, epoch, class, limits.clone());
        let mut h = load()?;
        let body = &v["body"];
        let count = number(&v, "tokens")?;
        let plan = h.plan(count, body)?;
        let f = plan.forecast();
        let mut out =
            json!({"point":f.point,"reserve":f.reserve,"samples":f.samples,"grant":plan.grant()});
        if v["mode"] == "replay" {
            if let Some(n) = v["observed"].as_u64() {
                h.observe(n, v["truncated"] == true)?;
                h.save(&path)?;
            }
            emit(out)?;
            continue;
        }
        let profile = Profile {
            runtime: "messages".into(),
            policy: "read-only".into(),
            identity: None,
            request: Format::Json,
            response: Format::Json,
            max_request: 3999000,
            max_response: 131072,
            timeout_seconds: 30,
        };
        let k = key();
        let end = Instant::now() + Duration::from_secs(30);
        let (pending, frame) = hello(k.clone(), "test", profile.clone(), plan, end)?;
        let (receiver, ack) = accept(k, "test", &frame, profile, &load()?, end)?;
        match pending.confirm(&ack)? {
            Decision::Compact => {
                ensure!(receiver.is_none());
                out["action"] = json!("compact");
                emit(out)?;
            }
            Decision::Send(ready) => {
                let (waiting, frame) = ready.job(body)?;
                // The same trusted local host reuses its exact count for the
                // digest-bound prompt. Independent adapters can retokenize.
                let (responder, request, grant) = receiver
                    .context("missing receiver")?
                    .job(&frame, |_| Ok(count))?;
                emit(json!({"action":"dispatch","body":request,"grant":grant}))?;
                let raw: Value = serde_json::from_str(&lines.next().context("lost driver")??)?;
                let result = waiting.finish(&responder.result(&raw)?)?;
                if result["prompt_tokens"] == count && result["verified"] == true {
                    let n = number(&result, "generated")?;
                    ensure!(n <= grant, "over grant");
                    h.observe(n, false)?;
                    h.save(&path)?;
                } else if result["truncated"] == true {
                    h.observe(0, true)?;
                    h.save(&path)?;
                }
                out["action"] = json!("result");
                out["result"] = result;
                emit(out)?;
            }
        }
    }
    Ok(())
}
