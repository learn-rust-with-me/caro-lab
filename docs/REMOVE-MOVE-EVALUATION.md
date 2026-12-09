# Owner decision: remove move evaluation from CARO LAB desktop

2026-12-09. Base: 62a48cb53e5d3eff2f1acce2f132e5fe59049c6f (Lean 4 PR #8 merged).
Use the already tested V14.38 live-rating removal for the exact matching
main.rs/board_view.rs/live_review.rs blobs, then remove the remaining
manual per-move tactical ratings and Deep Review GUI. Retain pure replay,
match-level statistics, Hint and current-position Coach. Do not modify
the engine evaluator, legal moves, storage schema, existing data, or
developer-only review tests. Remove the three obsolete GUI modules;
session restore calls the core rule parser directly. Add a replay-step
regression and enable strict Windows/Linux CI for this repair branch
and PR. Existing formal verification workflow remains intact.
No merge before exact-head checks and review of combined master tree.
Later development branches must preserve this owner decision.

Follow-up: preserve the storage/review integration test via caro_review::run as a dev-dependency, not a desktop runtime module. Recheck strict CI and Lean on the new exact head.

Exact-head PR CI 48256422754 and push 48256414697: formal verification, Resolve, Cargo Audit and Gitleaks succeeded; strict Rust verify stopped at five formatting hunks (four inherited Lean fixture hunks and one replay button). Apply exactly those hunks; no proof, fixture, or gameplay semantics change. Re-run applicable gates on new head; not yet accepted.
