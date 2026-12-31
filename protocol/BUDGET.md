# Accord 7 alpha · optional budget negotiation

The caller retains history. The Rust [budget module](src/budget.rs) wraps the existing authenticated handshake. Existing v1 calls are unchanged. The extension is opt-in for a cooperating caller and receiver.

## Integration

1. Use a trusted deployment epoch that changes with model, serving settings, tokenizer, template and reasoning level. Choose a workload class **before** generation. Use a distinct private file per scope and a single writer. History::load rechecks the epoch, class and limits, returning a cold profile on scope change. It stores a scope digest and at most 64 numeric observations, with atomic replacement. It does not authenticate local files. Protect the directory. Reject unknown limits before planning.
2. Count the fully rendered next request including tools, cached history, new content and attachments. Use History::plan. Pass the offer to budget::hello. The extension binds input count, request digest, scope, limits, forecast, reservation, grant and SEND or COMPACT into the authenticated policy. Request content is withheld until ACK. The receiver independently recomputes its decision from the same trusted profile snapshot. Disagreement or a changed request fails closed.
3. A confirmed COMPACT has no job handle. Summarize on the host, preserve required facts, recount and open a fresh handshake. Bound attempts. A SEND allows the committed body only. Recount on receipt with the trusted tokenizer or reuse a protected count bound to that exact rendered body. Enforce the returned generation grant at the engine. Separate hosts need synchronized policy snapshots. The example uses two independent reads in one process.
4. Update once per finished, validated request. Include reasoning in generated tokens exactly once. Do not infer usage from visible text. On truncation clear observations to restore full headroom. Keep unknown counts out. This version predicts from prior jobs without paid calibration calls.

The point prediction is the upper median of recent observations. Its cold value is half the maximum output. The reservation stays at full maximum for the first four completed observations in a class. It then uses empirical p95 plus 25%, bounded by configured minimum and maximum. The grant is the smaller of the hard output maximum and remaining physical capacity. A reservation is **not** a forced generation cutoff. To run in advisory mode, keep minimum equal to maximum. Never rely on the learned reserve as an unconditional upper bound.

## Matched experiment · 2026-12-28

Workshop digest ef865cf6147e5c176ed4dab56c9bf7181201fbe4012a3e0388a0f8b89befe734. Tested on baseline 6dde547. The local OpenCode installation declares 262,144 context, 245,760 input, 16,384 output, 114,688 reserved and 16,384 recent preservation. Its explicit-input branch triggers after reported usage reaches 131,072. The old and current pre-extension versions do not implement budget negotiation. The control reproduces the installed threshold in the benchmark harness. It does not run the actual OpenCode summarizer.

### Live inference

Three 16-turn local DeepSeek Flash 1214 conversations per policy, identical incoming synthetic facts and background notes, alternating order, temperature zero, thinking disabled. To cross boundaries frequently without long production requests, scaled to 4,096 total, 3,840 input, 256 output and 2,048 previous-step trigger. Both paths enforce hard bounds, use the same token count API and the same deterministic summary of all named records plus the latest prior turn. Compaction receives only earlier messages. Questions request one or multiple IDs. Exact answers require the expected values in order. Recall scores earlier values, including repeated queries. Generation caps remained 256 for all 48 adaptive sends. Profiles carry across conversations by task class.

| Metric | Current threshold | Next request + forecast |
|---|---:|---:|
| Exact answers | 48/48 | 48/48 |
| Earlier values recalled | 87/87 | 87/87 |
| Compactions by conversation | 2, 2, 2 | 1, 1, 1 |
| Prompt tokens including cached tokens | 63,789 | 84,789 |
| Generated tokens | 342 | 342 |
| Input accounting matched | 48/48 | 48/48 |
| Truncations or unsafe sends | 0 | 0 |
| Total active seconds | 75.463 | 75.211 |
| Median seconds | 1.757 | 1.790 |
| p95 seconds | 2.599 | 2.679 |
| Correct answers per active second | 0.636 | 0.638 |

Timing includes token counting, local compaction when triggered, generation and adaptive negotiation and profile writes. It excludes idle waits. Median paired difference +8 ms with exploratory paired bootstrap interval −172 to +108 ms. Turns share history and cache and are not independent. No reliable speed improvement. Fewer summaries increased input by 32.9%. API billing cannot be inferred from cached input totals.

Mean absolute prediction error in tokens by conversation was 15.813, 0.375 and 0.375. Excluding the first observation of each class it was 0.429, 0.375 and 0.375. 43/48 predictions were exact. All 48 reservations covered consumption. The apparent improvement largely reflects learning two very short output formats. All three adaptive compactions would also occur with a full static reserve.

An initial repeated-filler canary failed recall on both first answers. It exposed a benchmark bug where a cached request reported one uncached token plus 309 cached tokens. The harness now sums uncached, cache-read and cache-creation fields. The paired study used varied neutral notes after the canary. The corrected run stopped once for a busy engine after seven pairs. It resumed from those verified, uncompacted synthetic turns, reconstructing the answers with canonical spacing and matching every prior forecast. There were no missing pairs. The perfect score applies to the revised workload alone.

### Unseen usage and full-scale replay

A chronological replay of 229 local OpenCode completion counters across two sessions used the older local route label, 218 tool-call steps and 11 stops. No prompts or generated text were read. One unclassified workload profile predicted each observation before ingestion. Actual usage averaged 631 generated tokens. Mean absolute error was 363 versus 392 for a running mean initialized at the same cold value. First and last 76 observations had mean absolute errors of 229 and 616 as mean demand rose from 249 to 1,144. Only 217/229 reservations covered actual usage (94.8%). Largest underprediction of the reserve was 12,681 tokens. These are forecast misses, not observed truncations.

At configured full size, 30 modeled sessions × 24 turns add 6,000–14,000 synthetic input tokens per turn and cycle through the observed generation sizes. Model summaries reset prior state to 16,384 tokens. Threshold policy compacted 37 times. Checking the next request while always reserving full output compacted 18 times. Learned reservation also compacted 18 times, with identical input totals. All modeled requests fit. This is arithmetic replay, without live full-window latency or retention evidence.

**Decision.** Keep the extension opt-in. Trial exact next-request checks with a full fixed output allowance first. The installed input cap already protects almost the full output window. Learning did not remove an additional compaction here. Continue measuring rare long reasoning bursts and real summarization losses before changing production.

## Reproduce

Run `cargo test --locked -p accord-protocol` and `cargo build --locked --release -p accord-protocol --example forecast`. With Python 3.12, httpx 0.28.1 and the release example executable as BIN:

- `python benchmarks/budget_study.py BIN API_PORT METRICS_PORT` writes live JSONL to stdout. Use a private loopback single-model Messages API with count_tokens and idle metrics as in compare_http.py. Requires authorized inference. Leave BUDGET_RESUME unset for fresh tests.
- `python benchmarks/budget_study.py BIN usage.json` writes offline replay JSONL. The private input is an ordered array of [visible output count, separate reasoning count, finish type, total context count]. Raw personal usage is excluded.
- `python benchmarks/budget_report.py live.jsonl replay.jsonl` summarizes both. Keep local traces private. Aggregate evidence and the synthetic live rows can be shared separately.

The isolated candidate passed 54 ordinary workspace tests, the separate Windows status matrix, six gateway checks, nine invalid plans, two recovered refinements and three identical prior journal exports.
