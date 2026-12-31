//! Opt-in host-side checks. Timestamps use the same clock and unit.
#[derive(Debug, PartialEq, Eq)]
pub enum Health {
    Unknown,
    Future,
    Stale,
    Fresh,
}
pub fn freshness(now: u64, last: Option<u64>, max_age: u64) -> Health {
    match last.and_then(|v| now.checked_sub(v)) {
        None if last.is_none() => Health::Unknown,
        None => Health::Future,
        Some(age) if age > max_age => Health::Stale,
        Some(_) => Health::Fresh,
    }
}
#[cfg(test)]
mod health_tests {
    use super::*;
    #[test]
    fn boundaries() {
        assert_eq!(freshness(10, None, 1), Health::Unknown);
        assert_eq!(freshness(10, Some(11), 1), Health::Future);
        assert_eq!(freshness(10, Some(9), 1), Health::Fresh);
        assert_eq!(freshness(10, Some(8), 1), Health::Stale);
    }
}

/// A peer is counted once. Null indicates an absent attempt, false a failed one.
/// The host supplies validated outcomes, not provider self-assessments.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub usable: usize,
    pub failed: usize,
    pub missing: usize,
}
impl Coverage {
    pub fn evaluate<const N: usize>(outcomes: [Option<bool>; N]) -> Self {
        let mut v = Self::default();
        for x in outcomes {
            match x {
                None => v.missing += 1,
                Some(false) => v.failed += 1,
                Some(true) => v.usable += 1,
            }
        }
        v
    }
    pub fn complete(&self) -> bool {
        self.usable > 0 && self.failed == 0 && self.missing == 0
    }
}
#[test]
fn no_empty_or_failed_panel() {
    assert!(!Coverage::evaluate([]).complete());
    assert!(!Coverage::evaluate([Some(true), Some(false)]).complete());
    assert_eq!(Coverage::evaluate([None, Some(true)]).missing, 1);
}

/// One instance per stable incident ID. No sample is not a recovery.
/// The active level stays queryable even when the alert is suppressed.
#[derive(Default)]
pub struct Incident {
    level: u8,
}
impl Incident {
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn update(&mut self, level: Option<u8>) -> Option<u8> {
        let next = level?;
        let notify = next > self.level || next == 0 && self.level > 0;
        self.level = next;
        notify.then_some(next)
    }
}
#[test]
fn missing_sample_does_not_resolve() {
    let mut a = Incident::default();
    let mut b = Incident::default();
    assert_eq!(a.update(Some(1)), Some(1));
    assert_eq!(a.update(None), None);
    assert_eq!(a.update(Some(1)), None);
    assert_eq!(b.update(Some(1)), Some(1));
    assert_eq!(a.update(Some(2)), Some(2));
    assert_eq!(a.update(Some(0)), Some(0));
    assert_eq!(a.update(Some(1)), Some(1));
    assert_eq!(b.level(), 1);
}

