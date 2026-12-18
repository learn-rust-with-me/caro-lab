# V14.39 — Architecture audit and refactoring roadmap

Status: static audit of V14.38 development source
`6d5dfb6d8d684d67de6ac7fd8bd85ed549edbcb3`, 2026-12-09.
V14.38 hosted baseline 4dc7679 passed, but current pre-RC and matchup
workflows remain in progress. This isolated development branch is
provisional: do not merge it or treat it as a replacement release.
Reconcile V14.38 acceptance fixes before V14.39 acceptance.
Owner continuation authorizes preparatory development; no release approval.

## Current dependency map

- caro-core: rule contract, board primitives and experimental Renju/Swap2.
- caro-engine -> caro-core: legacy batch search, Expert II, proof and TT.
- caro-storage -> caro-core: JSONL authority, SQLite projection/index,
  transaction and backup/recovery, audit and export.
- caro-selfplay -> caro-engine + caro-storage: journal, ordered workers,
  checkpoint and resource pressure policy.
- caro-review -> caro-core + caro-engine: explicit deep analysis.
- iced-design-framework: widgets, icons, feedback, charts and theme.
- root CARO LAB application: Iced state, event routing, async lifecycle,
  presentation, preference/session adapters, optional cloud coach.

No new dependency cycles are proposed. The root contains 2,108 lines in
main.rs, including 717 lines of view/view_sized implementation (excluding
impl closing brace). Game owns gameplay, clocks, task tokens, history
pagination/cache, analysis, preferences and batch coordination.

## Prioritized findings (static review, not confirmed vulnerabilities)

| ID | Observation | Priority / action |
|---|---|---|
| A01 | main.rs mixes startup, state transitions, I/O and 717-line view | P1: extract presentation verbatim, then split controllers |
| A02 | update synchronously retries history commits, preference and session writes; change_history_page calls SQLite synchronously | P1: measure GUI latency, design serialized persistence/async paging preserving shutdown and lock semantics |
| A03 | Replay uses record index and moves; history refresh resets replay and invalidates stale results | P1: typed replay identity/validated cursor, preserve journal and explicit review |
| A04 | board_view relies on wildcard parent imports and reads Game directly | P2: explicit imports first, later read-only board presentation model |
| A05 | Cloud coach uses environment API key, explicit HTTPS URL and 30s timeout; response JSON is not explicitly size bounded | P1 security review: test bounded response reading, redaction and cancellation; don't call network from offline mode |
| A06 | Responsive view uses fixed navigation/side widths and clamps cells 12..55 | P2: test small windows, scaling, keyboard focus and contrast, retain accessible controls |
| A07 | History uses bounded 50-row pages and 64 chart samples; rating display is experimental | Preserve bounds, no automatic move rating restoration |
| A08 | Deep bot replay and adaptive learning branches exist separately | Review/reconcile feature intent before integration; don't merge automatically |

## Phase sequence

1. Architecture audit: dependency/ownership map, risks, invariants.
2. Modular architecture: extract view (first slice), history controller,
   persistence and task coordination incrementally; no behavior changes.
3. Security hardening: cloud boundary, path/storage validation, dependency
   and secret scan, failure injection; no silent data migration.
4. UI/UX design system: document design tokens, keyboard/focus, contrast,
   responsive layout; verify actual design resources before claiming use.
5. Board experience: input geometry, responsive layout, state feedback.
6. Match history and replay: board-first, previous/next/jump, stable
   selection, no automatic live or journal move ratings.
7. Performance: profile UI responsiveness, worker/search latency, memory.
8. Regression and release acceptance: exact-head CI, desktop UAT and
   versioned package approval.

Do not change engine strength, checkpoint or journal schemas, version,
CPU quota, existing feature branches or master in the initial slice.
The audit is static; priorities are proposals, not measured defects.

## Phase 2 — history controller slice

Presentation extraction baseline 687b578 passed exact-head CI 48246940793:
five applicable jobs successful; eleven conditional skips. Manual GUI
equivalence is not verified.

