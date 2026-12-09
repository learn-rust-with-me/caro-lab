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

Phase 6B.3.2 candidate uses the exact Expert source 48b9ff4 and copies the formal-only source snapshot from df67aa6 (unaccepted until exact CI). Keep separate history and baseline; both candidates must pass before planning compatible integration. Expert search and legacy chooser unchanged.

## Phase 7B — Expert packed table
1. Record accepted Phase 7A a5d0333 (24006 guards) and verified fast-forward into integration/lean4; preserve Expert df2b68c baseline.
2. Copy accepted Transposition.lean unchanged; adapt Phase 7A Rust fixtures to actual packed storage, keep prior Expert gates.
3. Add PackedTable.lean digit and chunk proofs, probe soundness/reachability, payload identity, saturation and memory contracts.
4. Add test-only physical traces with independent reference map, actual pack and allocation tests, 4456 new guards and negative control; expected 28479 cumulative. Require exact candidate CI; fix failures without weakening gates.
5. Full invariant preservation/refinement of production Rust and allocator behavior remain Aeneas/next steps. Keep Expert branch isolated; no unrelated master or engine merge.

## Phase 8A
1. Accept Phase 7B exact CI and carry compatible model through separate common candidate bb7661b; do not merge Expert engine into legacy.
2. Pin Aeneas 0a8562f, Charon 3f69bd9, Rust nightly-2026-11-25 and Lean 4.36.0 in separate verification package. Check release SHA256 and upstream dependency lock.
3. Extract a byte-identical production scalar module, check generated Lean without opaque stubs or sorry, and typecheck eleven direct proof candidates. Store LLBC, generated definitions, source hash, lock and axiom output as CI evidence.
4. Retain Expert 28479 baseline guards and workspace/security checks; require all three workflows on exact candidate. Next prove actual array access/placement and packed word updates and full BoardKey refinement. Renju recursion remains separate.
