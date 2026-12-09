# Caro Lab — Formal verification bootstrap (v0.1)

The Lean project is independent of the Cargo workspace. Its only dependency is the pinned Lean/Lake toolchain. It does not change the game engine.

## Contract
The baseline is master commit cf6b80969503a7549d32642b32ed496b258a8c7b, specifically caro-core/src/lib.rs. Board: 15×15, 0 empty, 1 X, 2 O. Free wins with at least five; Blocked requires exactly five and not two opposing ends; Exact requires exactly five; Renju X exactly five and O at least five for win detection. A board edge is not an opposing stone. Basic legality checks bounds, occupancy, and optional first-move center restriction. Renju forbidden moves (fake/real threes, fours and overlines), Swap2, search, replay, and persistence are outside this bootstrap.

## Local verification (Elan, Rust toolchain)
From repository root:
```sh
cd verification/lean
lake update
lake build
cd ../..
cargo run --locked --quiet -p caro-core --example lean_fixtures > /tmp/CaroRustFixtures.lean
cd verification/lean
lake env lean /tmp/CaroRustFixtures.lean
```

CI generates the dependency-free Lake manifest with the pinned toolchain before the action runs. It builds the imported library, audits axiom dependencies (only propext, Classical.choice, Quot.sound), generates deterministic executable checks from the actual Rust API, checks them against an independent bounded Lean board model and runs a false-check negative control. The action and audit tool are pinned. No generated fixtures are trusted as theorem axioms. The scalar and simple board safety theorems quantify over their stated inputs; the board geometry comparison is finite testing, not an equivalence proof. A clean CI run is required before acceptance. The workflow does not configure branch protection.

## Reuse and next phases
Use specs/lean4-formal-verification as a Spec Kit-style specification, plan and task baseline. Extend with formal Renju and Swap2 state contracts, mixed-direction and generated-board cases, replay/undo invariants, minimax and alpha-beta equivalence for a fixed search tree, and a separately pinned Aeneas extraction spike. Establish a reviewed mapping from implementation to the model before claiming verified Rust. AI-generated changes must pass the same proof and differential gates and remain human-reviewable.

## Phase 2
See [Renju and Swap2](PHASE-2.md) for the new model scope and Bootstrap evidence.

## Phase 3
See [Invariants and generated property tests](PHASE-3.md). Phase 2 Lean evidence: PR run 48224216615 passed 5068 guards at commit 1980386.

## Phase 4
See [Finite-tree minimax correctness](PHASE-4.md). The formal strategy model and reference differential fixtures are pending exact-commit verification. The production engine is unchanged.

## Phase 5
See [Fail-hard alpha-beta pruning](PHASE-5.md). Phase 4 passed on e61fab4. Phase 5 passed on aa0a72e; see PHASE-5.md for evidence.

## Phase 6A
See [Threat certificates](PHASE-6.md). Generic AND/OR certificate soundness and archived Free VCF comparison passed exact CI on 90b276a; not a production-engine proof.

Phase 6B.1 accepted and promoted to integration/lean4 at a0ee5d5: see [PHASE-6B.md](PHASE-6B.md) for shared-policy soundness, full-board Free VCT, coverage, limits and acceptance gates.

## Phase 6B.2
See [PHASE-6B2.md](PHASE-6B2.md). Rule-aware replay and VCT policy verification passed exact CI at ebda76c and was promoted to integration/lean4.

## Phase 6B.3
See [PHASE-6B3.md](PHASE-6B3.md). Phase 6B.3.1 passed exact CI at df67aa6 and was fast-forward promoted to integration/lean4 (21073 guards). [Phase 6B.3.2 Expert](PHASE-6B3-EXPERT.md) passed exact CI at df2b68c (21090 guards); adapter remains on the isolated Expert baseline.

## Phase 7A
See [PHASE-7.md](PHASE-7.md). Accepted a5d0333: 24006 guards, promoted to integration/lean4. Bitvector hash/update proofs, strict cache identity and fail-soft bound contracts, real private TT path and warm-cache differential tests. No production behavior change. 

## Phase 7B — accepted Expert, common model candidate
See [PHASE-7B.md](PHASE-7B.md). Expert b10341d passed all 28479 guards. This branch imports the exact accepted PackedTable.lean model and records acceptance. Expert-specific Rust fixtures and engine remain isolated; integration must pass its own exact CI (24006 generated guards plus fixed model guards). Checkpoint LEAN4_PHASE7B_COMMON_CI_PENDING.
