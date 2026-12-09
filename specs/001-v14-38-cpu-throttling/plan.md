# Implementation Plan: CPU Throttling & Telemetry

**Spec**: spec.md | **Roadmap phase**: 3 | **Target**: Rust / Iced

## Summary
Reuse the existing cached cross-platform CPU sampler. A small worker-local
hysteresis state controls cooperative pre-search delay; atomic batch-scoped
statistics are shared by all workers. Keep the search itself untouched.

## Technical context
- Existing resources.rs normalizes process and system CPU over a one-second
  sampling window; sampling can be absent.
- run_batch_with_workers computes fresh sequential moves; parallel Pool
  computes checkpointed matches. Only the coordinator writes the journal.
- Progress is already an atomic/mutex-backed GUI snapshot source.
- No dependencies, API break for BatchOptions or persisted format change.

## Constitution check
Correctness: unchanged rule and engine choices. Resource bounds: 200 ms
requested delay, 25 ms cancellation slices, existing worker maximum.
Evidence: exact-head strict Windows/Linux CI. Recovery: fresh moves only.
Branch: owner closed PR #3; preserve branch, no new PR or merge.

## Design
- resources.rs: internal CpuThrottle and ThrottleStats; public immutable
  ThrottleSnapshot with events and aggregate waited_ms. Finite range-checked
  samples drive policy; test sleep injection avoids flaky wall-clock tests.
- lib.rs: initialize/reset batch counters, own sequential throttle, clone
  stats into Pool, wait only when fresh search is needed.
- parallel.rs: local throttle per match computation; shared stats per pool.
  Check stop token during waits; no changes to ordered delivery or checkpoint.
- src/selfplay.rs: show actual counters with explicit aggregate time label.
- Existing CPU sampler unchanged; no timing-based search cutoff in batch.

## Validation
Run cargo fmt --all -- --check; cargo test --locked -p caro-selfplay;
cargo test --locked --workspace; cargo clippy --locked --workspace
--all-targets -- -D warnings, plus existing audit and secret scan.
Target-device load and latency evidence deferred to Phase 8.

## Risk
The soft delay cannot cap CPU while a move is being computed; on slow
machines one search may dominate CPU. CPU samples may be unavailable or
host-wide (including unrelated processes). Throttling trades throughput
for yield opportunities. Cancellation timing depends on the scheduler.
If baseline Expert II still fails CI, repair before accepting this feature.
