# Tasks: V14.38 Phase 8

- [x] T001 Verify current branch, closed PR, prior CI and roadmap.
- [x] T002 Define acceptance contract.
- [x] T003 Verify exact Phase 7 formatting correction (62d21ec).
- [x] T004 Enable extended and independent source gates.
- [x] T005 Add cross-platform optimized benchmark/build and CSV validator.
- [x] T006 Add actual-engine profiles and aggregate hosted gate.
- [x] T007 Add target-device/manual endurance and gameplay checklist.
- [ ] T008 Validate workflow and validator execution.
- [ ] T009 Fix all exact-head CI build/test/lint/security failures.
- [ ] T010 Review actual benchmark, stress, build and hosted gate evidence.
- [ ] T011 Perform 8 GiB GUI/recovery/cancel/gameplay tests.
- [ ] T012 Prepare versioned RC and exact package verification; seek owner
  decision before merging or publishing.

Do not mark acceptance based on scheduled execution. All Phase 3–7
acceptance tasks remain open until verified. No new CPU quota or PR.

T004–T007 are source-complete. T008–T012 remain open until execution and review; no hosted/device PASS recorded.

### CI convergence — 2026-12-09

Run [48233128987](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233128987) at `2ee4853` passed Resolve, Cargo Audit, Gitleaks and original Rustfmt. Independent strict source job 148061857980 reported original_format_exit=0 and original_clippy_exit=101 (`clippy::some_filter`, caro-engine/src/lib.rs:372). Apply the exact suggested `then_some` correction; retain -D warnings. Both platform verify jobs were still running at this snapshot; their logs were unavailable until completion. Extend existing exact-SHA concurrency grouping to the V14.38 branch so a repair push does not cancel older diagnostic evidence. T008–T012 remain open; the final acceptance evidence must match the new HEAD.