The separate V14.38 branch advanced to 36ec72d. Its hosted matchup
job 148112595902 passed on that exact source: Expert five wins, one
loss, no draw/unfinished in six fixed paired-color matches. The loss
was Free as O. It reached completed depth 13 on three of 75 Expert
turns; the analysis printed one no_one_ply_defense candidate. This
does not prove the earliest losing move or general playing strength.
See artifact 16257073651; only job logs reviewed, not archive bytes.
V14.38 pre-RC/whole-run acceptance and integration remain separate.

Move GUI catalog fields and record storage into HistoryController;
private cursors and revision/loading/dirty transitions, read-only
accessors for UI. Keep live history/replay/explicit analysis in Game.
Extract existing history coordination and pure page installation.
Retain exact row/summary chart index mapping, cancellation/refresh
ticket lifetime, guards, errors and selection reset. Synchronous SQLite
pagination and existing session/prefs writes remain unchanged. Move
three refresh tests and add four regression tests for page/chart order,
replay reset, blocked completion and dirty/loading guards. No engine,
data schema, dependency or version change. Phase 2 second slice
source-complete; strict CI and desktop verification still open.

## Phase 2.3 — Persistence Controller

History Controller baseline e27f69a failed run 48249439384 on five
Rustfmt differences; exact corrections are separate (f3542bb).
Resolve, Cargo Audit and Gitleaks passed; no build/test pass inferred.
V14.38 advanced independently to 672cbe1; reconciliation remains open.

Move five persistence fields and startup/record/retry/autosave/final
flush coordination to src/persistence_controller.rs. Keep existing
completed-match JSON construction, session and preferences two-slot
adapters, history transaction and root project lock. A private Store
delegates to the existing APIs; tests inject failures without project
data. Pending history blocks ordinary updates and autosave as before.
Normal writes remain settings then session; clock-only snapshots wait
five seconds, structural changes and tombstones are immediately eligible,
settings retry backs off five seconds. Final shutdown bypasses timers
and flushes history, session, settings after existing worker drain.
Successful snapshots advance individually; failure prevents close.
Seven mock-store tests cover retention, retry policy, structural/clock
behavior, tombstones and partial final-save recovery. No async writer
or queue introduced; actual GUI latency and failure UAT remain open.
No data, engine, dependency or version change, CPU quota, PR, merge
or release.

## Phase 2.4 — Task Controller

Persistence baseline 6158e8b failed run 48250546385 at three
Rustfmt differences before compile/test; exact formatting repair
50d7f53 is separate. Resolve, audit and Gitleaks passed. V14.38
advanced independently to f7523a6 (bounded VCF certificate audit).
No V14.38 acceptance/reconciliation claim.

TaskController now owns game epoch/bot activity, batch and review
activity and cooperative tokens, coach request identity, and
Shutdown. History catalog revision/loading remains in HistoryController.
Every existing async producer has a typed RAII ticket (Bot, Batch,
Review, History, Coach); a short mutex provides coherent counts,
including stale blocking work. Ticket ownership stays with actual
worker/future lifetime. Shutdown displays outstanding work by kind
and retains the existing drain/final-flush/retry gate.

Epoch advance cancels old bot work and clears logical busy state.
Matching bot/batch/review completions are consumed once; review
cancellation still permits its partial result. Coach uses a distinct
request sequence plus captured game epoch: duplicate/unrelated
completions cannot clear a newer request, while a matching stale
completion releases its request without applying advice.
Six new lifecycle/typed-count tests and adapted existing tests
require CI. Enable existing independent strict_source diagnostics
on V14.39 to expose issues after formatting failure, without enabling
V14.38's long acceptance matrix.

No changes to network protocol, persistence formats, engine limits,
dependencies, version, CPU quota, PR, merge or release. Existing
synchronous message guard/pending-history ordering is intentionally
retained; completion handling under persistent I/O failure and
serialized async I/O are follow-up design tasks. GUI/latency and
V14.38 reconciliation remain open.

## Phase 3.1 — Cloud Coach security boundary

Task Controller baseline c832858 failed exact run 48252628009 at
three Rustfmt differences. Resolve, Audit and Gitleaks passed;
independent strict_source original Clippy exited 0, but original
format exited 1. Exact correction 7e2a7e0 is separate. No previous
test pass inferred; combined strict acceptance remains pending.

