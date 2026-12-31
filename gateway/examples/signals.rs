//! Read metadata only. Supply a JSON object with last log and trace timestamps
//! (Unix seconds) and the maximum acceptable silence. Missing is never healthy.
use accord_gateway::assurance::{freshness, Health};
use anyhow::{ensure, Result};
use std::io::BufRead;
fn main() -> Result<()> {
    for line in std::io::stdin().lock().lines() {
        let v: serde_json::Value = serde_json::from_str(&line?)?;
        let n = |k: &str| v[k].as_u64().ok_or_else(|| anyhow::anyhow!("invalid time"));
        let now = n("now")?;
        let limit = n("limit")?;
        ensure!(limit > 0);
        let log = freshness(now, v["log"].as_u64(), limit);
        let trace = freshness(now, v["trace"].as_u64(), limit);
        println!(
            "{}",
            serde_json::json!({"log":format!("{log:?}"),"trace":format!("{trace:?}"),"both":log==Health::Fresh && trace==Health::Fresh})
        );
    }
    Ok(())
}
