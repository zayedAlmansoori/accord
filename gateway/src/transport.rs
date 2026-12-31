use crate::secure::*;
use accord_protocol::handshake::{self, Format, Profile};
use anyhow::{anyhow, ensure, Result};
use serde_json::{json, Value};
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    env,
    io::{self, BufRead, Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

const MAX: usize = 1_048_576;
struct Running(Child, #[cfg(target_os = "linux")] bool);
impl Drop for Running {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if self.1 {
            // SAFETY: the gateway is leader of a dedicated process group.
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGKILL);
            }
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}
fn chars(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(|| anyhow!("string required"))
}
fn argv(v: &Value) -> Result<Vec<String>> {
    let a = v.as_array().ok_or_else(|| anyhow!("argv"))?;
    ensure!(!a.is_empty() && a.len() <= 128, "arguments");
    let args = a
        .iter()
        .map(|s| Ok(chars(s)?.to_owned()))
        .collect::<Result<Vec<_>>>()?;
    let program = args[0].to_ascii_lowercase();
    ensure!(
        !program.is_empty() && !program.ends_with(".cmd") && !program.ends_with(".bat"),
        "executable"
    );
    let exe = std::path::Path::new(&program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if exe == "ssh" {
        ensure!(
            args.iter().any(|s| s == "StrictHostKeyChecking=yes")
                && !args
                    .iter()
                    .any(|s| s.to_ascii_lowercase().contains("stricthostkeychecking")
                        && s != "StrictHostKeyChecking=yes"),
            "pinned SSH required"
        );
    }
    Ok(args)
}
pub fn validate(c: &Value) -> Result<()> {
    ensure!(
        matches!(chars(&c["kind"])?, "stdio" | "json"),
        "unsupported adapter"
    );
    argv(&c["argv"])?;
    ensure!(
        c.as_object().is_some_and(|o| o.keys().all(|k| matches!(
            k.as_str(),
            "kind"
                | "argv"
                | "timeout"
                | "roles"
                | "binding"
                | "framing"
                | "body"
                | "path"
                | "collect"
                | "open"
                | "close"
        ))),
        "unknown client option"
    );
    ensure!(
        c.get("framing").is_none() || c["framing"] == "lines",
        "invalid framing"
    );
    ensure!(
        c.get("open").is_some() == c.get("close").is_some(),
        "paired cleanup required"
    );
    if c["kind"] == "json" {
        fn has_placeholder(v: &Value) -> bool {
            match v {
                Value::String(s) => *s == "{prompt}",
                Value::Array(a) => a.iter().any(has_placeholder),
                Value::Object(o) => o.values().any(has_placeholder),
                _ => false,
            }
        }
        let path = c
            .get("path")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow!("invalid json client: path must be an array"))?;
        for el in path {
            ensure!(
                el.is_string() || el.as_u64().is_some(),
                "invalid json client: path elements must be strings or nonnegative integers"
            );
        }
        let body = c
            .get("body")
            .ok_or_else(|| anyhow!("invalid json client: missing body"))?;
        ensure!(
            has_placeholder(body),
            "invalid json client: body must contain {{prompt}} placeholder"
        );
        if let Some(collect) = c.get("collect") {
            let collect = collect
                .as_object()
                .ok_or_else(|| anyhow!("invalid json client: collect must be an object"))?;
            ensure!(
                collect
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(|k| !k.trim().is_empty()),
                "invalid json client: collect key must be a nonblank string"
            );
            ensure!(
                collect.get("where").is_some_and(Value::is_object),
                "invalid json client: collect where must be an object"
            );
        }
    }

    if let Some(b) = c.get("binding") {
        ensure!(
            c["kind"] == "json" && b.as_object().is_some_and(|o| o.len() == 5),
            "invalid binding"
        );
        for k in [
            "runtime",
            "provider",
            "model",
            "provider_pointer",
            "model_pointer",
        ] {
            let v = chars(&b[k])?;
            ensure!(
                !v.trim().is_empty()
                    && v.len() <= 256
                    && !v.contains("{prompt}")
                    && (!k.ends_with("_pointer") || v.starts_with('/')),
                "invalid binding field"
            );
        }
        ensure!(
            c["path"] != json!(["parts"]) || !c["body"]["model"].is_object(),
            "cannot override native route"
        );
    }
    if let Some(open) = c.get("open") {
        ensure!(c["kind"] == "json", "open requires json");
        ensure!(
            open.get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.trim().is_empty()),
            "open.id"
        );
        ensure!(
            open.get("expect").is_some_and(Value::is_object),
            "open.expect"
        );
        argv(&open["argv"])?;
        argv(&c["close"])?;
    }
    if let Some(timeout) = c.get("timeout") {
        let timeout = timeout.as_u64().ok_or_else(|| anyhow!("timeout"))?;
        ensure!((1..=300).contains(&timeout), "timeout");
    }
    Ok(())
}
fn output(
    mut p: Running,
    data: Vec<u8>,
    deadline: Instant,
    max: usize,
    stop: Option<&std::path::Path>,
) -> Result<String> {
    let mut input = p.0.stdin.take().unwrap();
    let out = p.0.stdout.take().unwrap();
    let send = thread::spawn(move || input.write_all(&data));
    let collect = thread::spawn(move || {
        let mut bytes = Vec::new();
        out.take((max + 1) as u64)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let status = loop {
        if let Some(path) = stop {
            ensure!(!path.try_exists()?, "cancelled");
        }
        let left = deadline.saturating_duration_since(Instant::now());
        ensure!(!left.is_zero(), "timeout");
        let state = p.0.wait_timeout(left.min(Duration::from_millis(150)))?;
        if state.is_some() {
            // The child has been reaped. Its numeric PID may now be reused.
            #[cfg(target_os = "linux")]
            {
                p.1 = false;
            }
            break state;
        }
    };
    ensure!(status.is_some_and(|s| s.success()), "child failed");
    while !collect.is_finished() || !send.is_finished() {
        ensure!(Instant::now() < deadline, "stream timeout");
        thread::sleep(Duration::from_millis(3));
    }
    send.join().map_err(|_| anyhow!("writer"))??;
    let bytes = collect.join().map_err(|_| anyhow!("reader"))??;
    ensure!(bytes.len() <= max, "oversize");
    Ok(String::from_utf8(bytes)?.trim().to_string())
}
fn child(args: &[String], cwd: &std::path::Path, _gateway: bool) -> Result<Running> {
    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear();
    for k in [
        "HOME",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "PATH",
        "SYSTEMROOT",
        "TEMP",
        "TMP",
        "HOMEDRIVE",
        "HOMEPATH",
        "PROGRAMFILES",
        "PROGRAMDATA",
        "PATHEXT",
        "WINDIR",
        "COMSPEC",
        "SYSTEMDRIVE",
        "USERNAME",
        "LANG",
    ] {
        if let Some(v) = env::var_os(k) {
            cmd.env(k, v);
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    #[cfg(target_os = "linux")]
    {
        if _gateway {
            cmd.process_group(0);
            cmd.env(
                crate::linux::ENV,
                env::var_os(crate::linux::ENV).ok_or_else(|| anyhow!("key file required"))?,
            );
        }
        let parent = std::process::id() as i32;
        // SAFETY: uses only async-signal-safe Linux syscalls in the forked child.
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0
                    || libc::getppid() != parent
                {
                    return Err(io::Error::from_raw_os_error(libc::ECHILD));
                }
                Ok(())
            });
        }
    }
    Ok(Running(
        cmd.spawn()?,
        #[cfg(target_os = "linux")]
        _gateway,
    ))
}
fn command(v: &Value, input: String, deadline: Instant, session: &str) -> Result<String> {
    ensure!(Instant::now() < deadline, "time limit");
    let args: Vec<_> = argv(v)?
        .into_iter()
        .map(|s| s.replace("{session}", session))
        .collect();
    let dir = tempfile::tempdir()?;
    output(
        child(&args, dir.path(), false)?,
        input.into_bytes(),
        deadline,
        MAX,
        None,
    )
}
fn inject(v: &mut Value, prompt: &str) {
    match v {
        Value::Object(m) => m.values_mut().for_each(|x| inject(x, prompt)),
        Value::Array(a) => a.iter_mut().for_each(|x| inject(x, prompt)),
        Value::String(s) if s == "{prompt}" => *s = prompt.into(),
        _ => (),
    }
}
fn matches_fields(v: &Value, expected: &Value) -> bool {
    expected
        .as_object()
        .is_some_and(|m| m.iter().all(|(k, val)| v.get(k) == Some(val)))
}
fn with_session<T>(
    c: &Value,
    end: Instant,
    execute: impl FnOnce(&str, Instant) -> Result<T>,
) -> Result<T> {
    let open = &c["open"];
    let meta = if !open.is_null() {
        serde_json::from_str(&command(
            &open["argv"],
            open["body"].to_string(),
            end.min(Instant::now() + seconds(20)),
            "",
        )?)?
    } else {
        Value::Null
    };
    let id = if open.is_null() {
        ""
    } else {
        let s = chars(&meta[chars(&open["id"])?])?;
        ensure!(
            !s.is_empty()
                && s.len() <= 120
                && !s.starts_with('-')
                && s.bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"_-".contains(&x)),
            "session"
        );
        s
    };
    let result = (|| {
        let cutoff = if id.is_empty() {
            end
        } else {
            ensure!(
                matches_fields(&meta, &open["expect"]),
                "client policy mismatch"
            );
            end - seconds(5).min(end.saturating_duration_since(Instant::now()) / 10)
        };
        execute(id, cutoff)
    })();
    if !id.is_empty() {
        command(
            &c["close"],
            String::new(),
            end.min(Instant::now() + seconds(20)),
            id,
        )?;
    }
    result
}
fn json_client(c: &Value, prompt: &str, cutoff: Instant, id: &str) -> Result<String> {
    let mut body = c["body"].clone();
    inject(&mut body, prompt);
    let response: Value =
        serde_json::from_str(&command(&c["argv"], body.to_string(), cutoff, id)?)?;
    if c["path"] == json!(["parts"]) && c["body"]["model"].is_object() {
        check_identity(&response, &c["body"]["model"])?;
    }
    if let Some(b) = c.get("binding") {
        ensure!(
            response.pointer(chars(&b["provider_pointer"])?) == Some(&b["provider"])
                && response.pointer(chars(&b["model_pointer"])?) == Some(&b["model"]),
            "unexpected adapter identity"
        );
    }
    let mut v = &response;
    for k in c["path"].as_array().ok_or_else(|| anyhow!("path"))? {
        v = if let Some(i) = k.as_u64() {
            &v[i as usize]
        } else {
            &v[chars(k)?]
        };
    }
    if let Some(col) = c.get("collect") {
        let mut text = String::new();
        for part in v.as_array().ok_or_else(|| anyhow!("parts"))? {
            if matches_fields(part, &col["where"]) {
                text.push_str(chars(&part[chars(&col["key"])?])?);
            }
        }
        Ok(text)
    } else {
        Ok(chars(v)?.to_string())
    }
}
fn check_identity(response: &Value, expected: &Value) -> Result<()> {
    let info = &response["info"];
    ensure!(
        info["error"].is_null()
            && info["providerID"] == expected["providerID"]
            && info["modelID"] == expected["modelID"],
        "unexpected provider or model"
    );
    Ok(())
}
fn adapter(c: &Value, request: Format, response: Format) -> Result<Profile> {
    validate(c)?;
    let parts =
        c["kind"] == "json" && c["path"] == json!(["parts"]) && c["body"]["model"].is_object();
    let (runtime, identity) = if let Some(b) = c.get("binding") {
        (
            chars(&b["runtime"])?,
            Some((chars(&b["provider"])?.into(), chars(&b["model"])?.into())),
        )
    } else if parts {
        let model = &c["body"]["model"];
        (
            "opencode",
            Some((
                chars(&model["providerID"])?.into(),
                chars(&model["modelID"])?.into(),
            )),
        )
    } else {
        (chars(&c["kind"])?, None)
    };
    Ok(Profile {
        runtime: runtime.into(),
        identity,
        request,
        response,
        max_request: 3_999_000,
        max_response: 131_072,
        policy: digest(&serde_json::to_vec(&c["open"]["expect"])?),
        timeout_seconds: c["timeout"].as_u64().unwrap_or(180),
    })
}
fn line(input: &mut impl BufRead, max: u64) -> Result<String> {
    let mut text = String::new();
    input.take(max + 1).read_line(&mut text)?;
    ensure!(
        text.len() as u64 <= max && text.ends_with('\n'),
        "missing or oversized handshake record"
    );
    Ok(text.trim_end().to_string())
}
pub fn gateway() -> Result<()> {
    let k = key();
    println!("{}", wrap(&k)?);
    io::stdout().flush()?;
    let mut input = io::stdin().lock();
    let hello = line(&mut input, 8_388_609)?;
    let (head, frame) = hello.split_once(' ').ok_or_else(|| anyhow!("packet"))?;
    ensure!(head.starts_with("v6/") && head.len() < 256, "header");
    let mut selected = None;
    let (receiver, config, ack) = handshake::accept(
        k,
        head,
        frame,
        Instant::now() + seconds(308),
        |c, req, res| {
            let profile = adapter(c, req, res)?;
            selected = Some((req, res));
            Ok(profile)
        },
    )?;
    let c = &config;
    let end = Instant::now() + seconds(c["timeout"].as_u64().unwrap_or(180));
    let result = with_session(c, end, |id, cutoff| {
        println!("{ack}");
        io::stdout().flush()?;
        let (responder, job) = receiver.job(&line(&mut input, 8_388_609)?)?;

        let prompt = match &job {
            Value::String(s) if selected.map(|x| x.0) == Some(Format::Text) => s.clone(),
            _ => job.to_string(),
        };
        let mut reply = if c["kind"] == "stdio" {
            command(&c["argv"], prompt + "\n", cutoff, "")?
        } else {
            json_client(c, &prompt, cutoff, id)?
        };
        if c["framing"] == "lines" {
            let mut lines = reply.lines().filter(|s| s.trim().starts_with('{'));
            let one = lines.next().ok_or_else(|| anyhow!("empty"))?.to_owned();
            ensure!(lines.next().is_none(), "framing");
            reply = one
        }
        ensure!(reply.len() <= 131072, "reply too long");
        let value = match selected
            .map(|x| x.1)
            .ok_or_else(|| anyhow!("missing contract"))?
        {
            Format::Json => serde_json::from_str(&reply)?,
            Format::Text => Value::String(reply),
        };
        responder.result(&value)
    })?;
    println!("{result}");
    Ok(())
}

