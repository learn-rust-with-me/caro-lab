# Plan

1. Confirm PR #26 exact-head Rust/Lean checks and merge result; inspect
   V14.39 failed format diagnostics and apply exact hunks separately.
2. Add bounded deferred bot slot and independent batch identity to
   TaskController; separate refresh request ID from catalog revision.
3. Route batch completion, history and coach before ordinary guards;
   retain a matching bot result across failed history retry and consume
   it before normal input after recovery. Permit StopSelf at the barrier.
4. Recheck pending write after tick; protect the existing pending record,
   freeze game clock across retry, keep shutdown's existing ticket drain.
5. Reuse Store injection for deterministic routing and retry tests.
   Verify exact-head CI; no manual desktop or live performance claim.
6. Next: specify serialized async persistence, acknowledgment and
   cancellation before introducing a worker. Reconcile tested master
   and V14.38 changes at a separate integration checkpoint.
