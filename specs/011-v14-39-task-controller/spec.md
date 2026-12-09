# Feature Specification: V14.39 Phase 2.4 — Task Controller

Branch: dev/v14.39-architecture-ui
Baseline: 6158e8bc277e15f248728a309396ac8d791411ee
Status: source implementation pending strict CI.

## Requirements

- FR-001: Move bot busy/game epoch and cancellation token, batch running
  and token, deep review pending/generation/token, coach request identity
  and shutdown tracker into a dedicated TaskController. Provide read-only
  activity accessors to the UI. History catalog revision/loading stays
  with HistoryController; history workers use the shared task tracker.
- FR-002: All five existing asynchronous producers (bot including watch
  delay, headless batch, deep review, history snapshot, cloud coach)
  acquire a typed RAII work ticket. Track per-kind and total actual work
  through the blocking closure or async future, including stale work.
  Shutdown drains the total before the existing persistence flush.
- FR-003: Encapsulate start/finish/cancel/epoch transitions. Reset/undo/
  stop/timeout and shutdown continue to signal cooperative cancellation
  of the same engines. Reject duplicate/stale bot, batch and review
  completions; no cancelled bot move is applied. Review cancellation
  keeps existing partial-review completion behavior.
- FR-004: Give each coach request a separate request ID and captured
  game epoch. A stale matching completion releases that request but
  cannot change advice; an unrelated/duplicate completion cannot clear
  a newer pending request even at the same game epoch. Do not change
  network behavior or HTTP timeout in this refactor.
- FR-005: Keep existing message guard ordering, board rules, search
  budgets, batch persistence and history paging. Do not introduce an
  async write queue, new dependency, schema, version, CPU quota, PR,
  master merge or publication. Retain current shutdown retry gate.
- FR-006: Retain existing lifecycle/integration tests; add isolated
  task tests for stale/duplicate completion, cancellation token
  replacement, review cancellation and typed tickets. Display counts
  per task kind during shutdown. Exact-head strict Windows/Linux
  CI/security required. Enable existing independent source diagnostics
  on this branch to expose build/lint issues even after Rustfmt failure.

## Acceptance
SC-001: All five producers use correctly classified tracked tickets.
SC-002: Typed lifecycle tests and existing GUI shutdown/coach/history
regression tests pass. Stale or unrelated completions do not advance
the live board or release a newer task.
SC-003: Strict gates pass on exact head. Actual GUI behavior and
performance, async persistence design and V14.38 reconciliation remain
separate; no physical latency or release claim.