pub fn call(
    c: &Value,
    head: &str,
    prompt: &Value,
    stop: &std::path::Path,
    cutoff: Instant,
) -> Result<Value> {
    Ok(negotiated(c, head, prompt, stop, cutoff, (Format::Json, Format::Json))?.0)
}
pub fn negotiated(
    c: &Value,
    head: &str,
    prompt: &Value,
    stop: &std::path::Path,
    cutoff: Instant,
    formats: (Format, Format),
) -> Result<(Value, Value)> {
    let profile = adapter(c, formats.0, formats.1)?;
    profile.validate_request(prompt)?;
    ensure!(Instant::now() < cutoff, "expired");
    ensure!(!stop.try_exists()?, "cancelled");
    let deadline = cutoff.min(Instant::now() + seconds(c["timeout"].as_u64().unwrap_or(180) + 8));
    let dir = tempfile::tempdir()?;
    let mut proc = child(
        &[
            env::current_exe()?
                .to_str()
                .ok_or_else(|| anyhow!("path"))?
                .into(),
            "gateway".into(),
        ],
        dir.path(),
        true,
    )?;
    #[cfg(windows)]
    let _job = crate::job::attach(&proc.0)?;
    let mut stdin = proc.0.stdin.take().unwrap();
    let stdout = proc.0.stdout.take().unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    let config = c.clone();
    let header = head.to_owned();
    let started = Instant::now();
    let handshake_deadline =
        deadline.min(started + seconds(if c.get("open").is_some() { 25 } else { 8 }));
    thread::spawn(move || {
        let exchange = || -> Result<_> {
            let mut reader = io::BufReader::new(stdout);
            let k = unwrap(&line(&mut reader, 8193)?)?;

            let (pending, offer) = handshake::hello(k, &header, &config, profile, deadline)?;
            writeln!(stdin, "{header} {offer}")?;
            stdin.flush()?;
            let ack = line(&mut reader, 16384)?;
            let ready = pending.confirm(&ack)?;
            ensure!(reader.buffer().is_empty(), "unexpected data before job");
            Ok((ready, stdin, reader.into_inner()))
        };
        let _ = send.send(exchange());
    });
    let (ready, stdin, stdout) =
        recv.recv_timeout(handshake_deadline.saturating_duration_since(Instant::now()))??;
    ensure!(!stop.try_exists()?, "cancelled");
    ensure!(Instant::now() < handshake_deadline, "handshake timeout");
    let p = ready.profile();
    let receipt = json!({"session":ready.session(),"handshake_us":started.elapsed().as_micros() as u64,
        "policy":p.policy,"runtime":p.runtime,"identity":p.identity,"request":p.request.name(),"response":p.response.name(),
        "timeout_seconds":p.timeout_seconds,"max_request":p.max_request,"max_response":p.max_response});
    proc.0.stdin = Some(stdin);
    proc.0.stdout = Some(stdout);
    let (waiting, frame) = ready.job(prompt)?;
    let raw = output(
        proc,
        format!("{frame}\n").into_bytes(),
        deadline,
        MAX,
        Some(stop),
    )?;
    Ok((waiting.finish(&raw)?, receipt))
}

