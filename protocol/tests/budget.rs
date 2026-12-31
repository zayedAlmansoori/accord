use accord_protocol::{
    budget::*,
    handshake::{Format, Profile},
    secure::key,
};
use anyhow::Result;
use serde_json::json;
use std::time::{Duration, Instant};
fn history() -> History {
    History::new(
        "route",
        "task",
        Limits {
            context: 1000,
            input: 990,
            output: 200,
            overhead: 10,
            minimum: 20,
        },
    )
    .unwrap()
}
fn profile() -> Profile {
    Profile {
        runtime: "test".into(),
        policy: "no-tools".into(),
        identity: None,
        request: Format::Text,
        response: Format::Text,
        max_request: 512,
        max_response: 512,
        timeout_seconds: 10,
    }
}
fn pair(h: &History, n: u64) -> Result<(Decision, Option<Receiver>)> {
    let k = key();
    let end = Instant::now() + Duration::from_secs(3);
    let (p, frame) = hello(
        k.clone(),
        "test",
        profile(),
        h.plan(n, &json!("hello"))?,
        end,
    )?;
    let (rx, ack) = accept(k, "test", &frame, profile(), h, end)?;
    Ok((p.confirm(&ack)?, rx))
}
#[test]
fn no_job_until_recount() -> Result<()> {
    let h = history();
    let (d, r) = pair(&h, 791)?;
    assert!(matches!(d, Decision::Compact) && r.is_none());
    let (d, r) = pair(&h, 790)?;
    let Decision::Send(s) = d else { panic!() };
    let (w, f) = s.job(&json!("hello"))?;
    let (a, _, grant) = r.unwrap().job(&f, |_| Ok(790))?;
    assert_eq!(grant, 200);
    assert_eq!(w.finish(&a.result(&json!("ok"))?)?, json!("ok"));
    assert_eq!(h.plan(u64::MAX, &json!("x"))?.grant(), 0);
    Ok(())
}
#[test]
fn wrong_snapshot_and_body_fail() -> Result<()> {
    let h = history();
    let mut other = history();
    other.observe(11, false)?;
    let k = key();
    let end = Instant::now() + Duration::from_secs(3);
    let (_, frame) = hello(
        k.clone(),
        "test",
        profile(),
        h.plan(5, &json!("hello"))?,
        end,
    )?;
    assert!(accept(k, "test", &frame, profile(), &other, end).is_err());
    let (Decision::Send(s), _) = pair(&h, 5)? else {
        panic!()
    };
    assert!(s.job(&json!("changed")).is_err());
    let (Decision::Send(s), r) = pair(&h, 5)? else {
        panic!()
    };
    let (_, f) = s.job(&json!("hello"))?;
    assert!(r.unwrap().job(&f, |_| Ok(6)).is_err());
    Ok(())
}
#[test]
fn cold_warm_persist_reset() -> Result<()> {
    let mut h = history();
    assert_eq!(h.forecast().reserve, 200);
    for _ in 0..70 {
        h.observe(40, false)?
    }
    assert_eq!(
        h.forecast(),
        Forecast {
            samples: 64,
            point: 40,
            reserve: 50
        }
    );
    assert_eq!(h.plan(940, &json!("x"))?.grant(), 50);
    assert_eq!(h.plan(941, &json!("x"))?.grant(), 0);
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("profile");
    h.save(&p)?;
    let l = Limits {
        context: 1000,
        input: 990,
        output: 200,
        overhead: 10,
        minimum: 20,
    };
    assert_eq!(
        History::load(&p, "route", "task", l.clone())?.forecast(),
        h.forecast()
    );
    for (epoch, class) in [("other", "task"), ("route", "other")] {
        assert_eq!(
            History::load(&p, epoch, class, l.clone())?
                .forecast()
                .samples,
            0
        )
    }
    assert!(h.observe(201, false).is_err());
    h.observe(1, true)?;
    assert_eq!(h.forecast().reserve, 200);
    std::fs::write(&p, b"corrupt")?;
    assert!(History::load(&p, "route", "task", l).is_err());
    Ok(())
}