Harden the optional explicit network coach: fixed HTTPS with normal
certificate verification and no redirects, sensitive environment-only
authorization, bounded credential/model validation, 10-second connect
and 30-second total timeout. Status-only errors, no error-body read or
automatic retry. Check Content-Length and stream into a 64 KiB bounded
accumulation, then validate nonempty advice <=12 KiB with LF/TAB as
allowed controls. The JSON body contains only model, fixed token cap,
instructions and current board/rule/turn. Eleven deterministic offline
tests; no real API calls. See [security boundary](V14-39-CLOUD-SECURITY.md)
for assumptions and limitations. Transport allocation and parser memory
are not hard-capped by this accumulator. Existing configured proxy,
TaskController stale IDs, ticket drain, offline hints and persistence
are unchanged. Path/storage and completion-on-write-failure review
remain the next security slices. No new dependency, lockfile, engine,
schema, version, CPU quota, PR, master merge or release.

## Owner decision — remove move evaluation (2026-12-09)

Remove both automatic and explicit desktop per-move rating and Deep Review, including history entry points, canvas badges/recommendation arrows, review worker/task state and its GUI cache implementation. Preserve match-result statistics/Elo, plain replay, Hint and current-position Coach. The engine evaluator and developer-only caro-review crate remain for search and regression evidence; no historical user data deletion or migration. Future V15–V19 plans must exclude player move-grading, MultiPV may remain an internal search diagnostic, rating refers to match-level performance only. Four task kinds remain; shutdown and history guards are adapted. Prior cloud fmt repaired separately; tests and exact-head CI remain required. Lean PR #8 merged into master at 62a48cb after Rust and formal verification checks; no new V14.39 merge implied.

## Phase 3.2 — Filesystem security (first slice)

Owner-requested removal of desktop move evaluation was implemented on V14.39 and separately in PR #26 against master; preserve engine and developer-only review tests. The previous removal CI identified a stale test-only module reference and Rustfmt; fix 5260996 keeps the review dependency in dev-dependencies, with pure replay coverage. New exact-head gates remain pending.

Add private storage path guards at project lock, fixed managed data paths, selected JSONL reads/appends and SQLite database/sidecar opens. Reject explicit root parent traversal; use direct root-relative catalog path. Reuse existing symlink/reparse/special-file validation. Eight tests (four cross-platform, four Unix link regressions) added. Trusted root/ancestors and cooperating writers remain assumptions; no atomic no-follow guarantee, no hard-link or hostile concurrent replacement defense, no full checkpoint traversal. No data deletion, schema, engine or dependency changes. Continue bounded input validation and fault injection after CI.

Run 48256747545 at 6b4cf4e: Resolve, Audit, Gitleaks and independent original Clippy passed; strict verify and strict_source failed on one trailing-comma Rustfmt difference in app_view.rs. Apply the exact hunk; no test execution inferred. T006 remains open until the new exact head passes.

## Phase 3.3 — Storage Input Validation (first slice)

Use a shared 1 MiB physical JSONL line cap for history visitor, incremental/full catalog and transaction scans; abort oversized lines without parsing or altering source. Reject oversized serialized append payloads before file creation/writes. Keep tail separator repair and existing sync. Catalog refresh marker v2 triggers one full revalidation; transaction rollback keeps the prior committed catalog on failure. Small-file reader validates ordinary paths, declared/actual bytes: pending/session 1 MiB, preferences 64 KiB. Oversized checkpoint slots use existing latest-valid fallback; reads preserve source; later regular saves may replace an invalid alternate slot as before. Nine regression tests authored, strict CI pending. No changes to engine, dependencies, lockfile or DB schema. Remaining bounds: SQLite payloads, cached summary, self-play checkpoint/dataset input, total allocation and whole-dataset budgets. The cap bounds raw persisted bytes, not all parser or serialization overhead; legacy load() can return a partial prefix on errors. Phase 3.2 path limitations remain.

## Phase 3.3 — SQLite and self-play input boundaries (second slice)

Combined baseline 26ef5c1 passed run 48259726002, six applicable jobs. Record this historical acceptance without transferring it to a new SHA. PR #26 head bb1a94b passed format/check/test and Lean but failed two inherited Clippy manual_is_multiple_of diagnostics; separate repair ea3050d retained the same fixture semantics. Merge remains conditional on all exact-head gates.

