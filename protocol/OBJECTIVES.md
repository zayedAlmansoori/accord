# Accord 7 alpha · opt-in verified objectives

Use `accord_protocol::objective::resolve` around a single synchronous operation. Existing v1 peers, authenticated frames, configuration and job formats are unchanged. See [the live example](../gateway/examples/objectives.rs). It reads one trusted adapter configuration on stdin. Keep executable arguments and credentials private.

## Contract

* A trusted host chooses read-only or potentially mutating access. Default to MayWrite if unsure. Prepare rechecks the route, capability, intent and available budget before every dispatch. A previous issue can trigger host clarification or an approved alternative. Never relax permissions or infer consent from a reply.
* Budget inputs use the same unit. Include framing, history and tools when counting tokens. Unknown verified capacity blocks the job even when an advertised value exists. Optional `calibrate` tries at most eight approved ascending synthetic sizes, stopping at failed accounting or integrity checks. A changed epoch invalidates accumulated evidence. The host must independently measure consumption and input integrity, include a generation reserve, bound probe cost and respect cancellation. A verified lower bound cannot establish the maximum or long-context reasoning quality.
* Dispatch through a fresh authenticated job with an enforced deadline per attempt. Use an epoch tied to actual deployment and policy. Do not treat a model's claim as evidence. The verifier must check the requested objective independently. Bind external artifacts to this job. Never trust a status notice as generated content.
* At most three preparation steps and two read-only sends. A possibly mutating operation gets at most one send. Missing verification after such a send returns OutcomeUnknown and requires reconciliation. No automatic write replay. Report includes failed checks, sends and terminal status. The caller owns persistence across restarts, callback deadlines and idempotency across separate invocations. This API cannot stop a blocking callback or guarantee exactly-once external effects.

## Evidence on Windows · 2026-12-27

Approved workshop digest `eeb5137fadfa3f6e2abc2c5fc6c8754104d88bc6f915b539435274c7976d76fa`. Gate at least 999 verified out of 1000 with zero false approvals, missing outcomes or repeated uncertain writes. Base b4bd160. Neither that build nor the original dde31a4 exposes this lifecycle. The single-pass reference below is a matched decision control, not a historical binary benchmark.

Each family has 100 seeds, 0–79 development and 80–99 reserved until build. Target decimal (seed + 17) × (zero-based family + 3). Fixture uses repeated addition. Varying the seed changes operands and budget usage while retaining the same fault pattern. Initial obstacle occurs once. Host supplies an admissible plan or the next read-only response is correct. The single-pass control encounters the same first obstacle and exact verifier without recovery.

| First obstacle | Verified | Sends |
|---|---:|---:|
| Missing context | 100 | 100 |
| Advertised window exceeds evidence | 100 | 100 |
| Stale epoch | 100 | 100 |
| Unsupported capability | 100 | 100 |
| Clarification required | 100 | 100 |
| Empty answer | 100 | 200 |
| Malformed text | 100 | 200 |
| Wrong answer | 100 | 200 |
| Dropped result | 100 | 200 |
| Partial result | 100 | 200 |

800/800 development and 200/200 holdout, with repeated holdout 200/200. Single pass 0/1000 by construction. The same grid passed with in-memory authenticated HELLO, ACK, JOB and RESULT exchanges, including a dropped result and a partial marker inside an authenticated payload. No new independent samples from repeats. Ten persistent cases blocked, five unresolved write cases sent once, cancellation, overflow and cross-session result replay rejected. Isolated mutations to verification, epoch and resend checks each failed the suite. No production reliability percentage follows.

After the initial grid, a live smoke check ran multiplication, latest record selection and distinct counting through encrypted local gateway jobs. Codex Astra, Claude Opus 5.6, Kimi K3.1 Pro and local DeepSeek V4.1 Flash 1214 each verified 3/3 first try, twelve sends total. CLI wrappers checked requested model from local provider output. OpenCode adapters checked provider and model IDs. No independent upstream weight attestation. The example checks a conservative transport byte budget, not a live inference context measurement. These were short clean tasks, without induced provider faults. Actual model costs unavailable from these receipts.

Workspace tests passed (51 ordinary plus the Windows status matrix separately). Gateway process checks passed 6/6. Nine invalid plans stopped, two refinement retries recovered and three prior journal exports matched.

## Reproduction

Run from repository root with locked dependencies.

```sh
cargo test --locked --workspace
cargo test --locked -p accord-protocol --test objectives -- --nocapture
cargo test --locked -p accord-protocol --test objectives holdout -- --nocapture
cargo run --locked -p accord-gateway --example verify_ack
```

For a separately authorized live run, pipe a trusted text adapter JSON with timeout 180 into `cargo run --locked -p accord-gateway --example objectives`. This may use provider quota. The example prints only case numbers, receipt identity, attempt counts, issues and status. No provider configuration ships with the test.
