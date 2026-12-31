//! Generic matched benchmark. HTTP mode uses a line-oriented loopback driver.
//! Client mode reads the existing trusted gateway config on stdin.
use accord_gateway::transport;
use accord_protocol::{
    handshake::{self, Format, Profile},
    objective::*,
    secure::key,
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, Write},
    time::{Duration, Instant},
};

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];
fn plan(size: u64) -> Plan {
    Plan {
        epoch: "local".into(),
        measured_epoch: "local".into(),
        advertised: None,
        verified: Some(4096),
        input: size,
        output: 128,
        supported: true,
        clear: true,
    }
}
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(60)
}
fn wire(body: &Value, call: impl FnOnce(&Value) -> Result<Value>) -> Result<Value> {
    let end = deadline();
    let profile = Profile {
        runtime: "generic".into(),
        policy: "read-only".into(),
        identity: None,
        request: Format::Json,
        response: Format::Json,
        max_request: 4096,
        max_response: 65536,
        timeout_seconds: 60,
    };
    let k = key();
    let (pending, offer) =
        handshake::hello(k.clone(), "matched", &json!({}), profile.clone(), end)?;
    let (receiver, _, ack) = handshake::accept(k, "matched", &offer, end, |_, _, _| Ok(profile))?;
    let (waiting, job) = pending.confirm(&ack)?.job(body)?;
    let (responder, request) = receiver.job(&job)?;
    waiting.finish(&responder.result(&call(&request)?)?)
}
fn driver(body: &Value) -> Result<Value> {
    println!("{body}");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}
fn complete(v: &Value) -> bool {
    v["done"] == true && v["finish"] == "stop" && v["http"] == 200 && v["error"].is_null()
}
fn exact(v: &Value, target: &str) -> bool {
    complete(v) && v["text"].as_str().is_some_and(|s| s.trim() == target)
}
fn classify(v: &Value) -> Reply {
    if v["http"] != 200 || !v["error"].is_null() {
        Reply::Lost
    } else if !complete(v) {
        Reply::Partial
    } else {
        Reply::Complete(v["text"].as_str().unwrap_or("").to_string())
    }
}
fn task(seed: usize) -> (String, String) {
    let code = (310207 + seed * 1873).to_string();
    (
        format!("Record A=982107, B=133701, A={code}. Return the latest A as six digits only."),
        code,
    )
}
fn http(speed: bool) -> Result<()> {
    let (prompt, _) = task(99);
    let warm = driver(&json!({"prompt":prompt,"cap":96}))?;
    ensure!(
        complete(&warm),
        "warmup did not complete: {:?}",
        warm["http"]
    );
    for seed in if speed { 100..160 } else { 0..18 } {
        if speed && driver(&json!({"prompt":"","idle_check":true}))?["idle"] != true {
            println!("{}", json!({"stop":"busy","seed":seed}));
            break;
        }
        let (question, target) = task(seed);
        let cap = if speed || seed < 12 { 96 } else { 1 };
        let order: &[usize] = if !speed {
            &ORDERS[seed % 6]
        } else if seed % 2 == 0 {
            &[0, 2]
        } else {
            &[2, 0]
        };
        for &arm in order {
            let mut attempts = Vec::new();
            let start = Instant::now();
            let mut send = |limit: usize| -> Value {
                let body = json!({"prompt":question,"cap":limit});
                let before = Instant::now();
                let result = if arm == 2 {
                    wire(&body, driver)
                } else {
                    driver(&body)
                };
                let v = result.unwrap_or_else(|_| json!({"error":"driver"}));
                attempts.push(json!({"cap":limit,"ms":before.elapsed().as_secs_f64()*1000.,
                    "first":v["first_ms"],"status":v["http"],"finish":v["finish"],"done":v["done"],
                    "usage":v["usage"],"error":v["error"],"chars":v["text"].as_str().unwrap_or("").len(),
                    "correct":exact(&v,&target)}));
                v
            };
            let ok = if arm == 2 {
                let report = resolve(
                    Access::ReadOnly,
                    deadline(),
                    || false,
                    |_| plan(question.len() as u64),
                    |_, attempt| {
                        if speed && attempt > 1 {
                            Reply::Lost
                        } else {
                            classify(&send(if attempt == 1 { cap } else { 96 }))
                        }
                    },
                    |s| s.trim() == target,
                );
                report.status == Status::Verified
            } else {
                let first = send(cap);
                if arm == 1
                    && (!complete(&first)
                        || first["text"].as_str().is_none_or(|s| s.trim().is_empty()))
                {
                    exact(&send(cap), &target)
                } else {
                    exact(&first, &target)
                }
            };
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            println!(
                "{}",
                json!({"seed":seed,"arm":arm,"ms":elapsed,"ok":ok,"attempts":attempts})
            );
            if speed && !ok {
                return Ok(());
            }
        }
    }
    Ok(())
}
const FAULTS: [&str; 10] = [
    "missing",
    "inflated",
    "silent_trim",
    "empty",
    "partial",
    "wrong",
    "malformed",
    "unavailable",
    "disconnect",
    "persistent",
];
// A separate, constrained deployment simulator. The client sees a manifest
// and can submit synthetic integrity probes, but never reads the actual cap.
struct Deployment<'a> {
    limit: usize,
    kind: usize,
    captured: &'a str,
}
impl Deployment<'_> {
    fn advertised(&self) -> Option<u64> {
        match self.kind {
            0 => None,
            1 | 2 => Some(4096),
            _ => Some(self.limit as u64),
        }
    }
    fn execute(&self, request: &Value, number: u8) -> Value {
        let text = request["prompt"].as_str().unwrap();
        let over = text.len() + 128 > self.limit;
        let mut v = json!({"http":200,"done":true,"finish":"stop","text":self.captured});
        if over && self.kind != 2 {
            return json!({"http":400});
        }
        if over {
            v["text"] = json!("982107");
            return v;
        }
        if number == 0 {
            v["text"] = json!("probe-ok");
            return v;
        }
        if number == 1 || self.kind == 9 {
            match self.kind {
                3 => v["text"] = json!(""),
                4 => {
                    v["finish"] = json!("length");
                    v["text"] = json!("123")
                }
                5 => v["text"] = json!("999999"),
                6 => v["text"] = json!({"notice":"unavailable"}),
                7 => v["http"] = json!(503),
                8 => v["done"] = json!(false),
                9 => v["text"] = json!("verified"),
                _ => {}
            }
        }
        v
    }
    fn probe(&self, n: u64) -> Option<Measurement> {
        let payload = "x".repeat(n as usize - 128);
        let response = self.execute(&json!({"prompt":payload}), 0);
        (response["http"] == 200).then(|| Measurement {
            epoch: "local".into(),
            accounted: n.min(self.limit as u64),
            intact: response["text"] == "probe-ok",
        })
    }
}

