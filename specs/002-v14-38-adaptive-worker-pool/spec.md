# Feature Specification: V14.38 Phase 4 — Adaptive Worker Pool

Feature: 002-v14-38-adaptive-worker-pool
Branch: dev/v14.38-rules-resource
Status: approved to proceed with source implementation; acceptance pending.

Owner decision: skip hard CPU quotas and continue the roadmap. Preserve
the existing Phase 3 cooperative yield and CPU telemetry, but do not add
CPU quotas, new CPU-driven admission thresholds or engine time limits.
The last Phase 3 CI failed at formatting; repair it in a separate commit.
Phase 4 source work may proceed on the repaired branch; neither phase is
accepted until strict CI passes. This is not a waiver of quality gates.

## User stories
- US1: Background training adapts admission to measured RAM headroom,
  within the existing user-selected and hardware-limited worker count.
- US2: On reduced headroom, existing games finish without interruption;
  new jobs wait until in-flight count is below the target.
- US3: Dashboard shows configured maximum, admission target, in-flight
  games and buffered results; distinguish admission from actual CPU threads.
- US4: Cancellation, journal ordering and checkpoint replay retain their
  existing semantics. No data migration or engine-strength change.

## Requirements
- FR-001: Use current memory sampler, not CPU utilization, for admission.
  Start conservatively at one; cap at selected maximum of one or two.
  A new sample is allowed at most every 500 ms per pool.
- FR-002: Reduce to one at RSS >=1536 MiB or available RAM <2048 MiB.
  Unknown sample also selects one. Restore the configured cap after three
  consecutive healthy samples (RSS <=1280 MiB AND available >=2560 MiB).
  Intermediate samples retain target and reset the recovery streak.
- FR-003: No preemption or removal of threads in Phase 4. Only dispatch
  when in-flight count is below admission target. Preserve the existing
  outstanding bound of twice configured capacity and ordered results.
- FR-004: Existing hard-pressure guard retains its checkpoint-preserving
  stop behavior. Phase 6 will address recovery. No bypass of memory guard.
- FR-005: Batch-scoped snapshot reports configured max, admission target,
  in-flight and buffered results, plus transitions. On drop, clear live
  counts. Sequential path reports cap 1 and no parallel jobs.
- FR-006: Do not modify engine behavior, checkpoint format, dependencies,
  Cargo.lock, or interactive PvE. Do not create a PR or merge master.
- FR-007: Deterministic policy and dispatch tests; strict locked Windows
  and Linux formatting/check/test/Clippy and security gates.

## Acceptance
SC-001: Tests cover healthy recovery, hysteresis, unknown/low RAM and cap 1.
SC-002: Simulated dispatch proves shrink drains without cancel, restores
capacity, never exceeds target for new admission, and maintains ordering.
SC-003: GUI labels live parallel counters; stats clear at pool teardown.
SC-004: Both Phase 3 and Phase 4 source pass exact-head CI.
SC-005: Real 8 GiB device measurements deferred to Phase 8.

## Out of scope
OS CPU quota, automatic worker thread creation/removal, forced cancellation
on admission changes, engine table budget (Phase 5), recovery (Phase 6).
