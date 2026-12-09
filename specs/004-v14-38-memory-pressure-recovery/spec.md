# Feature Specification: V14.38 Phase 6 — Memory Pressure Recovery

Feature: 004-v14-38-memory-pressure-recovery
Branch: dev/v14.38-rules-resource
Status: source implementation pending CI acceptance.

Owner direction: continue V14.38 without hard CPU quota, with PR #3
closed and master untouched. Repair previous formatting independently.
Prior strict compilation and tests must still pass before acceptance.

## User stories
- US1: A GUI headless Self-play batch pauses on confirmed memory pressure,
  releases search/pool resources, and continues from its durable journal
  after RAM stabilizes.
- US2: While waiting, the dashboard identifies recovery state, episode
  count, retries and aggregate elapsed waiting time.
- US3: Stop cancels waiting and leaves all durable data intact. If memory
  does not recover, offer the existing manual Resume action.
- US4: Corruption, storage failures, unclassified allocation failures and
  other errors are never hidden by retrying them as memory pressure.

## Requirements
- FR-001: Identify errors from the existing memory guard with a typed
  marker wrapped in io::ErrorKind::OutOfMemory. Do not retry arbitrary
  OutOfMemory or other errors. Retain existing guard thresholds:
  RSS >=2048 MiB or available RAM <1536 MiB.
- FR-002: Recovery wraps complete batch attempts; wait only after the
  attempt returned and all local search, pool and projection state dropped.
  Maintain caller's existing exclusive project-data lock.
- FR-003: Resume after three consecutive valid samples at RSS <=1536 MiB
  and available >=2048 MiB. Sample about once per second, unknown or
  intermediate samples reset the streak. Up to 60 samples per episode,
  at most two episodes per invocation. Sleep in 100 ms cancellable slices;
  actual elapsed time depends on scheduler and sampling overhead.
- FR-004: Resume existing active journal under the existing lock; if
  pressure occurred before a new header was written, retry the same fresh
  request. Never adopt a preexisting pending batch on a fresh request.
  Preserve run ID, seed, move order, schema, worker checkpoint validation
  and deterministic engine choices.
- FR-005: Public opt-in recovering API for GUI headless Self-play.
  Existing CLI/API behavior remains unchanged. Stop during wait returns
  paused; cancellation during a history scan is not retried.
- FR-006: Expose coherent recovery snapshot: state, episodes, retries and
  measured elapsed wait milliseconds. Distinguish successful completion,
  cancellation, unresolved memory pressure and ordinary failure.
- FR-007: Tests inject samples, wait and attempts without sleeping:
  hysteresis, unknown sample, wait bound, cancel, retry cap, fresh/resume
  selection, unrelated errors and journal replay with a temporary fixture.
- FR-008: No new dependencies, Cargo.lock, storage schema, engine version,
  CPU quota, PvE search changes, new PR or master merge.

## Acceptance
SC-001: Recovery attempts are bounded and cancellation is responsive.
SC-002: Durable prefix and identity retained across memory retry;
  no duplicate completed record.
SC-003: Typed pressure only, no retry on corrupt data or other errors.
SC-004: Dashboard accurately reports recovery and fallback status.
SC-005: Exact-head Windows/Linux strict checks and security gates pass.
SC-006: Measured 8 GiB device behavior remains Phase 8 acceptance.

## Out of scope
OS RAM/CPU quotas, guaranteed physical RSS decrease, mid-search hard
preemption, recovery from process kill or allocator abort, automatic
restart after application exit, watched matches and PvE, graceful
application shutdown redesign (Phase 7).
