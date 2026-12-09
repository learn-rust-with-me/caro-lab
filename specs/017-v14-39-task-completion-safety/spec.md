# Feature Specification: V14.39 Phase 3.4 — Task Completion Safety

Baseline 35bd0d14643888d218db0b268c1322ef547f3bb1 (format-only repair of 57fa195). Owner instruction:
remove desktop move evaluation and merge only eligible tested PRs.
PR #26 was merged into master at 3c868a0 after exact-head Rust and Lean
CI passed. This development branch remains independent pending integration.

## Requirements

- FR-001: The pending-history write barrier blocks ordinary mutations,
  new searches and autosave until retry succeeds. Recheck the barrier
  after tick, because a timeout can create a new failed write during
  that tick. Do not charge game clock time spent waiting at the barrier.
  Defensively refuse a second history record while one is pending.
- FR-002: Keep at most one matching bot completion (including None)
  while the persistence barrier is active. First matching result wins;
  unrelated/duplicate results cannot overwrite it. After successful
  retry, process the deferred result before ordinary UI input, exactly
  once, using the existing tick, legal move and state checks. Ordinary
  triggering input is not queued and may need to be sent again.
  Epoch advance/reset/stop/timeout/close invalidates deferred bot work.
- FR-003: Consume matching BatchDone ahead of confirmation/persistence
  gates; use a separate batch sequence, not game epoch. Clear logical
  batch state, invalidate history, retain completion notice and pending
  record. Do not run autosave while a pending history write exists.
  StopSelf can cancel batch or watch during the write barrier without
  applying bot moves or overwriting the pending record.
- FR-004: Use a distinct history refresh request sequence paired with
  captured catalog revision. Unknown/duplicate result cannot release
  a newer refresh. Matching outdated/blocked result releases only its
  request and leaves existing catalog dirty; valid matching snapshot
  installs atomically in UI state.
- FR-005: Preserve coach identity, actual RAII worker tickets, closing
  freeze, drain and final save/retry contract. Closing invalidates the
  deferred bot slot; late messages do not mutate game state. No
  unbounded queue, worker restart, new persistence format or async
  writer. Deferred results are volatile, not a new durable journal.
- FR-006: Exercise actual pending-history retry logic with the existing
  fault-injecting Store in offline update tests. Preserve existing
  regression cases; add deterministic duplicate, stale, stop,
  retry/consume and shutdown cases. Keep engine, dependencies,
  Cargo.lock, storage schemas, version and no move-evaluation decision.

Acceptance: source exact-head locked Windows/Linux Rustfmt/check/test/
Clippy, independent source verification, audit and Gitleaks. Real GUI
failure recovery and asynchronous persistence remain subsequent slices.