Bound Rust-owned SQLite TEXT copies before allocation using ValueRef and UTF-8 checks. Per-record canonical payload <= 1 MiB minus LF, summary <= 65 MiB (64 full-record samples plus metadata). Catalog v3 revalidates canonical payload lengths; readers reject invalid records using existing rules. Stage recovery and scratch reads reject oversized values without deleting them. Extend checked ordinary-file opens to journal/worker/audit/projection reads and repair source, check known workers ancestors, active journal and projection scratch. Reuse existing line/file size limits and preserve crash-tail backup behavior. 10 additional regression tests authored. SQLite internal allocations, serialization overhead, summary semantic shape, aggregate resource budgets, TOCTOU/hard links and real-device UAT remain outside the guarantee. No dependency, schema, engine, rating UI or version changes. Strict new-head CI pending. Next: Phase 3.4 completion safety.

## Phase 3.4 — Task Completion Safety

Owner-approved PR #26 merged at 3c868a0 after exact-head ea3050d Rust PR run 48261756887, Lean run 48261756922 and corresponding push runs passed. Master removes live/manual move grading; preserve the decision in all future integrations. No claim of new desktop UAT. V14.39 baseline 57fa195 failed nine Rustfmt hunks in five files on 48262243305; independent original Clippy, Resolve, Audit and Gitleaks passed. Exact formatting repair 35bd0d1 committed separately.

Keep one matching Bot completion in TaskController during a failed history retry, including a None result. Reject duplicate/stale results; epoch advance/stop/close invalidates slot. Resume it before ordinary input after successful retry, then run existing move legality and clock handling. Ordinary triggering UI input is not buffered. Freeze clock during persistence recovery and recheck the barrier after tick; refuse a second pending history record. Consume BatchDone and allow StopSelf despite pending writes; independent batch ID no longer depends on board epoch. History refresh uses distinct request sequence plus captured revision; only matching completion releases loading. Existing coach ID and RAII worker drain/final-flush remain. Seven offline regression cases authored using the existing fault-injecting Store and controller tests. Volatile deferred slot is not a durable journal; no async persistence or queue, no engine/schema/dependency/version change. Exact new-head CI, actual desktop fault recovery and integration remain open. Next: Phase 3.5 serialized async persistence with acknowledgment and shutdown drain.

## Verified handoff — 2026-12-09

Exact baseline 152281a9ac6529b7fa5a816c9ec5ed716a4ed790 passed run 48265857542: Resolve 148171127144, Audit 148171126227, Gitleaks 148171126765, strict_source 148171339339, Ubuntu Verify 148171339328, Windows Verify 148171339428; ten conditional skips. Phase 3.3b and 3.4 automated acceptance is recorded against this source. Desktop UAT and integration remain open. Master 3c868a0 passed Rust run 48265172662 and Lean run 48265172676; V14.38 48b9ff4 passed hosted run 48254293743, with target_device_acceptance not_evaluated and release_authorized false. Root README is now the canonical work handoff; update it as part of future scoped work. Next Phase 3.5 Async Persistence Worker; no code, dependency, version or release changes in this documentation update.

## Phase 3.5A — specification and ownership checkpoint

Baseline f220ff0 passed exact run 48267725947 (six applicable gates; ten conditional skips). Spec directory 018 was available. [Spec 018](../specs/018-v14-39-async-persistence-worker/) defines one-flight bounded command/ACK, single desktop writer, immutable history retry, actual batch/shared history exclusion, snapshot/tombstone order and asynchronous close/lock lifetime. T001 is complete; T002/T003 next after exact-head CI of this documentation slice. No Rust source or runtime behavior changed. Spec Kit-format authored directly; CLI not executed. Volatile pre-stage risk and remaining synchronous reads are explicit; no UAT, integration or release claim.

## Phase 3.5A — bounded transport and single writer candidate

