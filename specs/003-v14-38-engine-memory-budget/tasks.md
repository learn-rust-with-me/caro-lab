# Tasks: V14.38 Phase 5

- [x] T001 Verify branch, closed PR and Phase 4 CI.
- [x] T002 Record specification, plan and owner no-quota decision.
- [x] T003 Correct the exact Phase 4 formatting difference separately.
- [x] T004 Implement packed full-board verification and fallible bounded table (FR-001/002/003).
- [x] T005 Integrate legacy search with deterministic retention and explicit allocation-failure handling (FR-003/005).
- [x] T006 Integrate Expert table and allocation diagnostics (FR-003/004).
- [x] T007 Extend benchmark CSV and add deterministic regression tests (FR-004/006).
- [x] T008 Review unchanged proof bounds, schema and checkpoint contract (FR-005).
- [x] T009 Exact-head strict CI for all accumulated changes (FR-007).
- [x] T010 Converge against requirements; document acceptance evidence.
- [ ] T011 Actual 8 GiB RSS/throughput/strength measurements (Phase 8, deferred).

No new PR or master merge. Do not mark CI or benchmark complete without evidence.

T004–T008 are source-complete, not CI-passed. Allocation-failure paths are reviewed but no actual OOM was induced. T009/T010 remain open.

Run 48226511176 failed one Rustfmt difference in expert_benchmark.rs. Exact formatting corrected in a separate commit. Source continuation does not waive Phase 5 CI, actual RSS or strength acceptance.


### Verified hosted baseline — 2026-12-09

[Run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011) passed every required strict and security job on exact source `4dc7679ae3085a21ef737166ebe839e590df0a11`; see [hosted acceptance evidence](../../docs/V14-38-HOSTED-EVIDENCE.md). The checked CI tasks refer to that tested source, not a claim that subsequent commits passed. Real device, GUI and strength acceptance remain open.
