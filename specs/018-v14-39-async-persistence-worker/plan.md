# Plan — V14.39 Phase 3.5

Baseline f220ff0, exact run 48267725947: resolve 148177315636; Gitleaks secret scan 148177316040; Rust dependency audit 148177316065; verify (ubuntu-24.04) 148177478901; verify (windows-2022) 148177478906; strict_source 148177479077; all success, ten conditional skips. Spec Kit-format documents authored directly, not CLI-generated. T001 only is complete. Do not implement the next slice until the planning commit's exact-head CI is confirmed.

## Ownership map

| Current location | Existing ownership | Proposed boundary |
|---|---|---|
| src/main.rs: main, run_with, close subscription | lock, recover before GUI, tick 200ms | start one writer, observe exit and join outside update while lock held |
| src/persistence_controller.rs: Store, DiskStore, record/retry/sync/flush | blocking GUI writes, saved snapshots, pending barrier | single worker executes Store; controller retains request, schedules and consumes ACK |
| src/persistence_controller.rs: Game::save, autosave, flush_shutdown | match capture, watched duplicate scan, snapshots | capture immutable state on GUI; offload scan/write; frozen history payload before commit |
| src/main.rs: update_with_persistence, update_inner, tick | Phase 3.4 guards, deferred bot, time | ACK before ordinary/closing guards; preserve clock and terminal barrier |
| src/task_controller.rs and src/shutdown.rs | actual RAII tickets, logical IDs, close readiness | actual persistence work separate from idle lifetime and final flush |
| src/history_controller.rs and src/history_view.rs | catalog revision/refresh, page, canonical duplicate scan | exclude shared write overlap, move duplicate scan; async paging remains separate |
| src/main.rs: start_batch/StopSelf/BatchDone; caro-selfplay | separate journal and shared history writer | actual-ticket exclusion and handoff, no batch schema changes |
| src/session.rs and src/preferences.rs | two-slot adapters, separate paths | retain formats, limits and recovery; prove independent paths |
| crates/caro-storage/src/transaction.rs | SQLite durable stage and idempotent JSONL projection | existing commit_history contract, no format changes |

## Design and implementation

- 3.5A (T002/T003): typed command/ACK, one-flight bounded channel, worker foundation. Prefer std channels; retain controller-owned immutable retry payload. Validate actual bounds and no new dependency. Do not switch runtime before foundation tests.
- 3.5B (T004–T006): lifetime and autosave snapshots, checked identity, tombstones/structural gating, bounded retry. Explicit fake-clock and ordering tests.
- 3.5C (T007): terminal history barrier and duplicate prepare/commit split if needed; exact retry identity; batch and refresh ownership exclusion; retain Phase 3.4 routing.
- 3.5D (T008): closing state machine, ACK handling while closing, real worker tickets and exit/join, lock lifetime and failure behavior.
- 3.5E (T009–T011): deterministic faults/restart, latency/memory measurements, exact-head locked strict acceptance, record UAT separately.

Do not hold a controller mutex across disk I/O. Prefer prepare/commit split if enriching on worker would make panic-after-stage retry ambiguous. Retain existing disk adapter validation. If structural transitions cannot be retained within bounds, gate conflicting input; keep rendering and cancellation available. Observe ticket lifetime, not merely logical completion.

## Risks

Pre-stage queued history is volatile; keep previous session until successful history ACK; restart may restore last acknowledged checkpoint, not uncommitted result. Existing SQLite stage recovery covers only durable staged data. Shared batch/history/catalog access needs explicit handoff. ACK delivery during closing and idle writer accounting must avoid circular drain. Tombstones cannot disappear. Queue/payload caps are not total heap or OS latency bounds; GUI reads, serde and filesystem costs remain. No new durable enqueue journal without separate spec. Record measured evidence, not assumptions.


## Phase 3.5B — snapshot scheduling candidate (T004–T006)

Baseline 15f8b0c exact run 48271971910 completed success: resolve 148191853053; Gitleaks secret scan 148191853656; Rust dependency audit 148191853704; strict_source 148192110060; verify (windows-2022) 148192110174; verify (ubuntu-24.04) 148192110179; 10 conditional skips. T002/T003 foundation accepted, not runtime lock acceptance. Added caro-storage::snapshot_writer with typed session/preferences commands, transport ID plus kind/generation stamp and Arc identity validation, checked structural generation, distinct desired/in-flight/saved snapshots. Conservative serialized payload bounds reserve 128 bytes for the version/generation envelope (session 1 MiB, preferences 64 KiB). Structural transition gate rejects conflicting proposed changes before mutation; same-generation clock changes may coalesce; five-second clock policy from last ACK, tombstone must ACK before new live session. Retry slots are bounded per kind, same immutable command, five attempts including initial, 250/500/1000/2000 ms delays (5 s ceiling), only Interrupted/WouldBlock/TimedOut automatic, others blocked until explicit retry; unknown transport/protocol outcomes fail closed and never auto-restart. Normal eligible preferences first then session; blocked preferences need not starve session; final force session first and does not bypass retry. Diagnostics are error kind and bounded counters, not raw payload/errors. Worker adapter for existing desktop Store and structural comparison for actual Session; 12 scheduler regression tests plus one desktop-typed fake-store test authored. No local Rust toolchain, candidate CI pending; tests not claimed passed. No runtime activation, no dual writer, no schema/dependency/lockfile/version/workflow/engine changes. T007 must enforce history barrier, actual batch/catalog exclusivity, and pre-mutation gating in Game; T008 must wire worker ownership, shutdown and lock lifetime. Until these pass keep existing synchronous GUI behavior. Payload caps bound serialized representation, not total memory; snapshot capture/serialization remain CPU work. No UAT/performance/release acceptance.