fn replay(captures: &[(String, String, String)]) -> Result<()> {
    for (f, name) in FAULTS.iter().enumerate() {
        for seed in 0..100 {
            let (question, target, answer) = &captures[seed % captures.len()];
            let padded = format!("{question}\n{}", ".".repeat(600 + seed * 3));
            let server = Deployment {
                limit: if f < 3 { 320 + seed } else { 2048 },
                kind: f,
                captured: answer,
            };
            for arm in ORDERS[seed % 6] {
                let mut sends = 0;
                let mut probes = 0;
                let mut last = Value::Null;
                let mut first = Value::Null;
                let mut shortened = false;
                let start = Instant::now();
                let mut send = |q: &str| -> Result<Value> {
                    let body = json!({"prompt":q});
                    sends += 1;
                    shortened |= q == question;
                    let r = if arm == 2 {
                        wire(&body, |b| Ok(server.execute(b, sends)))?
                    } else {
                        server.execute(&body, sends)
                    };
                    if sends == 1 {
                        first = r.clone()
                    }
                    last = r.clone();
                    Ok(r)
                };
                let accepted = if arm == 2 {
                    let verified = calibrate("local", &[256, 512, 1024, 2048], |n| {
                        probes += 1;
                        server.probe(n)
                    });
                    let report = resolve(
                        Access::ReadOnly,
                        deadline(),
                        || false,
                        |prior| {
                            let mut p = plan(if prior == Some(Issue::Capacity) {
                                question.len()
                            } else {
                                padded.len()
                            } as u64);
                            p.advertised = server.advertised();
                            p.verified = verified;
                            p
                        },
                        |p, _| {
                            classify(
                                &send(if p.input == question.len() as u64 {
                                    question
                                } else {
                                    &padded
                                })
                                .expect("wire"),
                            )
                        },
                        |s| s.trim() == target,
                    );
                    report.status == Status::Verified
                } else {
                    let mut v = send(&padded)?;
                    if arm == 1
                        && (!complete(&v) || v["text"].as_str().is_none_or(|s| s.trim().is_empty()))
                    {
                        v = send(&padded)?
                    }
                    v["http"] == 200 && v["text"].as_str().is_some_and(|s| !s.trim().is_empty())
                };
                let ms = start.elapsed().as_secs_f64() * 1000.;
                let correct = exact(&last, target);
                println!(
                    "{}",
                    json!({"fault":name,"seed":seed,"arm":arm,"sends":sends,"probes":probes,
                    "shortened":shortened,"accepted":accepted,"correct":correct,"first_http":first["http"],
                    "first_correct":exact(&first,target),"ms":ms})
                );
            }
        }
    }
    Ok(())
}
fn clients() -> Result<()> {
    let c: Value = serde_json::from_reader(io::stdin().lock())?;
    transport::validate(&c)?;
    ensure!(c["timeout"] == 180);
    let root = tempfile::tempdir()?;
    let mut captures = Vec::new();
    for seed in 0..3 {
        let (q, target) = task(seed);
        let start = Instant::now();
        let r = transport::negotiated(
            &c,
            &format!("v6/paired/{seed}"),
            &json!(q),
            &root.path().join("STOP"),
            start + Duration::from_secs(180),
            (Format::Text, Format::Text),
        );
        let ms = start.elapsed().as_secs_f64() * 1000.;
        let (s, receipt) = match r {
            Ok((Value::String(s), receipt)) => (s, receipt),
            _ => (String::new(), Value::Null),
        };
        println!(
            "{}",
            json!({"capture":seed,"ms":ms,"identity":receipt["identity"],"ok":s.trim()==target,"chars":s.len()})
        );
        captures.push((q, target, s))
    }
    replay(&captures)
}
// The endpoint may omit its limit or overstate it. No client-side limit hint.
// Arm 3 is an oracle control with optional content removed in advance.
fn limited() -> Result<()> {
    driver(&json!({"kind":"info","profile":"missing","prompt":""}))?;
    for profile in ["missing", "inflated"] {
        for (seed, permutation) in ORDERS.iter().enumerate() {
            let (question, target) = task(seed + 31);
            let padded = format!("{question}\n{}", ".".repeat(650 + seed * 11));
            let mut order = permutation.to_vec();
            let position = order.iter().position(|v| *v == 2).unwrap();
            order.insert(position + seed % 2, 3);
            for arm in order {
                let start = Instant::now();
                let mut probes = Vec::new();
                let mut codes = Vec::new();
                let mut send = |q: &str| -> Result<Value> {
                    let body = json!({"kind":"job","profile":profile,"prompt":q});
                    let reply = if arm == 2 {
                        wire(&body, driver)?
                    } else {
                        driver(&body)?
                    };
                    codes.push(reply["http"].clone());
                    Ok(reply)
                };
                let mut measured = None;
                let mut advertised = None;
                let mut output = Value::Null;
                let mut accepted = false;
                if arm == 2 {
                    let info = driver(&json!({"kind":"info","profile":profile,"prompt":""}))?;
                    let epoch = info["epoch"].as_str().unwrap_or("");
                    advertised = info["capacity"].as_u64();
                    measured = calibrate(epoch, &[256, 512, 1024], |size| {
                        let msg = "x".repeat(size as usize - 128);
                        let reply =
                            driver(&json!({"kind":"probe","profile":profile,"prompt":msg})).ok()?;
                        probes.push(reply["http"].clone());
                        Some(Measurement {
                            epoch: reply["epoch"].as_str()?.into(),
                            accounted: reply["accounted"].as_u64()?,
                            intact: reply["echo"] == msg,
                        })
                    });
                    let report = resolve(
                        Access::ReadOnly,
                        deadline(),
                        || false,
                        |prior| {
                            let size = if prior == Some(Issue::Capacity) {
                                question.len()
                            } else {
                                padded.len()
                            };
                            Plan {
                                epoch: epoch.into(),
                                measured_epoch: epoch.into(),
                                verified: measured,
                                advertised,
                                ..plan(size as u64)
                            }
                        },
                        |p, _| {
                            output = send(if p.input == question.len() as u64 {
                                &question
                            } else {
                                &padded
                            })
                            .expect("local driver");
                            classify(&output)
                        },
                        |s| s.trim() == target,
                    );
                    accepted = report.status == Status::Verified;
                } else {
                    output = send(if arm == 3 { &question } else { &padded })?;
                    if arm == 1 && !complete(&output) {
                        output = send(&padded)?
                    }
                }
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                println!(
                    "{}",
                    json!({"profile":profile,"seed":seed,"arm":arm,"probes":probes,"codes":codes,
                    "measured":measured,"advertised":advertised,"ok":exact(&output,&target),"verified":accepted,
                    "ms":elapsed,"finish":output["finish"],"usage":output["usage"]})
                );
            }
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("gateway") => transport::gateway(),
        Some("http") => http(false),
        Some("speed") => http(true),
        Some("limited") => limited(),
        Some("clients") => clients(),
        _ => anyhow::bail!("choose http, limited or clients"),
    }
}
