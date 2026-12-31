use accord_protocol::{handshake::*, secure::key};
use anyhow::Result;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn profile() -> Profile {
    Profile {
        runtime: "adapter".into(),
        policy: "no-tools".into(),
        identity: Some(("provider".into(), "model".into())),
        request: Format::Text,
        response: Format::Json,
        max_request: 128,
        max_response: 128,
        timeout_seconds: 3,
    }
}
fn exchange() -> Result<(Pending, Receiver, String)> {
    let k = key();
    let end = Instant::now() + Duration::from_secs(5);
    let (pending, frame) = hello(k.clone(), "job", &json!({"adapter":"x"}), profile(), end)?;
    let (receiver, _, ack) = accept(k, "job", &frame, end, |_, _, _| Ok(profile()))?;
    Ok((pending, receiver, ack))
}
#[test]
fn stale_result_cannot_verify_a_retry() -> Result<()> {
    let (p, r, ack) = exchange()?;
    let (waiting, job) = p.confirm(&ack)?.job(&json!("same"))?;
    let old = r.job(&job)?.0.result(&json!(42))?;
    assert_eq!(waiting.finish(&old)?, json!(42));
    let (p, _, ack) = exchange()?;
    let (retry, _) = p.confirm(&ack)?.job(&json!("same"))?;
    assert!(retry.finish(&old).is_err());
    Ok(())
}
#[test]
fn typed_round_trip() -> Result<()> {
    let (p, r, ack) = exchange()?;
    let ready = p.confirm(&ack)?;
    assert_eq!(ready.profile(), &profile());
    let (waiting, job) = ready.job(&json!("مرحبا"))?;
    let (responder, v) = r.job(&job)?;
    assert_eq!(v, "مرحبا");
    let reply = responder.result(&json!({"n":2}))?;
    assert_eq!(waiting.finish(&reply)?, json!({"n":2}));
    Ok(())
}
#[test]
fn no_substitution_or_downgrade() -> Result<()> {
    for i in 0..8 {
        let k = key();
        let end = Instant::now() + Duration::from_secs(5);
        let (_, frame) = hello(k.clone(), "job", &Value::Null, profile(), end)?;
        let mut p = profile();
        match i {
            0 => p.runtime = "other".into(),
            1 => p.identity = None,
            2 => p.response = Format::Text,
            3 => p.policy = "other".into(),
            4 => p.max_request = 129,
            5 => p.max_response = 127,
            6 => p.timeout_seconds = 4,
            _ => p.request = Format::Json,
        }
        assert!(accept(k, "job", &frame, end, |_, _, _| Ok(p)).is_err());
    }
    Ok(())
}
#[test]
fn wrong_session_or_stage_is_rejected() -> Result<()> {
    let (p, receiver, ack) = exchange()?;
    let (p2, _, ack2) = exchange()?;
    assert!(p.confirm(&ack2).is_err());
    assert!(p2.confirm(&ack).is_err());
    assert!(receiver.job(&ack).is_err());
    Ok(())
}
#[test]
fn wrong_payload_or_limit_is_rejected() -> Result<()> {
    for v in [json!(false), json!(""), json!("x".repeat(129))] {
        let (p, _, ack) = exchange()?;
        assert!(p.confirm(&ack)?.job(&v).is_err());
    }
    let (p, r, ack) = exchange()?;
    let (_, job) = p.confirm(&ack)?.job(&json!("ok"))?;
    assert!(r.job(&job)?.0.result(&json!("x".repeat(130))).is_err());
    Ok(())
}
#[test]
fn no_session_after_expiry() -> Result<()> {
    assert!(hello(key(), "expired", &Value::Null, profile(), Instant::now()).is_err());
    let (pending, _, _) = exchange()?;
    assert!(pending.confirm("").is_err());
    Ok(())
}
