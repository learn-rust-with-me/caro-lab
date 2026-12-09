# SEAF v0.6.0 — Autonomous Coding Agent

## Objective
Turn a selected source snapshot and operator objective into a bounded AI-assisted
patch proposal with analysis, alternatives, plan, test plan and advisory review.
No generated code is applied or executed before a later sandbox/release gate.

## Requirements
- Six fixed role calls through the v0.5 provider router; deterministic observer and supervisor.
- Explicit source allowlist; bounded regular UTF-8 files, no traversal or symlink components; SHA-256 and exact base snapshot.
- Strict developer JSON with unique exact replacements only for observed files, one edit per file. No create/delete/rename.
- Strict review verdict; no model approval or test-execution claim becomes authority.
- Stop on any invalid proposal, provider/budget error, or context overflow; no auto-retry.
- Report stages, partial patch data, usage, status and false source_modified/tests_executed/approval_granted.
- Offline fixture demo and regression tests; no live billable calls in CI.
- No production changes or merge. Keep existing external dependency versions.
