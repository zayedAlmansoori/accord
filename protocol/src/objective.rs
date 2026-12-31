//! Host-side lifecycle over fresh authenticated jobs. All callbacks belong to
//! the trusted host. No state or permissions are taken from generated prose.
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    MayWrite,
}

/// A host-authorized plan. Token bounds must include framing and tool schemas.
/// Epoch identifies the observed deployment and policy, not the model's claim.
#[derive(Clone, Debug)]
pub struct Plan {
    pub epoch: String,
    pub measured_epoch: String,
    pub advertised: Option<u64>,
    pub verified: Option<u64>,
    pub input: u64,
    pub output: u64,
    pub supported: bool,
    pub clear: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    Clarify,
    Unsupported,
    Stale,
    UnknownContext,
    Capacity,
    Lost,
    Empty,
    Incomplete,
    Unverified,
    Cancelled,
    Expired,
}

/// Evidence supplied independently of generated text by a trusted adapter.
/// Measure total input plus reserved output in a single consistent unit.
pub struct Measurement {
    pub epoch: String,
    pub accounted: u64,
    pub intact: bool,
}

/// Probe only caller-approved synthetic sizes, in order, with a hard call cap.
/// Stop on uncertainty. An echo of a claimed window is insufficient evidence.
/// Never cache across epochs. Callers enforce deadlines inside the probe.
pub fn calibrate(
    epoch: &str,
    sizes: &[u64],
    mut probe: impl FnMut(u64) -> Option<Measurement>,
) -> Option<u64> {
    if epoch.trim().is_empty() {
        return None;
    }
    let mut lower = None;
    for &size in sizes.iter().take(8) {
        if size <= lower.unwrap_or(0) {
            break;
        }
        let Some(sample) = probe(size) else { break };
        if sample.epoch != epoch {
            return None;
        }
        if !sample.intact || sample.accounted != size {
            break;
        }
        lower = Some(size);
    }
    lower
}

impl Plan {
    pub fn check(&self) -> Result<(), Issue> {
        if !self.clear {
            return Err(Issue::Clarify);
        }
        if !self.supported {
            return Err(Issue::Unsupported);
        }
        if self.epoch.trim().is_empty() || self.epoch != self.measured_epoch {
            return Err(Issue::Stale);
        }
        let bound = self
            .verified
            .filter(|v| *v > 0)
            .ok_or(Issue::UnknownContext)?;
        let limit = self.advertised.unwrap_or(bound).min(bound);
        let total = self.input.checked_add(self.output).ok_or(Issue::Capacity)?;
        if self.input == 0 || self.output == 0 || total > limit {
            return Err(Issue::Capacity);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum Reply {
    Complete(String),
    Partial,
    Lost,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Verified,
    Blocked(Issue),
    OutcomeUnknown(Issue),
}
#[derive(Debug)]
pub struct Report {
    pub status: Status,
    pub sends: u8,
    pub issues: Vec<Issue>,
}
/// Single synchronous objective. A fresh authenticated channel must bind each
/// dispatch to its reply. The verifier must check independent evidence.
/// A stop signal is sticky for the caller. Dispatch must enforce its own deadline.
pub fn resolve(
    access: Access,
    deadline: Instant,
    mut stopped: impl FnMut() -> bool,
    mut prepare: impl FnMut(Option<Issue>) -> Plan,
    mut dispatch: impl FnMut(&Plan, u8) -> Reply,
    mut verify: impl FnMut(&str) -> bool,
) -> Report {
    let mut stop = || {
        if stopped() {
            Some(Issue::Cancelled)
        } else if Instant::now() >= deadline {
            Some(Issue::Expired)
        } else {
            None
        }
    };
    let mut issues = Vec::new();
    let mut sends = 0;
    let mut outcome = None;
    for _ in 0..3 {
        if let Some(reason) = stop() {
            issues.push(reason);
            break;
        }
        let plan = prepare(issues.last().copied());
        if let Err(reason) = plan.check() {
            issues.push(reason);
            continue;
        }
        if let Some(reason) = stop() {
            issues.push(reason);
            break;
        }
        sends += 1;
        let reply = dispatch(&plan, sends);
        if let Some(reason) = stop() {
            issues.push(reason);
            break;
        }
        let issue = match reply {
            Reply::Lost => Issue::Lost,
            Reply::Partial => Issue::Incomplete,
            Reply::Complete(s) if s.trim().is_empty() => Issue::Empty,
            Reply::Complete(s) if verify(&s) => {
                if let Some(reason) = stop() {
                    issues.push(reason);
                    break;
                }
                outcome = Some(Status::Verified);
                break;
            }
            Reply::Complete(_) => Issue::Unverified,
        };
        issues.push(issue);
        if access == Access::MayWrite || sends == 2 {
            break;
        }
    }
    let status = outcome.unwrap_or_else(|| {
        let issue = *issues.last().expect("non-success has a cause");
        if access == Access::MayWrite && sends > 0 {
            Status::OutcomeUnknown(issue)
        } else {
            Status::Blocked(issue)
        }
    });
    Report {
        status,
        sends,
        issues,
    }
}
