# Implementation plan

1. Bootstrap independent Lake library and pin toolchain; write rule and board contracts.
2. Add kernel-checked theorems and fixed regression guards.
3. Add Rust fixture generator and differential CI gate; run negative control.
4. Review CI logs and correct failures without weakening proof requirements.
5. Next: Renju forbidden-move and Swap2 state contracts, then randomized/mixed-board differential tests and replay invariants.
6. Next: minimax/alpha-beta correctness for fixed trees; evaluate pinned Aeneas extraction of small supported Rust modules; add AI proof assistance only after review and regression controls.

Non-goals: change engine/UI, prove every Rust execution correct, guarantee bot wins, or publish/merge without approval.

Phase 3: obtain exact-commit evidence for fuel stability, typed Swap2 opening and four seeded differential runs; separately review Rust workspace CI. Keep Aeneas and search proofs for the next phase.

## Phase 4 — finite-tree minimax
1. Confirm Phase 1–3 merged baseline and its 10700 differential guards and axiom audit.
2. Implement independent finite-tree strategy predicates and minimax evaluator in Lean; prove characterization, optimal choice, ties, leaf attainment and mirror value invariance.
3. Implement an independent Rust reference example with fixed extremes, ties, asymmetric trees and deterministic seeds. Add four unit tests, four guards per tree, and negative minimax control.
4. Import the model into CaroVerify, extend pinned CI and retain fixtures. Require exact candidate proof/differential and workspace evidence. Repair failures without weakening proof scope.
5. Proceed to alpha-beta full-window correctness and narrow-window bound semantics after Phase 4 acceptance; no production engine claim or master merge.
