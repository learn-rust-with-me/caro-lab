# Feature Specification: V14.38 Phase 3 — CPU Throttling & Telemetry

**Feature**: 001-v14-38-cpu-throttling
**Branch**: dev/v14.38-rules-resource
**Status**: implementation target; acceptance pending
**Roadmap**: docs/V14-38-RULES-RESOURCE.md

## User Scenarios & Testing

### US1 — Responsive background training (P1)
As a player running headless Self-play on an 8 GiB desktop, I want background
searches to yield between newly computed moves when CPU load is high.
The same policy applies to one-worker and multi-worker batches. There is
no hard CPU quota and no promise that a running search can be preempted.

**Acceptance**: high valid CPU samples activate bounded waits; recovery
samples deactivate them with hysteresis. Cached moves and journal replay
do not wait. Interactive human-vs-bot and watched matches are unaffected.

### US2 — Inspect throttling (P1)
As a player I want to see actual cumulative worker wait events and elapsed
worker-wait milliseconds in the existing Self-play dashboard.
**Acceptance**: counters begin at zero for each batch, are safe across
workers and distinguish aggregate worker time from wall time.

### US3 — Stop and recover (P1)
As a player I want cancellation during throttling to return without
starting a new search or writing an unfinished move.
**Acceptance**: waits are interruptible in at most 25 ms sleep slices
(subject to OS scheduling); durable prefixes and deterministic search
choices are preserved. Unavailable CPU sampling falls back to no wait.

## Functional Requirements
- FR-001: Apply a cooperative policy before fresh background searches only.
- FR-002: Enter throttling at process >=50% OR system >=85%; leave at
  process <=40% AND system <=75%. Percentages are normalized to total
  logical CPU capacity; thresholds are defaults, not OS limits.
- FR-003: Wait at most 200 ms requested per fresh move in 25 ms slices,
  checking cancellation before, during and after the wait.
- FR-004: Missing or invalid samples clear throttling and do not block.
- FR-005: Count wait events and measured elapsed worker-wait milliseconds
  using thread-safe, batch-scoped counters; expose them in the dashboard.
- FR-006: Do not change engine versions, node/depth limits, search order,
  history schema, checkpoint format, worker count or legacy data.
- FR-007: Retain exact-head strict CI; verify both Windows and Linux.
- FR-008: Record actual responsiveness/CPU and throughput on the target
  8 GiB device in Phase 8; do not infer these from unit tests.

## Out of Scope
Dynamic worker-count changes (Phase 4), hard memory budgets (Phase 5),
memory recovery (Phase 6), full shutdown redesign (Phase 7), OS scheduling
quotas, user-configurable thresholds and throttling within an engine search.

## Success Criteria
SC-001: Deterministic unit tests cover hysteresis, unavailable sample,
bounded waits, cancellation and reset/accounting.
SC-002: Both sequential and parallel fresh search paths call the policy.
SC-003: Existing journal, checkpoint and engine tests still pass on both
strict platform jobs. No new dependencies or Cargo.lock changes.
SC-004: Dashboard reports event count and summed worker wait duration.
SC-005: The branch retains previous owner changes and no PR is opened.
