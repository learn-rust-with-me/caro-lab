# Tasks

- [x] T001 Confirm exact baseline f220ff0 (run 48267725947 success); author spec/plan/tasks/checklist and ownership map; confirm spec 018 available.
- [ ] T002 Source candidate: bounded command/ACK, one-flight admission, Full/Disconnected retention tests (FR-001,003). Exact-head CI pending.
- [ ] T003 Source candidate: generic single writer and explicit join foundation; shared path/batch/catalog audit (FR-002,006). Exact-head CI pending; actual runtime lock and exclusion remain T007/T008.
- [ ] T004 Checked request IDs, generation, matching ACK and saved snapshot tests (FR-003,004).
- [ ] T005 Bounded retry, fake clock, permanent errors, disconnect/panic (FR-007,009).
- [ ] T006 Preferences/session scheduling, structural gating, clock coalescing and tombstones (FR-004).
- [ ] T007 History prepare/commit, immutable retry, Phase 3.4 barrier and completion routing; batch/refresh exclusivity (FR-005,006).
- [ ] T008 Shutdown state machine, actual tickets, close ACK, flush order, worker exit/join and lock (FR-002,008).
- [ ] T009 Deterministic isolated fault and restart tests, including ambiguous stage/projection (FR-001–010).
- [ ] T010 Controlled slow-store latency and memory measurements; separate GUI/8 GiB UAT (FR-010).
- [ ] T011 Exact-head strict CI and evidence, README checkpoint; integration and release remain separate.

T001 is documentation/analysis only. T002/T003 after exact-head planning CI; T004/T005 before runtime snapshot/history admission, T006/T007 before T008, T009/T010 before T011. Update README per slice, do not weaken quality gates, do not treat conditional skips as PASS. 

## Phase 3.5A candidate

Planning HEAD c213d46 passed run 48269151512 (six applicable, ten skips): Rust dependency audit 148182185561; resolve 148182186120; Gitleaks secret scan 148182186172; strict_source 148182776099; verify (ubuntu-24.04) 148182776162; verify (windows-2022) 148182776206. Public caro-storage::serial_writer added, no runtime switch. Ten regression tests authored: full (queued/ACK waiting and defensive mailbox), pre-admission disconnect, wrong/duplicate ACK, ID exhaustion, serial real worker + close, write error payload retention, panic ambiguity, idle join. Local compiler unavailable. Await exact-head hosted CI, do not check T002/T003 yet. Generic byte bounds, typed kind/generation, retry, storage durability and real lock/batch lifetime remain subsequent tasks.


Run 48271028985 at 699e296 failed strict_source and Ubuntu/Windows Verify due to one Rustfmt hunk (serial_writer.rs:184). Resolve, Audit, Gitleaks and independent original Clippy passed (original_clippy_exit=0). Verify stopped before tests. Apply exact formatting hunk only; new HEAD CI required, T002/T003 remain unverified. No logic or gate changes. Phase 3.5B remains blocked until acceptance.
