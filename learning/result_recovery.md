# Read-only recovery and shadow rollout

In 15 historical rounds, three failures passed recovery preconditions.
One engine-busy request had no dispatch. Two requests reached an
acknowledged terminal length. Skipped neighbors were ineligible.
These are replayed decisions, not successful live retries.

A fake validating sender recovered both positive fixtures once. Failed
second attempts, timeouts, partial responses, refusal, uncertain dispatch,
acknowledgement gaps, repeated calls, context overflow, mutations and
unsafe work were covered. The caller owns durable attempt reservation.
Never enable sending in a frozen study. Shadow reports carry separate
per-reference exposure and evidence counts. No causal inference from
exposure. Prior workspace and offline replay suites passed.
