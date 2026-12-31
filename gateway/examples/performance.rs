//! Compare the same ranked decisions. Seven alternating batches per split.
//! Fixtures are generated before timing. Reject any unequal output.
use accord_gateway::assurance::{rank, Evidence, RankingCache};
use serde_json::json;
use std::hint::black_box;
use std::time::Instant;
fn fixtures(start: usize, end: usize) -> Vec<Vec<Evidence>> {
    let mut rows = vec![];
    for task in 0..10 {
        for seed in start..end {
            let mut r = (seed + task * 101 + 1) as u64;
            let mut next = || {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1);
                r >> 32
            };
            let data = (0..256)
                .map(|_| Evidence {
                    claim: next() % 160,
                    source: next() % 17,
                    revision: next() % 4,
                    verified: next() % 2 == 0,
                    retired: next() % 17 == 0,
                    relevance: (next() % 97) as i32,
                })
                .collect();
            rows.push(data);
        }
    }
    rows
}
fn run(rows: &[Vec<Evidence>], candidate: bool, reuse: bool) -> (u128, Vec<Vec<u64>>) {
    let mut cache = RankingCache::default();
    let now = Instant::now();
    let mut out = Vec::new();
    for row in rows {
        for _ in 0..4 {
            let items = black_box(row.as_slice());
            let value = if !reuse {
                if candidate {
                    rank(items, 20)
                } else {
                    reference(items, 20)
                }
            } else if candidate {
                cache.select("project/query/v1", items, 20).0
            } else {
                rank(items, 20)
            };
            out.push(black_box(value));
        }
    }
    (now.elapsed().as_micros(), out)
}
fn main() {
    let (start, end) = match std::env::args().nth(1).as_deref() {
        Some("dev") => (0, 80),
        Some("hold") => (80, 100),
        _ => panic!("dev or hold"),
    };
    let reuse = std::env::args().nth(2).as_deref() == Some("cache");
    let rows = fixtures(start, end);
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..7 {
        let (x, y) = if i % 2 == 0 {
            (run(&rows, false, reuse), run(&rows, true, reuse))
        } else {
            let y = run(&rows, true, reuse);
            (run(&rows, false, reuse), y)
        };
        assert_eq!(x.1, y.1);
        a.push(x.0);
        b.push(y.0);
    }
    a.sort();
    b.sort();
    println!(
        "{}",
        json!({"unit":"us/batch","cases":rows.len(),"control_median":a[3],"candidate_median":b[3],"control_p95":a[6],"candidate_p95":b[6],"control":a,"candidate":b})
    );
    if start == 0 {
        assert!(10 * b[3] <= 9 * a[3]);
    }
}
// Unoptimized parent implementation, retained as an independent oracle.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Priority(bool, i32, usize, std::cmp::Reverse<u64>);
fn reference(items: &[Evidence], limit: usize) -> Vec<u64> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut versions = BTreeMap::new();
    for x in items {
        let key = (x.verified, x.revision, x.retired);
        let version = versions.entry(x.claim).or_insert(key);
        *version = key.max(*version);
    }
    let mut claims = BTreeMap::new();
    for x in items {
        if x.retired || versions[&x.claim] != (x.verified, x.revision, false) {
            continue;
        }
        let (score, sources) = claims
            .entry(x.claim)
            .or_insert_with(|| (x.relevance, BTreeSet::new()));
        *score = x.relevance.max(*score);
        sources.insert(x.source);
    }
    let mut order: Vec<_> = claims
        .into_iter()
        .map(|(id, (score, sources))| {
            Priority(versions[&id].0, score, sources.len(), std::cmp::Reverse(id))
        })
        .collect();
    order.sort_unstable_by(|a, b| b.cmp(a));
    order.into_iter().take(limit).map(|p| p.3 .0).collect()
}
#[test]
fn rank_oracle() {
    for items in fixtures(0, 5) {
        for limit in [0, 1, 3, 20, 500] {
            assert_eq!(reference(&items, limit), rank(&items, limit))
        }
    }
}
