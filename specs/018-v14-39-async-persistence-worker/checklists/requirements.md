# Requirements and acceptance checklist

| Requirement | Test/evidence required |
|---|---|
| FR-001 | capacity one outstanding, Full retains data, no unbounded admission or blocking GUI |
| FR-002 | single worker, spawn failure, lock survives actual worker, join outside update |
| FR-003 | wrong-kind/stale/duplicate ACK, generation, checked ID exhaustion, panic retention |
| FR-004 | saved only on ACK, normal order, clock-only coalescing, structural gate, tombstone, forced close |
| FR-005 | exact immutable history retry, stage/projection recovery, barrier, deferred Bot and clock |
| FR-006 | actual batch writer exclusion, refresh/revision guard, separate path audit |
| FR-007 | explicit fake clock, capped attempts, permanent block and explicit retry |
| FR-008 | closing ACK handling, actual drain, history/session/preferences order, exit/join, no premature close |
| FR-009 | bounded diagnostics, no secrets or payload logging, existing validation |
| FR-010 | deterministic faults/restart, measured latency/memory, applicable exact-head strict CI |

- [x] Baseline f220ff0 run 48267725947 complete, six applicable success, ten skips.
- [x] Scope and ownership map documented against constitution and Phase 3.4.
- [x] Planning commit c213d46 exact-head CI run 48269151512 accepted (six applicable success, ten skips).
- [ ] Functional requirements traced to passing tests and existing regressions retained.
- [ ] No schema, dependency or version change; no move-evaluation UI.
- [ ] Exact source SHA, run/job evidence and conditional skips recorded.
- [ ] Target desktop/8 GiB UAT recorded separately.
- [ ] Phase acceptance and integration gates satisfied.

No runtime checks claimed by this specification.

## 3.5A evidence pending

Transport candidate covers one-flight, nonblocking admission/poll, checked transport ID, matching ACK, error/ambiguous payload retention and one worker with explicit join. Ten tests authored, not yet verified. No runtime wiring, typed structural generation or byte cap, actual lock ownership, global batch exclusion, retry policy or durable queue. T002/T003 remain open until exact candidate CI succeeds.


Run 48271028985 at 699e296 failed strict_source and Ubuntu/Windows Verify due to one Rustfmt hunk (serial_writer.rs:184). Resolve, Audit, Gitleaks and independent original Clippy passed (original_clippy_exit=0). Verify stopped before tests. Apply exact formatting hunk only; new HEAD CI required, T002/T003 remain unverified. No logic or gate changes. Phase 3.5B remains blocked until acceptance.

- [x] Phase 3.5A exact-head 15f8b0c run 48271971910 accepted (six applicable, ten skips).
- [x] Phase 3.5B scheduler foundation accepted by owner on 2026-12-18 with remaining CI requirement waived. At f61d75a, local Windows workspace tests, fmt and strict Clippy passed; run 50225066345 passed strict Windows/Linux verify, resolve, audit and Gitleaks. The strict_source job was skipped, not passed. Runtime acceptance remains open.

| Requirement | Phase 3.5B scheduler foundation test trace |
|---|---|
| FR-001 | oversized_snapshot_is_rejected_before_admission; normal_preferences_first_and_saved_only_after_ack |
| FR-003 | wrong_kind_and_generation_do_not_advance_saved; stale_id_and_duplicate_ack_never_release_new_flight; generation_exhaustion_keeps_desired_unchanged; panic_preserves_unknown_flight_and_disallows_restart |
| FR-004 | clock_coalescing_keeps_inflight_snapshot_immutable; tombstone_must_be_acknowledged_before_new_live_session; structural_changes_gate_even_during_clock_write; normal_preferences_first_and_saved_only_after_ack; async_snapshot_scheduler_uses_desktop_types_and_fake_store |
| FR-007/009 | retry_is_bounded_and_reuses_identical_command; permanent_preferences_failure_does_not_starve_session; force_session_first_does_not_override_backoff; panic_preserves_unknown_flight_and_disallows_restart |

Phase 3.5B is a scheduler foundation only: no actual GUI activation, pre-mutation input wiring, history barrier/batch exclusion, shutdown/lock lifetime or UAT. Preserve open FR-002/005/006/008/010 runtime acceptance.

Phase 3.5B repair: run 48343722112 on 2c9544f had failed Windows job 148445155821 and Ubuntu job 148445155851 at required rustfmt (three hunks in snapshot_writer.rs, one extra blank line in persistence_controller.rs); neither verify reached tests. Exact format-only commit 4812946, then a separate source review repair: compute retry-slot kind before moving the Operation into that slot, avoiding a move-before-borrow in assignment evaluation. No change to retry policy, tests or quality gates. Strict-source/audit were still running at the observation; new exact-head CI is required. All T004–T006 remain pending.
