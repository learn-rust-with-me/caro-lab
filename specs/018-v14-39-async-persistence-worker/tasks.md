# Tasks

- [x] T001 Confirm exact baseline f220ff0 (run 48267725947 success); author spec/plan/tasks/checklist and ownership map; confirm spec 018 available.
- [ ] T002 Bounded command/ACK, one-flight admission, Full/Disconnected retention tests (FR-001,003).
- [ ] T003 Single desktop writer and lifetime foundation; shared path/batch/catalog audit (FR-002,006).
- [ ] T004 Checked request IDs, generation, matching ACK and saved snapshot tests (FR-003,004).
- [ ] T005 Bounded retry, fake clock, permanent errors, disconnect/panic (FR-007,009).
- [ ] T006 Preferences/session scheduling, structural gating, clock coalescing and tombstones (FR-004).
- [ ] T007 History prepare/commit, immutable retry, Phase 3.4 barrier and completion routing; batch/refresh exclusivity (FR-005,006).
- [ ] T008 Shutdown state machine, actual tickets, close ACK, flush order, worker exit/join and lock (FR-002,008).
- [ ] T009 Deterministic isolated fault and restart tests, including ambiguous stage/projection (FR-001–010).
- [ ] T010 Controlled slow-store latency and memory measurements; separate GUI/8 GiB UAT (FR-010).
- [ ] T011 Exact-head strict CI and evidence, README checkpoint; integration and release remain separate.

T001 is documentation/analysis only. T002/T003 after exact-head planning CI; T004/T005 before runtime snapshot/history admission, T006/T007 before T008, T009/T010 before T011. Update README per slice, do not weaken quality gates, do not treat conditional skips as PASS. 
