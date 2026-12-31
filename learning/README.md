# Local peer learning

This optional Python host library supplies hints to the existing Accord worker
sidecar. It does not install hooks, train weights or change gateway defaults.

The host owns task scope, identities, origins and the grader. Call
`debrief(request, feedback, challenge)` on a source worker after feedback.
Give `admit` the reply and a local verifier for the new challenge. Keep failed
admissions out of memory. Before sending `hints` use `peers` with the
authorized recipient and scope. A passing prediction is evidence for the
attempt, not proof that the generated prose is correct. Treat notes as
untrusted data, exclude sensitive material and keep execution permissions
outside the model. These tests use synthetic tasks in isolated sessions.

Run `python -B -m unittest discover -s learning` from the repository root.
Run cases.py in a scratch directory to create fixed.json once. Seed 317
generates separate conventions for the two directions. Each entry holds
input and answer batches. Batches 0 and 1 are feedback and admission,
2 through 6 are the five evaluations. Only the local grader sees held
answers. The first direction has Codex teaching Claude, the second reverses
roles. Report exact JSON results, including order of array elements. A
single wrong row fails a batch. Timings and generations vary by provider.
