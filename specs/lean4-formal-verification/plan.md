# Implementation plan

1. Bootstrap independent Lake library and pin toolchain; write rule and board contracts.
2. Add kernel-checked theorems and fixed regression guards.
3. Add Rust fixture generator and differential CI gate; run negative control.
4. Review CI logs and correct failures without weakening proof requirements.
5. Next: Renju forbidden-move and Swap2 state contracts, then randomized/mixed-board differential tests and replay invariants.
6. Next: minimax/alpha-beta correctness for fixed trees; evaluate pinned Aeneas extraction of small supported Rust modules; add AI proof assistance only after review and regression controls.

Non-goals: change engine/UI, prove every Rust execution correct, guarantee bot wins, or publish/merge without approval.

Phase 3: obtain exact-commit evidence for fuel stability, typed Swap2 opening and four seeded differential runs; separately review Rust workspace CI. Keep Aeneas and search proofs for the next phase.
