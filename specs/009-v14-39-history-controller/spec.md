# Feature Specification: V14.39 Phase 2 — History Controller

Branch: dev/v14.39-architecture-ui
Baseline: 687b578806e38060ecc88a79dbf445057330c380
Status: second modular-architecture slice; CI pending.

## Requirements
- FR-001: Move the eight GUI history catalog fields and records vector
  from Game to a dedicated HistoryController. Keep live game moves and
  replay/explicit analysis selection in Game for now.
- FR-002: Expose read-only catalog accessors to presentation and routing.
  Cursors, revision, dirty/loading transitions and record installation
  remain private to the controller module.
- FR-003: Preserve exact row order, page cursor semantics, 50-row page
  and 64-sample chart bounds, appended chart record indices, refresh
  invalidation, error messages and selection clearing behavior.
- FR-004: Move history refresh, completion, invalidation and pagination
  coordination into the same module. Preserve the existing tracked
  spawn_blocking refresh ticket and pending-history/review/batch guards.
  Keep synchronous SQLite pagination until a separately specified async
  I/O change can maintain lifecycle/lock ordering.
- FR-005: Retain and relocate the three existing refresh regression tests.
  Add tests for page/chart index mapping, selection clearing, blocked
  completion, and dirty/loading page-request guards without disk I/O.
- FR-006: No change to storage code, dataset schemas, engines, rules,
  automatic move ratings, dependencies, Cargo.lock, version or CPU quota.
  Exact-head Windows/Linux strict CI and security checks required.
  Keep V14.38 and master unchanged; later reconcile accepted V14.38 fixes.

## Acceptance
SC-001: HistoryController owns all catalog data and transitions;
outside modules use read-only accessors.
SC-002: Existing and additional deterministic tests pass, including stale
refresh result rejection and chart/page index mapping.
SC-003: Exact-head strict CI passes; manual desktop/history replay
equivalence remains pending. Do not conflate the hosted diagnostic with
real GUI responsiveness or a final release.
