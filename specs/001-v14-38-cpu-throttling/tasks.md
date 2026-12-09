# Tasks: V14.38 Phase 3

## Setup and prerequisites
- [x] T001 Verify roadmap, branch, baseline CI and close PR #3 without merge.
- [x] T002 Write constitution, spec, plan, tasks and requirements checklist.
- [x] T003 Apply four exact Expert II Rustfmt corrections in a separate commit.
- [x] T004 Verify repaired Expert II baseline and all prior regression tests.

## US1 — Cooperative policy
- [x] T005 Implement CPU hysteresis and interruptible bounded waiting in resources.rs (FR-001–004).
- [x] T006 Add deterministic unit tests for policy, wait bound and cancellation (SC-001).
- [x] T007 Integrate sequential fresh search only (FR-001, FR-006).
- [x] T008 Integrate parallel worker fresh search only (FR-001, FR-006).

## US2 — Telemetry
- [x] T009 Add batch-scoped atomic wait counters and read-only snapshot (FR-005).
- [x] T010 Display aggregate worker wait events and elapsed time in GUI (SC-004).
- [x] T011 Test counter accounting/reset (SC-001).

## US3 — Recovery and acceptance
- [x] T012 Review cancellation, cached replay, worker order and checkpoint compatibility (FR-003, FR-006).
- [x] T013 Run exact-head Windows/Linux strict checks and security gates (FR-007).
- [x] T014 Converge against requirements; close any gaps. Record CI links and actual results.
- [ ] T015 Phase 8 target-device benchmark: measure CPU, throughput, UI responsiveness and wait impact (FR-008).

Owner subsequently authorized proceeding with Phase 4 while Phase 3 CI is pending; no hard CPU quota and no acceptance waiver. T015 is an explicit
deferred measurement, not a completed requirement. No merge or new PR.

Implementation review: requirements map to resources/throttle.rs,
resources.rs, parallel.rs, lib.rs and src/selfplay.rs. T005–T012 are
source-complete, not CI-passed. T004, T013 and T014 remain open pending
exact-head evidence.

Run 48224435085 failed formatting; three exact corrections committed separately. Phase 3 CI acceptance remains open. No OS quota implementation planned.


### Verified hosted baseline — 2026-12-09

[Run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011) passed every required strict and security job on exact source `4dc7679ae3085a21ef737166ebe839e590df0a11`; see [hosted acceptance evidence](../../docs/V14-38-HOSTED-EVIDENCE.md). The checked CI tasks refer to that tested source, not a claim that subsequent commits passed. Real device, GUI and strength acceptance remain open.
