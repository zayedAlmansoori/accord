use super::*;
use anyhow::Result;
use secure::*;
use serde_json::json;
use std::fs;
use std::time::{Duration, Instant};
#[test]
fn one_time_and_expiry() -> Result<()> {
    let k = key();
    let ctx = "v6/room/member/1/4/reply";
    let packet = seal(&k, ctx, &json!("ocean"))?;
    let mut gate = Once(
        Some(k.clone()),
        ctx.into(),
        Instant::now() + Duration::from_secs(1),
    );
    assert_eq!(gate.receive(&packet)?, "ocean");
    assert!(gate.receive(&packet).is_err());
    assert!(Once(Some(k), ctx.into(), Instant::now())
        .receive(&packet)
        .is_err());
    Ok(())
}
#[test]
fn no_fallback_or_cross_delivery() -> Result<()> {
    let k = key();
    let ctx = "v6/room/member/1/4/reply";
    let packet = seal(&k, ctx, &json!("ocean"))?;
    let later = Instant::now() + Duration::from_secs(3);
    for (from, to) in [
        ("room", "another"),
        ("member", "other"),
        ("reply", "request"),
        ("1/4", "2/4"),
        ("1/4", "1/5"),
    ] {
        assert!(Once(Some(k.clone()), ctx.replace(from, to), later)
            .receive(&packet)
            .is_err());
    }
    for invalid in ["ocean", "{}", "A6.00", &packet[..packet.len() - 2]] {
        assert!(Once(Some(k.clone()), ctx.into(), later)
            .receive(invalid)
            .is_err());
    }
    assert!(Once(Some(key()), ctx.into(), later)
        .receive(&packet)
        .is_err());
    Ok(())
}
#[test]
fn restart_and_journal_integrity() -> Result<()> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("ACCORD6_UNIT_TEST_CHILD").is_none() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
        let status = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "tests::restart_and_journal_integrity"])
            .env("ACCORD6_UNIT_TEST_CHILD", "1")
            .env(crate::linux::ENV, dir.path().join("unit.key"))
            .status()?;
        assert!(status.success());
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    crate::linux::init()?;
    let d = tempfile::tempdir()?;
    let folder = d.path().join("test");
    let path = folder.join("room.a6");
    let mut v = Vault::create(&folder)?;
    v.append(json!("ocean"))?;
    v.append(json!({"color":"amber"}))?;
    drop(v);
    assert!(Vault::create(&folder).is_err());
    let raw = fs::read_to_string(&path)?;
    assert!(!raw.contains("ocean") && !raw.contains("amber"));
    assert_eq!(history(&path)?[1]["color"], "amber");
    for change in 0..4 {
        let mut data: serde_json::Value = serde_json::from_str(&raw)?;
        let list = data["records"].as_array_mut().unwrap();
        match change {
            0 => list.reverse(),
            1 => {
                list.pop();
            }
            2 => list.push(list[0].clone()),
            _ => {
                data["end"] = json!("A6.ff");
            }
        }
        fs::write(&path, data.to_string())?;
        assert!(history(&path).is_err());
    }
    Ok(())
}
