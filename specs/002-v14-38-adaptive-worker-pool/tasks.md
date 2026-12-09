# Tasks: V14.38 Phase 4

- [x] T001 Verify current branch and previous CI; retain closed PR.
- [x] T002 Record owner decision and feature spec/plan/checklist.
- [x] T003 Apply exact prior Rustfmt corrections separately.
- [x] T004 Implement RAM-based admission controller (FR-001/002).
- [x] T005 Enforce admission in dispatch without preemption (FR-003/004).
- [x] T006 Publish coherent batch-scoped counters and GUI labels (FR-005).
- [x] T007 Add deterministic policy/dispatch tests (SC-001/002).
- [x] T008 Verify unchanged journal, cancellation and engine contracts (FR-006).
- [x] T009 Exact-head strict platform/security gates for Phases 3 and 4.
- [x] T010 Converge and record acceptance evidence; Phase 5 next.
- [ ] T011 Phase 8 real 8 GiB load/throughput measurements (deferred).

T004–T008 are source-complete, not CI-passed. T009/T010 remain open.

Run 48225404561 stopped at one Rustfmt difference; a separate style commit corrects it. Source continuation into Phase 5 does not waive Phase 4 acceptance.


### Verified hosted baseline — 2026-12-09

[Run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011) passed every required strict and security job on exact source `4dc7679ae3085a21ef737166ebe839e590df0a11`; see [hosted acceptance evidence](../../docs/V14-38-HOSTED-EVIDENCE.md). The checked CI tasks refer to that tested source, not a claim that subsequent commits passed. Real device, GUI and strength acceptance remain open.