/// Host-labelled whole segments. Count the final rendered request, including
/// wrappers, using the actual tokenizer. Capacity excludes the output reserve.
/// A missing count or required overflow must block dispatch.
pub fn compact(
    parts: &[(bool, &str)],
    capacity: usize,
    mut count: impl FnMut(&str) -> Option<usize>,
) -> Option<String> {
    if parts.is_empty()
        || !parts.iter().any(|(must, _)| *must)
        || parts
            .iter()
            .any(|(must, text)| *must && text.trim().is_empty())
    {
        return None;
    }
    let mut keep: Vec<bool> = parts.iter().map(|p| p.0).collect();
    let render = |keep: &[bool]| {
        parts
            .iter()
            .zip(keep)
            .filter(|(_, take)| **take)
            .map(|((_, text), _)| *text)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut out = render(&keep);
    let fits = |n: usize| n > 0 && n <= capacity;
    if !fits(count(&out)?) {
        return None;
    }
    for i in (0..keep.len()).rev() {
        if keep[i] {
            continue;
        }
        keep[i] = true;
        let trial = render(&keep);
        if fits(count(&trial)?) {
            out = trial
        } else {
            keep[i] = false
        }
    }
    Some(out)
}

#[test]
fn task11_rendered_envelope() {
    // A byte-only budget can pass until the caller adds tools and a new turn.
    let parts = [(true, "α"), (false, "x"), (true, "z")];
    let host = |s: &str| Some(s.chars().count() + 7);
    assert!(compact(&parts, 9, host).is_none());
    assert_eq!(compact(&parts, 10, host).as_deref(), Some("α\nz"));
    assert_eq!(compact(&parts, 12, host).as_deref(), Some("α\nx\nz"));
    assert!(compact(&parts, 12, |_| None).is_none());
    assert!(compact(&[(true, " ")], 10, host).is_none());
}

/// The host assigns stable claim IDs across paraphrases within one authorized
/// topic and scope. A new verified revision supersedes older verified records
/// of that claim. Never take provenance or authority from generated text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub claim: u64,
    pub source: u64,
    pub revision: u64,
    pub verified: bool,
    pub retired: bool,
    pub relevance: i32,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Priority(bool, i32, usize, std::cmp::Reverse<u64>);

/// Current verified corrections take priority over repeated assertions.
/// Independent corroboration breaks ties only. Input must already be
/// filtered for relevance, permissions, scope and applicable overrides.
pub fn rank(items: &[Evidence], limit: usize) -> Vec<u64> {
    use std::cmp::Reverse;
    if limit == 0 {
        return Vec::new();
    }
    let mut by_claim = items.to_vec();
    by_claim.sort_unstable_by_key(|x| {
        (
            x.claim,
            Reverse((x.verified, x.revision, x.retired)),
            x.source,
        )
    });
    let mut order = Vec::new();
    for group in by_claim.chunk_by(|a, b| a.claim == b.claim) {
        let top = group[0];
        if top.retired {
            continue;
        }
        let mut last = None;
        let mut sources = 0;
        let mut score = top.relevance;
        for item in group {
            if (item.verified, item.revision) != (top.verified, top.revision) {
                break;
            }
            if last != Some(item.source) {
                sources += 1;
                last = Some(item.source)
            }
            score = score.max(item.relevance);
        }
        order.push(Priority(top.verified, score, sources, Reverse(top.claim)));
    }
    if order.len() > limit {
        order.select_nth_unstable_by(limit, |a, b| b.cmp(a));
        order.truncate(limit);
    }
    order.sort_unstable_by(|a, b| b.cmp(a));
    order
        .into_iter()
        .map(|Priority(_, _, _, Reverse(id))| id)
        .collect()
}

#[test]
fn task12_corrections() {
    let a = Evidence {
        claim: 9,
        source: 1,
        revision: 2,
        verified: true,
        retired: false,
        relevance: 1,
    };
    let b = Evidence { claim: 7, ..a };
    let c = Evidence { source: 2, ..a };
    let noise = Evidence {
        claim: 5,
        verified: false,
        relevance: 999,
        ..a
    };
    assert_eq!(rank(&[a, b, noise, noise, noise], 3), [7, 9, 5]);
    assert_eq!(rank(&[a, a, c, b, noise], 2), [9, 7]);
    let remove = Evidence {
        revision: 3,
        retired: true,
        ..a
    };
    assert_eq!(rank(&[a, b, remove], 3), [7]);
    assert_eq!(rank(&[remove, b, a], 3), [7]);
    assert_eq!(
        rank(
            &[
                a,
                Evidence {
                    verified: false,
                    ..remove
                }
            ],
            1
        ),
        [9]
    );
    assert!(rank(&[a], 0).is_empty());
}

/// One bounded entry per host-owned session. Include tenant, project,
/// permissions, query and policy version in scope. Evidence is compared
/// exactly, so even one changed vote invalidates the result.
#[derive(Default)]
pub struct RankingCache {
    prior: Option<(String, Vec<Evidence>, usize, Vec<u64>)>,
}
impl RankingCache {
    pub fn select(&mut self, scope: &str, items: &[Evidence], limit: usize) -> (Vec<u64>, bool) {
        if let Some((key, old, n, value)) = &self.prior {
            if key == scope && *n == limit && old == items {
                return (value.clone(), true);
            }
        }
        let value = rank(items, limit);
        self.prior = if scope.is_empty() || scope.len() > 4096 || items.len() > 4096 {
            None
        } else {
            Some((scope.into(), items.to_vec(), limit, value.clone()))
        };
        (value, false)
    }
    pub fn clear(&mut self) {
        self.prior = None
    }
}
#[test]
fn task13_permission_change() {
    let x = Evidence {
        claim: 9,
        source: 4,
        verified: true,
        revision: 1,
        retired: false,
        relevance: 2,
    };
    let mut cache = RankingCache::default();
    assert_eq!(cache.select("a", &[x], 1), (vec![9], false));
    assert_eq!(cache.select("a", &[x], 1), (vec![9], true));
    assert!(!cache.select("b", &[x], 1).1);
    assert_eq!(cache.select("b", &[x], 0), (vec![], false));
    assert_eq!(
        cache.select("b", &[Evidence { retired: true, ..x }], 1),
        (vec![], false)
    );
    assert!(!cache.select("", &[x], 1).1);
    assert!(!cache.select("", &[x], 1).1);
}

/// Scheduling and scoring are independent. A score of zero by assignment
/// policy does not mean an answer was generated.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Dispatch {
    Skipped,
    BusyBeforeSend,
    Interrupted,
    Sent,
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Outcome {
    Skipped,
    Busy,
    Unknown,
    Rejected,
    Delivered,
    Inconsistent,
}
pub fn classify(dispatch: Dispatch, validated: Option<bool>) -> Outcome {
    match (dispatch, validated) {
        (Dispatch::Skipped, None) => Outcome::Skipped,
        (Dispatch::BusyBeforeSend, None) => Outcome::Busy,
        (Dispatch::Sent, Some(true)) => Outcome::Delivered,
        (Dispatch::Sent, Some(false)) => Outcome::Rejected,
        (Dispatch::Interrupted, None) | (Dispatch::Sent, None) => Outcome::Unknown,
        _ => Outcome::Inconsistent,
    }
}
#[test]
fn task14_busy_queue() {
    use Dispatch::*;
    use Outcome as O;
    let cases = [
        (Skipped, None, O::Skipped),
        (BusyBeforeSend, None, O::Busy),
        (Interrupted, None, O::Unknown),
        (Sent, None, O::Unknown),
        (Sent, Some(false), O::Rejected),
        (Sent, Some(true), O::Delivered),
        (Skipped, Some(true), O::Inconsistent),
        (BusyBeforeSend, Some(false), O::Inconsistent),
    ];
    for (start, end) in [(0, 80), (80, 100), (80, 100)] {
        let mut gain = 0;
        for seed in start..end {
            let (stage, grade, want) = cases[seed % cases.len()];
            let old = if grade == Some(true) {
                O::Delivered
            } else {
                O::Rejected
            };
            assert_eq!(classify(stage, grade), want);
            gain += usize::from(old != want);
        }
        assert!(gain >= 10);
    }
}

/// Content-free provider diagnostics. Receives no private reasoning payload.
/// The host classifies provider parts and finish status before calling this.
#[derive(Clone, Copy)]
pub enum Part<'a> {
    Text(&'a str),
    Reasoning,
    Tool,
    Malformed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    Complete,
    Truncated,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseIssue {
    Missing,
    UsageWithoutText,
    ReasoningOnly,
    Truncated,
    UnknownFinish,
    Malformed,
    Tool,
    OverLimit,
}
#[derive(Debug)]
pub struct TextStats {
    pub parts: usize,
    pub text_bytes: Option<usize>,
    pub text_parts: usize,
    pub reasoning_parts: usize,
    pub tools: usize,
    pub malformed: usize,
    pub output_tokens: Option<u64>,
    pub finish: Finish,
}
/// Only text goes to the application verifier. Usage does not prove delivery.
pub fn extract(
    parts: &[Part<'_>],
    finish: Finish,
    output_tokens: Option<u64>,
    limit: usize,
) -> (TextStats, Result<String, ParseIssue>) {
    use ParseIssue::*;
    let mut s = TextStats {
        parts: parts.len(),
        text_bytes: Some(0),
        text_parts: 0,
        reasoning_parts: 0,
        tools: 0,
        malformed: 0,
        output_tokens,
        finish,
    };
    let mut visible = false;
    for part in parts {
        match part {
            Part::Text(x) => {
                s.text_parts += 1;
                s.text_bytes = s.text_bytes.and_then(|n| n.checked_add(x.len()));
                visible |= !x.trim().is_empty();
            }
            Part::Reasoning => s.reasoning_parts += 1,
            Part::Tool => s.tools += 1,
            Part::Malformed => s.malformed += 1,
        }
    }
    let answer = if s.tools > 0 {
        Err(Tool)
    } else if s.malformed > 0 {
        Err(Malformed)
    } else if finish == Finish::Truncated {
        Err(Truncated)
    } else if finish == Finish::Unknown {
        Err(UnknownFinish)
    } else if !s.text_bytes.is_some_and(|n| n <= limit) {
        Err(OverLimit)
    } else if !visible && s.reasoning_parts > 0 {
        Err(ReasoningOnly)
    } else if !visible && output_tokens.unwrap_or_default() > 0 {
        Err(UsageWithoutText)
    } else if !visible {
        Err(Missing)
    } else {
        let mut text = String::new();
        for p in parts {
            if let Part::Text(x) = p {
                text.push_str(x)
            }
        }
        Ok(text)
    };
    (s, answer)
}
#[test]
fn task15_multipart() {
    use ParseIssue::*;
    use Part::Text;
    for (start, end) in [(0, 80), (80, 100), (80, 100)] {
        let mut gain = 0;
        for seed in start..end {
            let t = "ك".repeat(seed + 1);
            let mut finish = Finish::Complete;
            let mut limit = 512;
            let (parts, expected) = match seed % 10 {
                0 => (vec![Text(&t), Text("✓")], Ok(format!("{t}✓"))),
                1 => (vec![Text("  ")], Err(UsageWithoutText)),
                2 => (vec![], Err(UsageWithoutText)),
                3 => (vec![Part::Reasoning], Err(ReasoningOnly)),
                4 => {
                    finish = Finish::Truncated;
                    (vec![Text(&t)], Err(Truncated))
                }
                5 => (vec![Text(&t), Part::Malformed], Err(Malformed)),
                6 => (vec![Part::Tool, Text(&t)], Err(Tool)),
                7 => (vec![Text(&t)], Ok(t.clone())),
                8 => {
                    limit = t.len() - 1;
                    (vec![Text(&t)], Err(OverLimit))
                }
                _ => {
                    finish = Finish::Unknown;
                    (vec![Text(&t)], Err(UnknownFinish))
                }
            };
            let naive: String = parts
                .iter()
                .filter_map(|p| if let Text(x) = p { Some(*x) } else { None })
                .collect();
            let old = if naive.trim().is_empty() {
                Err(Missing)
            } else {
                Ok(naive)
            };
            let (stats, actual) = extract(&parts, finish, Some(10), limit);
            assert_eq!(stats.parts, parts.len());
            assert_eq!(actual, expected);
            gain += usize::from(old != expected);
        }
        assert!(gain >= 10)
    }
}
