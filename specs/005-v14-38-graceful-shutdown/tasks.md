# Tasks: V14.38 Phase 7

- [x] T001 Verify branch, PR, previous CI and exact Iced API.
- [x] T002 Specify lifecycle, cancellation and final-save contract.
- [x] T003 Repair exact four Phase 6 formatting differences.
- [x] T004 Implement work tracker and shutdown retry gate.
- [x] T005 Register every GUI asynchronous worker and intercept close.
- [x] T006 Cancel all interactive/watched search paths and suppress stale moves.
- [x] T007 Drain, persist and close; show blocked shutdown status.
- [x] T008 Add deterministic lifecycle and cancellation regression tests.
- [x] T009 Exact-head strict platform/security gates for all accumulated work.
- [x] T010 Converge and record evidence; Phase 8 next.
- [ ] T011 Real GUI close/cancel/recovery tests and measured latency (Phase 8).

T004–T008 are source-complete; CI execution and real GUI acceptance remain open. No forced close timeout is introduced.

Run 48230702121 failed two Rustfmt differences; branch commit 62d21ec applies both exact corrections. Phase 8 verifies accumulated phases before acceptance.


### Verified hosted baseline — 2026-12-09

[Run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011) passed every required strict and security job on exact source `4dc7679ae3085a21ef737166ebe839e590df0a11`; see [hosted acceptance evidence](../../docs/V14-38-HOSTED-EVIDENCE.md). The checked CI tasks refer to that tested source, not a claim that subsequent commits passed. Real device, GUI and strength acceptance remain open.
