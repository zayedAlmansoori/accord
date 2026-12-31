//! Feed one stream per incident. Values are optional numeric severity levels.
use std::io::BufRead;
fn main() -> anyhow::Result<()> {
    let mut alarm = accord_gateway::assurance::Incident::default();
    for line in std::io::stdin().lock().lines() {
        let level: Option<u8> = serde_json::from_str(&line?)?;
        let event = alarm.update(level);
        println!(
            "{}",
            serde_json::json!({"notify":event,"active":alarm.level()})
        );
    }
    Ok(())
}