Planning c213d46 passed exact run 48269151512 (six applicable, ten skips). Introduce caro-storage::serial_writer, a generic non-cloneable client, sync_channel(1) command and ACK, one outstanding request until matched completion, Arc retention, checked transport ID, persistent protocol/disconnect fault, explicit close admission and separate join owner. One dedicated thread invokes handler serially; no GUI blocking send or wait. Ten offline regression tests authored using fake channels and real worker barriers; candidate strict CI pending, local Rust unavailable. No runtime activation. Error ACK returns original command; missing ACK is unknown outcome and does not release pending. Caller must validate byte limits and immutable payload, retain retry state and join before lock release; dropping JoinHandle detaches. Batch coordinator uses shared history, recover_history and projection; catalog refresh and canonical lookup read shared history. Session/settings use independent directories but actual exclusion/lock and ordering integration remain T007/T008. T004–T006 cover kind/generation, retry and saved snapshots. No schema, dependency, lockfile, version, workflow, engine or move-evaluation changes. No desktop UAT or performance result.


Run 48271028985 at 699e296 failed strict_source and Ubuntu/Windows Verify due to one Rustfmt hunk (serial_writer.rs:184). Resolve, Audit, Gitleaks and independent original Clippy passed (original_clippy_exit=0). Verify stopped before tests. Apply exact formatting hunk only; new HEAD CI required, T002/T003 remain unverified. No logic or gate changes. Phase 3.5B remains blocked until acceptance.


## Phase 3.5B — snapshot scheduling candidate (T004–T006)

2026-12-18: The owner accepted the T004–T006 scheduler foundation at f61d75a and waived remaining CI requirements for this acceptance. Windows local workspace tests, formatting and strict Clippy passed. Run 50225066345 passed strict verify on Windows and Linux, resolve, dependency audit and Gitleaks. The separate strict_source job was skipped. GUI activation, history/batch exclusion, shutdown and final acceptance remain T007–T011.

Baseline 15f8b0c exact run 48271971910 completed success: resolve 148191853053; Gitleaks secret scan 148191853656; Rust dependency audit 148191853704; strict_source 148192110060; verify (windows-2022) 148192110174; verify (ubuntu-24.04) 148192110179; 10 conditional skips. T002/T003 foundation accepted, not runtime lock acceptance. Added caro-storage::snapshot_writer with typed session/preferences commands, transport ID plus kind/generation stamp and Arc identity validation, checked structural generation, distinct desired/in-flight/saved snapshots. Conservative serialized payload bounds reserve 128 bytes for the version/generation envelope (session 1 MiB, preferences 64 KiB). Structural transition gate rejects conflicting proposed changes before mutation; same-generation clock changes may coalesce; five-second clock policy from last ACK, tombstone must ACK before new live session. Retry slots are bounded per kind, same immutable command, five attempts including initial, 250/500/1000/2000 ms delays (5 s ceiling), only Interrupted/WouldBlock/TimedOut automatic, others blocked until explicit retry; unknown transport/protocol outcomes fail closed and never auto-restart. Normal eligible preferences first then session; blocked preferences need not starve session; final force session first and does not bypass retry. Diagnostics are error kind and bounded counters, not raw payload/errors. Worker adapter for existing desktop Store and structural comparison for actual Session; 12 scheduler regression tests plus one desktop-typed fake-store test authored. No local Rust toolchain, candidate CI pending; tests not claimed passed. No runtime activation, no dual writer, no schema/dependency/lockfile/version/workflow/engine changes. T007 must enforce history barrier, actual batch/catalog exclusivity, and pre-mutation gating in Game; T008 must wire worker ownership, shutdown and lock lifetime. Until these pass keep existing synchronous GUI behavior. Payload caps bound serialized representation, not total memory; snapshot capture/serialization remain CPU work. No UAT/performance/release acceptance.

Phase 3.5B repair: run 48343722112 on 2c9544f had failed Windows job 148445155821 and Ubuntu job 148445155851 at required rustfmt (three hunks in snapshot_writer.rs, one extra blank line in persistence_controller.rs); neither verify reached tests. Exact format-only commit 4812946, then a separate source review repair: compute retry-slot kind before moving the Operation into that slot, avoiding a move-before-borrow in assignment evaluation. No change to retry policy, tests or quality gates. Strict-source/audit were still running at the observation; new exact-head CI is required. All T004–T006 remain pending.
