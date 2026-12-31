//! One JSON pair per review, encoded as true, false or null per peer.
//! The caller owns identity checks, grading and separation from promotion.
use accord_gateway::assurance::Coverage;
use std::io::BufRead;
fn main() -> anyhow::Result<()> {
    let (mut complete, mut failed, mut missing) = (0, 0, 0);
    for line in std::io::stdin().lock().lines() {
        let pair: [Option<bool>; 2] = serde_json::from_str(&line?)?;
        let row = Coverage::evaluate(pair);
        if row.complete() {
            complete += 1
        } else if row.missing > 0 {
            missing += 1
        } else {
            failed += 1
        }
    }
    println!(
        "{}",
        serde_json::json!({"complete":complete,"missing":missing,"failed":failed})
    );
    Ok(())
}
