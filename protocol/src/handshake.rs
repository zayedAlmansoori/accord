//! One-shot negotiated RPC over a fresh host-provisioned A6 key.
//! The adapter owns configuration validation. No prompt is included in HELLO.
use crate::secure::{digest, key, seal, Key, Once};
use anyhow::{bail, ensure, Result};
use serde_json::{json, Value};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}
impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Json => "json",
        }
    }
    fn check(self, v: &Value) -> Result<()> {
        if self == Self::Text {
            ensure!(
                v.as_str().is_some_and(|s| !s.trim().is_empty()),
                "expected nonempty text"
            );
        }
        Ok(())
    }
}

/// A route declared by a trusted adapter. Unidentified runtimes must leave identity unset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub runtime: String,
    pub policy: String,
    pub identity: Option<(String, String)>,
    pub request: Format,
    pub response: Format,
    pub max_request: usize,
    pub max_response: usize,
    pub timeout_seconds: u64,
}
impl Profile {
    /// Reject malformed jobs before allocating external adapter resources.
    pub fn validate_request(&self, body: &Value) -> Result<()> {
        self.request.check(body)?;
        ensure!(
            serde_json::to_vec(body)?.len() <= self.max_request,
            "contract size exceeded"
        );
        Ok(())
    }
    fn wire(&self) -> Result<Value> {
        let label =
            |s: &str| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control);
        ensure!(
            label(&self.runtime) && label(&self.policy),
            "invalid runtime"
        );
        if let Some((p, m)) = &self.identity {
            ensure!(label(p) && label(m), "invalid route");
        }
        ensure!(
            (1..=3_999_000).contains(&self.max_request)
                && (1..=3_999_000).contains(&self.max_response),
            "invalid limits"
        );
        ensure!((1..=300).contains(&self.timeout_seconds), "invalid timeout");
        Ok(
            json!({"runtime":self.runtime,"identity":self.identity.as_ref().map(|(p,m)|json!({"provider":p,"model":m})),
            "request":self.request.name(),"response":self.response.name(),
            "max_request":self.max_request,"max_response":self.max_response,"timeout_seconds":self.timeout_seconds,
            "policy":self.policy,"grant":["job","result"],"stream":false,"encoding":"utf-8"}),
        )
    }
}

struct State {
    secret: Key,
    namespace: String,
    deadline: Instant,
    profile: Profile,
}
pub struct Pending {
    state: State,
    expected: Value,
}
pub struct Ready(State);
pub struct Waiting(State);
pub struct Receiver(State);
pub struct Responder(State);

