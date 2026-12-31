//! Opt-in next-request planning. The host supplies trusted token counts,
//! the deployment epoch (including model, tokenizer and decoding settings)
//! and a task class selected before dispatch. Never store conversation text.
use crate::{
    handshake::{self, Profile, Responder, Waiting},
    secure::{digest, Key},
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{io::Write, path::Path, time::Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub context: u64,
    pub input: u64,
    pub output: u64,
    pub overhead: u64,
    pub minimum: u64,
}
impl Limits {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.context > self.overhead
                && self.input > 0
                && self.input <= self.context
                && self.minimum > 0
                && self.minimum <= self.output
                && self.output <= self.context,
            "invalid budget"
        );
        Ok(())
    }
    fn wire(&self) -> Value {
        json!([
            self.context,
            self.input,
            self.output,
            self.overhead,
            self.minimum
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forecast {
    pub samples: usize,
    pub point: u64,
    pub reserve: u64,
}
/// One writer per profile. Use a private host-owned directory.
pub struct History {
    scope: String,
    limits: Limits,
    counts: Vec<u64>,
}
impl History {
    pub fn new(epoch: &str, class: &str, limits: Limits) -> Result<Self> {
        limits.validate()?;
        ensure!(
            !epoch.trim().is_empty() && !class.trim().is_empty(),
            "missing scope"
        );
        let scope = digest(&serde_json::to_vec(&json!([
            "budget1",
            epoch,
            class,
            limits.wire()
        ]))?);
        Ok(Self {
            scope,
            limits,
            counts: vec![],
        })
    }
    pub fn load(path: &Path, epoch: &str, class: &str, limits: Limits) -> Result<Self> {
        let mut h = Self::new(epoch, class, limits)?;
        if !path.try_exists()? {
            return Ok(h);
        }
        let f = std::fs::File::open(path)?;
        ensure!(f.metadata()?.len() <= 8192, "oversized profile");
        let v: Value = serde_json::from_reader(f)?;
        if v["scope"] != h.scope {
            return Ok(h);
        }
        let counts: Vec<u64> = serde_json::from_value(v["counts"].clone())?;
        ensure!(
            counts.len() <= 64 && counts.iter().all(|&n| n > 0 && n <= h.limits.output),
            "bad observations"
        );
        h.counts = counts;
        Ok(h)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
        serde_json::to_writer(&mut f, &json!({"scope":self.scope,"counts":self.counts}))?;
        f.flush()?;
        f.as_file().sync_all()?;
        f.persist(path)?;
        Ok(())
    }
    /// Count generation once, including reasoning. Truncation is censored;
    /// reset to full headroom instead of learning a misleading short answer.
    pub fn observe(&mut self, generated: u64, truncated: bool) -> Result<()> {
        if truncated {
            self.counts.clear();
            return Ok(());
        }
        ensure!(
            generated > 0 && generated <= self.limits.output,
            "bad usage"
        );
        if self.counts.len() == 64 {
            self.counts.remove(0);
        }
        self.counts.push(generated);
        Ok(())
    }
    pub fn forecast(&self) -> Forecast {
        let mut v = self.counts.clone();
        v.sort_unstable();
        let n = v.len();
        let max = self.limits.output;
        let point = if n == 0 { max / 2 + max % 2 } else { v[n / 2] };
        let reserve = if n < 4 {
            max
        } else {
            let q = v[(n * 95).div_ceil(100) - 1];
            q.saturating_add(q.div_ceil(4))
                .clamp(self.limits.minimum, max)
        };
        Forecast {
            samples: n,
            point,
            reserve,
        }
    }
    pub fn plan(&self, input: u64, body: &Value) -> Result<Offer> {
        self.for_digest(input, hash(body)?)
    }
    fn for_digest(&self, input: u64, body: String) -> Result<Offer> {
        ensure!(
            body.len() == 64 && body.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid commitment"
        );
        ensure!(input > 0, "count rendered input first");
        let forecast = self.forecast();
        let l = &self.limits;
        let space = l.context.saturating_sub(l.overhead).saturating_sub(input);
        let grant = if input > l.input || space < forecast.reserve {
            0
        } else {
            space.min(l.output)
        };
        Ok(Offer {
            scope: self.scope.clone(),
            limits: l.clone(),
            input,
            forecast,
            grant,
            body,
        })
    }
}
fn hash(v: &Value) -> Result<String> {
    Ok(digest(&serde_json::to_vec(v)?))
}

#[derive(Debug, Clone)]
pub struct Offer {
    scope: String,
    limits: Limits,
    input: u64,
    forecast: Forecast,
    grant: u64,
    body: String,
}
impl Offer {
    pub fn forecast(&self) -> Forecast {
        self.forecast
    }
    pub fn grant(&self) -> u64 {
        self.grant
    }
    fn wire(&self) -> Value {
        json!({"extension":"budget/1","decision":if self.grant==0{"COMPACT"}else{"SEND"},
            "scope":self.scope,"limits":self.limits.wire(),"input":self.input,"reserve":self.forecast.reserve,
            "point":self.forecast.point,"samples":self.forecast.samples,"grant":self.grant,"body_digest":self.body})
    }
    fn bind(&self, mut profile: Profile) -> Result<Profile> {
        ensure!(!profile.policy.trim().is_empty(), "missing policy");
        profile.policy = hash(&json!([profile.policy, self.wire()]))?;
        Ok(profile)
    }
}
pub struct Pending(handshake::Pending, Offer);
pub struct Ready(handshake::Ready, Offer);
pub struct Receiver(handshake::Receiver, Offer);
pub enum Decision {
    Compact,
    Send(Box<Ready>),
}
/// Only metadata and a commitment to the job go into HELLO. ACK authenticates
/// the exact decision through the policy digest. No fallback to legacy v1.
pub fn hello(
    secret: Key,
    head: &str,
    profile: Profile,
    offer: Offer,
    end: Instant,
) -> Result<(Pending, String)> {
    let (pending, frame) = handshake::hello(
        secret,
        &format!("budget1/{head}"),
        &offer.wire(),
        offer.bind(profile)?,
        end,
    )?;
    Ok((Pending(pending, offer), frame))
}
/// Adapter supplies its independently authorized plan from the same trusted
/// profile snapshot and request metadata. A stale snapshot refuses the job.
pub fn accept(
    secret: Key,
    head: &str,
    frame: &str,
    profile: Profile,
    history: &History,
    end: Instant,
) -> Result<(Option<Receiver>, String)> {
    let mut plan = None;
    let (rx, _, ack) =
        handshake::accept(secret, &format!("budget1/{head}"), frame, end, |v, _, _| {
            let expected = history.for_digest(
                v["input"].as_u64().unwrap_or_default(),
                v["body_digest"].as_str().unwrap_or_default().to_owned(),
            )?;
            ensure!(*v == expected.wire(), "budget mismatch");
            let bound = expected.bind(profile)?;
            plan = Some(expected);
            Ok(bound)
        })?;
    let expected = plan.ok_or_else(|| anyhow::anyhow!("missing plan"))?;
    Ok(((expected.grant > 0).then_some(Receiver(rx, expected)), ack))
}
impl Pending {
    pub fn confirm(self, ack: &str) -> Result<Decision> {
        let ready = self.0.confirm(ack)?;
        if self.1.grant == 0 {
            Ok(Decision::Compact)
        } else {
            Ok(Decision::Send(Box::new(Ready(ready, self.1))))
        }
    }
}
impl Ready {
    pub fn job(self, v: &Value) -> Result<(Waiting, String)> {
        ensure!(hash(v)? == self.1.body, "recount changed prompt");
        self.0.job(v)
    }
}
impl Receiver {
    pub fn job(
        self,
        frame: &str,
        count: impl FnOnce(&Value) -> Result<u64>,
    ) -> Result<(Responder, Value, u64)> {
        let (r, v) = self.0.job(frame)?;
        ensure!(hash(&v)? == self.1.body, "changed prompt");
        ensure!(count(&v)? == self.1.input, "token count changed");
        Ok((r, v, self.1.grant))
    }
}
