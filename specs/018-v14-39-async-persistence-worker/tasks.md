# Tasks

- [x] T001 Confirm exact baseline f220ff0 (run 48267725947 success); author spec/plan/tasks/checklist and ownership map; confirm spec 018 available.
- [x] T002 Bounded command/ACK, one-flight admission and retention foundation verified at 15f8b0c (48271971910).
- [x] T003 Generic serial writer and explicit join foundation verified at 15f8b0c (48271971910); actual lock and shared-path exclusion remain T007/T008.
- [ ] T004 Typed command, checked generation, ID/Arc/kind/generation ACK and saved snapshot candidate; exact-head CI pending.
- [ ] T005 Per-kind bounded retry, fake clock, permanent errors, disconnect/panic candidate; exact-head CI pending.
- [ ] T006 Snapshot scheduling, structural gating, clock coalescing and tombstone candidate; exact-head CI pending; Game runtime wiring deferred to T007/T008.
- [ ] T007 History prepare/commit, immutable retry, Phase 3.4 barrier and completion routing; batch/refresh exclusivity (FR-005,006).
- [ ] T008 Shutdown state machine, actual tickets, close ACK, flush order, worker exit/join and lock (FR-002,008).
- [ ] T009 Deterministic isolated fault and restart tests, including ambiguous stage/projection (FR-001–010).
- [ ] T010 Controlled slow-store latency and memory measurements; separate GUI/8 GiB UAT (FR-010).
- [ ] T011 Exact-head strict CI and evidence, README checkpoint; integration and release remain separate.

T001 is documentation/analysis only. T002/T003 after exact-head planning CI; T004/T005 before runtime snapshot/history admission, T006/T007 before T008, T009/T010 before T011. Update README per slice, do not weaken quality gates, do not treat conditional skips as PASS. 

## Phase 3.5A candidate

Planning HEAD c213d46 passed run 48269151512 (six applicable, ten skips): Rust dependency audit 148182185561; resolve 148182186120; Gitleaks secret scan 148182186172; strict_source 148182776099; verify (ubuntu-24.04) 148182776162; verify (windows-2022) 148182776206. Public caro-storage::serial_writer added, no runtime switch. Ten regression tests authored: full (queued/ACK waiting and defensive mailbox), pre-admission disconnect, wrong/duplicate ACK, ID exhaustion, serial real worker + close, write error payload retention, panic ambiguity, idle join. Local compiler unavailable. Await exact-head hosted CI, do not check T002/T003 yet. Generic byte bounds, typed kind/generation, retry, storage durability and real lock/batch lifetime remain subsequent tasks.


Run 48271028985 at 699e296 failed strict_source and Ubuntu/Windows Verify due to one Rustfmt hunk (serial_writer.rs:184). Resolve, Audit, Gitleaks and independent original Clippy passed (original_clippy_exit=0). Verify stopped before tests. Apply exact formatting hunk only; new HEAD CI required, T002/T003 remain unverified. No logic or gate changes. Phase 3.5B remains blocked until acceptance.


## Phase 3.5B — snapshot scheduling candidate (T004–T006)

Baseline 15f8b0c exact run 48271971910 completed success: resolve 148191853053; Gitleaks secret scan 148191853656; Rust dependency audit 148191853704; strict_source 148192110060; verify (windows-2022) 148192110174; verify (ubuntu-24.04) 148192110179; 10 conditional skips. T002/T003 foundation accepted, not runtime lock acceptance. Added caro-storage::snapshot_writer with typed session/preferences commands, transport ID plus kind/generation stamp and Arc identity validation, checked structural generation, distinct desired/in-flight/saved snapshots. Conservative serialized payload bounds reserve 128 bytes for the version/generation envelope (session 1 MiB, preferences 64 KiB). Structural transition gate rejects conflicting proposed changes before mutation; same-generation clock changes may coalesce; five-second clock policy from last ACK, tombstone must ACK before new live session. Retry slots are bounded per kind, same immutable command, five attempts including initial, 250/500/1000/2000 ms delays (5 s ceiling), only Interrupted/WouldBlock/TimedOut automatic, others blocked until explicit retry; unknown transport/protocol outcomes fail closed and never auto-restart. Normal eligible preferences first then session; blocked preferences need not starve session; final force session first and does not bypass retry. Diagnostics are error kind and bounded counters, not raw payload/errors. Worker adapter for existing desktop Store and structural comparison for actual Session; 12 scheduler regression tests plus one desktop-typed fake-store test authored. No local Rust toolchain, candidate CI pending; tests not claimed passed. No runtime activation, no dual writer, no schema/dependency/lockfile/version/workflow/engine changes. T007 must enforce history barrier, actual batch/catalog exclusivity, and pre-mutation gating in Game; T008 must wire worker ownership, shutdown and lock lifetime. Until these pass keep existing synchronous GUI behavior. Payload caps bound serialized representation, not total memory; snapshot capture/serialization remain CPU work. No UAT/performance/release acceptance.

Phase 3.5B repair: run 48343722112 on 2c9544f had failed Windows job 148445155821 and Ubuntu job 148445155851 at required rustfmt (three hunks in snapshot_writer.rs, one extra blank line in persistence_controller.rs); neither verify reached tests. Exact format-only commit 4812946, then a separate source review repair: compute retry-slot kind before moving the Operation into that slot, avoiding a move-before-borrow in assignment evaluation. No change to retry policy, tests or quality gates. Strict-source/audit were still running at the observation; new exact-head CI is required. All T004–T006 remain pending.