pub fn evaluate(
    engine: &Value,
    input: &Value,
    stop: &std::path::Path,
    deadline: Instant,
) -> Result<Value> {
    let path = engine["path"].as_str().ok_or_else(|| anyhow!("path"))?;
    ensure!(
        digest(&std::fs::read(path)?) == engine["sha256"],
        "evaluator changed"
    );
    let cwd = tempfile::tempdir()?;
    let end = deadline.min(Instant::now() + seconds(10));
    ensure!(Instant::now() < end && !stop.try_exists()?, "stopped");
    let raw = output(
        child(&argv(&json!([path]))?, cwd.path(), false)?,
        serde_json::to_vec(input)?,
        end,
        4096,
        Some(stop),
    )?;
    Ok(serde_json::from_str(&raw)?)
}
#[test]
fn client_preflight_matrix() {
    let good = json!({"kind":"json","argv":["demo"],"path":["parts",0],"body":{"parts":[{"text":"{prompt}"}]}});
    let mut cases = vec![];
    for (field, value, expect) in [
        ("timeout", json!(1), true),
        ("timeout", json!(300), true),
        ("timeout", json!(0), false),
        ("timeout", json!(301), false),
        ("timeout", json!(null), false),
        ("timeout", json!(false), false),
        ("timeout", json!(-1), false),
        ("timeout", json!("60"), false),
        ("timeout", json!(1.5), false),
        ("body", json!({"{prompt}":"unchanged"}), false),
        ("body", json!(["{prompt}", "{prompt}"]), true),
        ("body", json!("prefix {prompt}"), false),
        ("body", json!({"a":[[{"b":"{prompt}"}]]}), true),
        ("path", json!([true]), false),
        ("path", json!([-1]), false),
        ("path", json!([]), true),
        ("collect", json!({"key":"text","where":{}}), true),
        ("collect", json!({"key":"  ","where":{}}), false),
        ("collect", json!({"key":"text","where":true}), false),
    ] {
        let mut v = good.clone();
        v[field] = value;
        cases.push((v, expect));
    }
    for (id, policy, expect) in [
        (json!("id"), json!({}), true),
        (json!(" "), json!({}), false),
        (json!("id"), json!([]), false),
        (json!(false), json!({}), false),
    ] {
        let mut v = good.clone();
        v["open"] = json!({"id":id,"expect":policy,"argv":["demo"]});
        v["close"] = json!(["close"]);
        cases.push((v, expect));
    }
    let mut stdio = json!({"kind":"stdio","argv":["demo"]});
    cases.push((stdio.clone(), true));
    stdio["open"] = json!({"id":"id","expect":{},"argv":["demo"]});
    stdio["close"] = json!(["close"]);
    cases.push((stdio, false));
    let mut failures = vec![];
    for (i, (cfg, want)) in cases.iter().enumerate() {
        if validate(cfg).is_ok() != *want {
            failures.push(i);
        }
    }
    assert!(
        failures.is_empty(),
        "unexpected validation outcomes {failures:?}"
    );
}
