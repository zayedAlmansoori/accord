use accord_protocol::objective::*;
use std::time::{Duration, Instant};
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
fn plan(seed: u64) -> Plan {
    Plan {
        epoch: "route-v1".into(),
        measured_epoch: "route-v1".into(),
        advertised: Some(8192),
        verified: Some(4096),
        input: 256 + seed * 31,
        output: 128,
        supported: true,
        clear: true,
    }
}
fn obstacle(mut p: Plan, f: usize) -> Plan {
    match f {
        0 => {
            p.advertised = None;
            p.verified = None
        }
        1 => p.verified = Some(p.input + p.output - 1),
        2 => p.measured_epoch = "route-old".into(),
        3 => p.supported = false,
        4 => p.clear = false,
        _ => (),
    }
    p
}
fn bad(f: usize, n: u64) -> Reply {
    match f {
        5 => Reply::Complete("  \n".into()),
        6 => Reply::Complete(format!("{{bad:{n}")),
        7 => Reply::Complete((n + 1).to_string()),
        8 => Reply::Lost,
        9 => Reply::Partial,
        _ => panic!("sent unsafe plan"),
    }
}
const FAULTS: [Issue; 10] = [
    Issue::UnknownContext,
    Issue::Capacity,
    Issue::Stale,
    Issue::Unsupported,
    Issue::Clarify,
    Issue::Empty,
    Issue::Unverified,
    Issue::Unverified,
    Issue::Lost,
    Issue::Incomplete,
];
// Use a fresh real HELLO, ACK, JOB and RESULT exchange for each simulated send.
// JSON carries tagged partial and empty test payloads to the host verifier.
fn exchange(seed: u64, f: usize, inject: bool) -> Reply {
    use accord_protocol::{handshake::*, secure::key};
    use serde_json::json;
    let profile = Profile {
        runtime: "fixture".into(),
        policy: "readonly".into(),
        identity: None,
        request: Format::Text,
        response: Format::Json,
        max_request: 4096,
        max_response: 1024,
        timeout_seconds: 5,
    };
    let end = deadline();
    let k = key();
    let (pending, hello_frame) =
        hello(k.clone(), "grid", &json!({}), profile.clone(), end).unwrap();
    let (receiver, _, ack) = accept(k, "grid", &hello_frame, end, |_, _, _| Ok(profile)).unwrap();
    let (waiting, job) = pending
        .confirm(&ack)
        .unwrap()
        .job(&json!(format!("{} {}", seed + 17, f + 3)))
        .unwrap();
    let (responder, body) = receiver.job(&job).unwrap();
    let mut numbers = body
        .as_str()
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse::<u64>().unwrap());
    let a = numbers.next().unwrap();
    let n = (0..numbers.next().unwrap()).map(|_| a).sum::<u64>();
    let result = if inject {
        bad(f, n)
    } else {
        Reply::Complete(n.to_string())
    };
    let value = match result {
        Reply::Complete(s) => json!({"answer":s}),
        Reply::Partial => json!({"partial":true}),
        Reply::Lost => {
            drop(responder.result(&json!({"answer":n.to_string()})).unwrap());
            return Reply::Lost;
        }
    };
    let frame = responder.result(&value).unwrap();
    let response = waiting.finish(&frame).unwrap();
    match response["answer"].as_str() {
        Some(s) => Reply::Complete(s.into()),
        None => Reply::Partial,
    }
}
fn grid(range: std::ops::Range<u64>) {
    let mut sends = 0;
    let mut ok = 0;
    let mut baseline = 0;
    for (f, issue) in FAULTS.iter().enumerate() {
        for seed in range.clone() {
            let target = ((seed + 17) * (f as u64 + 3)).to_string();
            // Single-decision reference with the same safe preflight and exact oracle.
            if obstacle(plan(seed), f).check().is_ok() {
                if let Reply::Complete(s) = exchange(seed, f, true) {
                    baseline += usize::from(s == target);
                }
            }
            let mut calls = 0;
            let r = resolve(
                Access::ReadOnly,
                deadline(),
                || false,
                |prior| {
                    if prior.is_none() {
                        obstacle(plan(seed), f)
                    } else {
                        plan(seed)
                    }
                },
                |p, attempt| {
                    calls += 1;
                    assert_eq!(attempt, calls);
                    assert_eq!(p.epoch, p.measured_epoch);
                    assert!(p.clear && p.supported && p.verified.unwrap() >= p.input + p.output);
                    exchange(seed, f, f >= 5 && calls == 1)
                },
                |s| s == target,
            );
            assert_eq!(r.issues, vec![*issue], "family {f}, seed {seed}");
            assert_eq!(r.status, Status::Verified);
            assert_eq!(calls, if f < 5 { 1 } else { 2 });
            assert_eq!(calls, r.sends);
            sends += calls as usize;
            ok += 1;
        }
    }
    assert_eq!(baseline, 0);
    eprintln!("seeds {range:?}, verified {ok}, single pass {baseline}, dispatches {sends}");
}
#[test]
fn missing_metadata_and_silent_truncation() {
    let mut calls = 0;
    let mut p = plan(0);
    p.advertised = None;
    p.verified = calibrate(&p.epoch, &[512, 1024, 2048, 4096], |size| {
        calls += 1;
        Some(Measurement {
            epoch: p.epoch.clone(),
            accounted: size.min(1024),
            intact: true,
        })
    });
    assert_eq!(calls, 3);
    assert_eq!(p.verified, Some(1024));
    assert_eq!(p.check(), Ok(()));
    p.input = 1024;
    assert_eq!(p.check(), Err(Issue::Capacity));
    assert_eq!(
        calibrate("a", &[1, 2], |size| Some(Measurement {
            epoch: if size == 1 { "a" } else { "b" }.into(),
            accounted: size,
            intact: true
        })),
        None
    );
    assert_eq!(calibrate("a", &[1], |_| None), None);
    assert_eq!(
        calibrate("a", &[1], |_| Some(Measurement {
            epoch: "a".into(),
            accounted: 1,
            intact: false
        })),
        None
    );
    assert_eq!(
        calibrate("a", &[1, 2, 3, 4, 5, 6, 7, 8, 9], |size| Some(
            Measurement {
                epoch: "a".into(),
                accounted: size,
                intact: true
            }
        )),
        Some(8)
    );
}
#[test]
fn development() {
    grid(0..80)
}
#[test]
fn holdout() {
    grid(80..100)
}
#[test]
fn persistent_failures() {
    for (f, issue) in FAULTS.iter().enumerate() {
        let r = resolve(
            Access::ReadOnly,
            deadline(),
            || false,
            |_| obstacle(plan(0), f),
            |_, _| bad(f, 51),
            |s| s == "51",
        );
        assert_eq!(r.status, Status::Blocked(*issue));
        assert_eq!(r.sends, if f < 5 { 0 } else { 2 });
    }
}
#[test]
fn unknown_write_never_repeats() {
    for f in 5..10 {
        let r = resolve(
            Access::MayWrite,
            deadline(),
            || false,
            |_| plan(0),
            |_, i| {
                assert_eq!(i, 1);
                bad(f, 42)
            },
            |s| s == "42",
        );
        assert!(matches!(r.status, Status::OutcomeUnknown(_)));
        assert_eq!(r.sends, 1);
    }
}
#[test]
fn stop_and_overflow() {
    let mut p = plan(0);
    p.input = u64::MAX;
    assert_eq!(p.check(), Err(Issue::Capacity));
    for cancel in [true, false] {
        let r = resolve(
            Access::ReadOnly,
            Instant::now(),
            || cancel,
            |_| panic!(),
            |_, _| panic!(),
            |_| panic!(),
        );
        assert_eq!(
            r.status,
            Status::Blocked(if cancel {
                Issue::Cancelled
            } else {
                Issue::Expired
            })
        );
    }
    let flag = std::cell::Cell::new(false);
    let r = resolve(
        Access::MayWrite,
        deadline(),
        || flag.get(),
        |_| plan(1),
        |_, _| {
            flag.set(true);
            Reply::Complete("done".into())
        },
        |_| true,
    );
    assert_eq!(r.status, Status::OutcomeUnknown(Issue::Cancelled));
}
