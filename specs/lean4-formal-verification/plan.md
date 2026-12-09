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

## Phase 5 — alpha-beta reference
1. Record exact-commit Phase 4 acceptance and artifact identity.
2. Prove clipping lemmas and max/min composition, then induct on SearchTree to prove alpha-beta refinement, endpoint bounds and actual leaf-count properties.
3. Generate deterministic Rust reference comparisons with a full-tree min/max oracle, ordered/equal windows and extreme integer fixtures. Add five tests and 8192 differential guards.
4. Extend kernel/axiom and Rust CI, retain fixtures and require the deliberate wrong guard to fail for the expected reason. Review the new exact commit before acceptance.
5. Next formalize VCF/VCT threat certificates and later TT/window policies, without conflating the binary reference with production search.

## Phase 6A — threat certificates
1. Require accepted Phase 5 exact source before branch advancement.
2. Define Game, Certificate, exact AND checker and independent bounded strategy predicate; prove certificate soundness and classification guarantees.
3. Replay archive and generate full Free-rule VCF certificate using existing Rust rule functions; independently check all defenses in Lean.
4. Retain original archive identity, negative variants, five Rust tests and twelve new generated guards. Require exact candidate kernel/axiom and workspace CI.
5. Phase 6B: full board VCT, verified reply compression and additional rules; later production proof mapping and TT contracts.

## Phase 6B.1 — shared-policy full-board Free VCT
1. Preserve Phase 6A repaired integration baseline; develop candidate separately until exact CI passes.
2. Add shared Policy checker and soundness theorem, independently deriving every defense from Game.
3. Replay cross double-three and defender counterwin controls through caro-core and Lean board model; compare 216 first replies and 46224 second-level defense edges in Rust.
4. Add 14 generated guards and five Rust tests; preserve existing gates and artifacts. Require both Phase 6A and Phase 6B exact CI before promotion.
5. Next extend replay/game contract to Blocked and Exact, then review Renju legality separately; TT remains Phase 7.

## Phase 6B.2 — multi-rule verification
1. Record exact Phase 6A and 6B.1 acceptance and fast-forward promotion.
2. Add rule-aware reference game, fail-closed replay entry point and kernel proofs; reuse the existing Renju model and shared policy checker.
3. Add sixteen replay cases, five invalid histories, five Rust tests and ninety generated guards. Cross-check full legal move lists, transitions and policy verdicts; include black forbidden actions and white VCT.
4. Preserve all prior gates; require exact candidate Lean/axiom and Rust CI before promotion. Then map certificates to actual production solver (6B.3).

## Phase 6B.3 — production engine mapping
1. Record Phase 6B.2 exact acceptance and fast-forward promotion.
2. Phase 6B.3.1: opt-in candidate-bound tactical witness builder using existing engine rank/score and caro-core rules. Generate compressed exact-length policies with no defender reduction; independent Lean root-binding theorem and fixtures using actual choose outputs.
3. Require exact kernel/axiom, 21073 total generated guards and workspace/security gates. Preserve default bot behavior.
4. Phase 6B.3.2: integrate on the actual V14.38 Expert solver branch after compatible branch alignment. Compare actual VCF/VCT solver outputs and provenance, including cancellation/timeout. Do not claim equivalence of either production search or expert proven_win flag from 6B.3.1 alone.

## Phase 7A — legacy transposition verification
1. Preserve accepted Phase 6B.3.1 source and exact Expert evidence separately; avoid merging unrelated Expert production changes.
2. Add bitvector hash/update algebra and independent key/board/side/depth and bound contracts, with cache-hit and reference-reuse proofs.
3. Exercise actual Rust private search using a one-node budget to isolate the probe and explicit injected collisions. Compare warm cache to independent full traversal of the same ranked tree; generate 2933 guards.
4. Require exact kernel/axiom and workspace/security gates, plus retained positive/negative control. Expected integration cumulative guards 24006.
5. Phase 7B: packed BoardKey injectivity/roundtrip and bounded open-addressing table refinement on the compatible Expert baseline; then Phase 8 Aeneas.

## Phase 7B promotion
Accepted Expert b10341d (28479 guards). Copy only the exact compatible mathematical model and acceptance evidence into a separate integration candidate; require all 24006 legacy generated guards and kernel/axiom/Rust gates on the exact candidate. Do not import Expert engine or its private test API into legacy source.