fn context(head: &str) -> Result<String> {
    ensure!(
        !head.is_empty()
            && head.len() <= 255
            && !head.chars().any(|c| c.is_control() || c.is_whitespace()),
        "invalid header"
    );
    Ok(format!("accord/adapter/1/{head}"))
}
fn acknowledgement(id: &str, profile: &Profile) -> Result<Value> {
    Ok(json!({"type":"ACK","version":1,"session":id,"contract":profile.wire()?}))
}
pub fn hello(
    secret: Key,
    head: &str,
    config: &Value,
    profile: Profile,
    deadline: Instant,
) -> Result<(Pending, String)> {
    ensure!(Instant::now() < deadline, "handshake expired");
    let ns = context(head)?;
    let id = hex::encode(&key()[..16]);
    let deadline =
        deadline.min(Instant::now() + std::time::Duration::from_secs(profile.timeout_seconds + 8));
    let expected = acknowledgement(&id, &profile)?;
    let offer =
        json!({"type":"HELLO","version":1,"session":id,"config":config,"contract":profile.wire()?});
    let frame = seal(&secret, &format!("{ns}/hello"), &offer)?;
    let state = State {
        secret,
        namespace: format!("{ns}/{id}"),
        deadline,
        profile,
    };
    Ok((Pending { state, expected }, frame))
}
/// Resolve the available profile independently from trusted adapter policy.
/// The request is rejected if even one required property cannot be provided.
pub fn accept(
    secret: Key,
    head: &str,
    frame: &str,
    deadline: Instant,
    resolve: impl FnOnce(&Value, Format, Format) -> Result<Profile>,
) -> Result<(Receiver, Value, String)> {
    let ns = context(head)?;
    let mut offer = Once(Some(secret.clone()), format!("{ns}/hello"), deadline).receive(frame)?;
    ensure!(
        offer["type"] == "HELLO"
            && offer["version"] == 1
            && offer
                .as_object()
                .is_some_and(|o| o.len() == 5 && o.contains_key("config")),
        "invalid HELLO"
    );
    let id = offer["session"].as_str().unwrap_or_default();
    ensure!(
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "bad session"
    );
    let parse = |field: &str| -> Result<Format> {
        match offer["contract"][field].as_str() {
            Some("json") => Ok(Format::Json),
            Some("text") => Ok(Format::Text),
            _ => bail!("unsupported format"),
        }
    };
    let profile = resolve(&offer["config"], parse("request")?, parse("response")?)?;
    ensure!(
        profile.wire()? == offer["contract"],
        "incompatible contract"
    );
    ensure!(Instant::now() < deadline, "handshake expired");
    let deadline =
        deadline.min(Instant::now() + std::time::Duration::from_secs(profile.timeout_seconds + 8));
    let namespace = format!("{ns}/{id}");
    let ack = seal(
        &secret,
        &format!("{namespace}/ack"),
        &acknowledgement(id, &profile)?,
    )?;
    Ok((
        Receiver(State {
            secret,
            namespace,
            deadline,
            profile,
        }),
        offer["config"].take(),
        ack,
    ))
}
impl Pending {
    pub fn confirm(self, ack: &str) -> Result<Ready> {
        ensure!(ack.len() <= 16384, "oversize ACK");
        let s = self.state;
        let actual = Once(
            Some(s.secret.clone()),
            format!("{}/ack", s.namespace),
            s.deadline,
        )
        .receive(ack)?;
        ensure!(actual == self.expected, "unexpected ACK");
        Ok(Ready(s))
    }
}
impl State {
    fn check(&self, body: &Value, job: bool) -> Result<()> {
        ensure!(Instant::now() < self.deadline, "session expired");
        let p = &self.profile;
        if job {
            return p.validate_request(body);
        }
        let max = p.max_response;
        p.response.check(body)?;
        ensure!(
            serde_json::to_vec(body)?.len() <= max,
            "contract size exceeded"
        );
        Ok(())
    }
    fn receive(&self, stage: &str, frame: &str) -> Result<Value> {
        Once(
            Some(self.secret.clone()),
            format!("{}/{stage}", self.namespace),
            self.deadline,
        )
        .receive(frame)
    }
}
impl Ready {
    pub fn profile(&self) -> &Profile {
        &self.0.profile
    }
    pub fn session(&self) -> String {
        digest(self.0.namespace.as_bytes())
    }
    pub fn job(self, body: &Value) -> Result<(Waiting, String)> {
        let s = self.0;
        s.check(body, true)?;
        let frame = seal(&s.secret, &format!("{}/job", s.namespace), body)?;
        Ok((Waiting(s), frame))
    }
}
impl Receiver {
    pub fn job(self, frame: &str) -> Result<(Responder, Value)> {
        let body = self.0.receive("job", frame)?;
        self.0.check(&body, true)?;
        Ok((Responder(self.0), body))
    }
}
impl Responder {
    pub fn result(self, body: &Value) -> Result<String> {
        self.0.check(body, false)?;
        seal(
            &self.0.secret,
            &format!("{}/result", self.0.namespace),
            body,
        )
    }
}
impl Waiting {
    pub fn finish(self, frame: &str) -> Result<Value> {
        let body = self.0.receive("result", frame)?;
        self.0.check(&body, false)?;
        Ok(body)
    }
}
