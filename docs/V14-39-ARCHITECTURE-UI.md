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
