# Specification: Lean 4 formal verification framework

Status: bootstrap candidate, not release evidence.

## User stories
- As a maintainer, I want kernel-checked rules properties so an invalid proof cannot be accepted as a valid theorem.
- As a Rust developer, I want deterministic comparisons between public Rust functions and an independently written Lean model so behavioral divergence is detected in CI.
- As a reviewer, I want a clear evidence boundary between theorems, finite tests, and unverified runtime behavior.

## Requirements
FR-001: Use pinned Lean/Lake and SHA-pinned CI actions. Do not introduce runtime or Cargo dependencies.
FR-002: Formalize the four win classifiers and board basic legality against the exact baseline contract, including Blocked exact-five and edge semantics.
FR-003: Prove classifier characterizations, double-blocked rejection, Free monotonicity, out-of-bounds rejection, and occupied-cell illegality.
FR-004: Differential checks must call existing caro-core win and legal and cover both sides, four directions, all four rules, representative run lengths, endpoint states, edge positions, invalid position and no-center legality.
FR-005: Build must fail on rejected proofs, non-allowlisted proof axioms, fixture mismatch or inadequate case count. Negative control must demonstrate a false executable check fails.
FR-006: Document unproved scope and do not change production rules or merge automatically.

## Acceptance
A clean exact-commit GitHub Actions formal-verification job, retained fixture artifact, at least 1000 generated checks, and reviewed specification. Existing Rust/security CI remains independent. Branch protection must be reviewed separately.

## Phase 2 extension
FR-007: Model black Renju exact-five precedence, overline, distinct fours and recursively legal three extensions, and white/basic legality. Compare against public legal_for on fixed and symmetric cases.
FR-008: Model all four Swap2 helper functions, verify transition/actor/color invariants and compare boundary cases with Rust. Distinguish helper conformance from a complete game protocol proof.

## Phase 3 extension
FR-009: Verify the empty-cell measure and 225-fuel stability in the Lean Renju model, plus basic legality and side constraints.
FR-010: Model the typed Swap2 opening event protocol and verify actor/ply/phase/color properties against helper semantics.
FR-011: Run four reproducible generated seeds (64 boards each) with 5632 new Rust-Lean comparisons and Rust metamorphic checks. Retain seed/case identifiers and fixtures; no dependency or production changes.

## Phase 4 extension
FR-012: Define finite nonempty binary game trees with explicit max/min nodes and integer leaves. Prove lower/upper optimal-play strategy characterization and uniqueness, legal and optimal root choice, deterministic ties, attained leaf value, and recursive child-order invariance. No proof of the production Caro engine is implied.
FR-013: Compare independent Rust reference minimax value, selected action/value and mirrored value against Lean for 128 trees on each of four fixed seeds. Retain 2048 new generated guards and require exact case counts, Rust example tests, kernel/axiom gates and a separate false minimax check.
FR-014: Develop only on integration/lean4 from verified Phase 1–3 master baseline. No dependency, engine, UI, persistent-data or master change. No automatic merge. Document finite binary-tree scope and defer alpha-beta and Rust extraction.

## Phase 5 extension
FR-015: Define fail-hard alpha-beta for the same finite binary SearchTree, with actual visited-leaf count. Prove clipped-value refinement for every ordered window, exactness in the closed window, strict-window fail-low/high implications and converses, interior exactness, mirror value invariance, leaf visit bound, cutoff soundness and skipped right subtree. Equal windows do not classify exactness, reversed windows are outside the value contract.
FR-016: Add independent Rust full-tree oracle and fail-hard reference, four seeds with 128 trees and eight ordered windows per tree. Verify 8192 new guards, five Rust tests, and a positive/negative control pair. Include i64 extrema without arithmetic overflow. Preserve all prior checks and axioms. No production, dependency or master change.

## Phase 6A extension
FR-017: Define finite-horizon AND/OR certificates against a separate game contract. Require terminal attacker win, legal attacker choice, exact ordered complete defender coverage, nonempty AND, bounded fuel and soundness with respect to independent bounded winning strategy semantics. Reject malformed evidence; distinguish rejection from unknown and do not infer loss from either.
FR-018: Replay the verified archived Free loss from empty. Generate a five-ply positive certificate from actual caro-core API and enumerate every legal defense; verify with independent Lean board geometry. Check horizon, missing/duplicate defenses, occupied attack, false terminal and absent evidence. Keep fixture provenance, five Rust tests and twelve new guards. Generic three-reply example only for VCT shape; full board VCT remains Phase 6B.

## Phase 6B extension (candidate)
FR-019: Verify compressed shared continuation policies against the independent bounded strategy predicate. Attacker menus are existential; defender coverage comes exclusively from the game legal moves, not the witness. No state-equivalence or pruning assumption. Reject empty universal moves, false terminals, exhausted fuel and counterwins; unknown is not loss.
FR-020: Replay an alternating legal 15x15 Free-rule double-three fixture; verify that the first move creates no immediate winning move, but the five-ply policy covers every legal defender action. Include reduced-menu and counterwin controls, five Rust example tests and fourteen generated Lean guards. Retain evidence; require exact-commit kernel and Rust CI. Other rules and production integration remain separate.

## Phase 6B.2 — rule-aware VCT (candidate)
FR-021: Bind rule, attacker color and no-center restriction to replay and policy verification. Enumerate legal defenses under the selected rule, including Renju black forbidden moves; reject invalid/post-terminal histories rather than substituting a default state. Prove replay-level soundness, exact legal move enumeration and terminal/illegal step rejection relative to the modeled game.
FR-022: Compare sixteen replay-derived positive/negative policies and five invalid histories against existing caro-core legal_for/win, including full-board five-ply VCT for Free, Blocked, Exact and Renju white, black forbidden double-three/double-four/overline, counterwins, exact-five and blocked ends. Require five Rust tests, ninety generated guards and all previous gates. No production or Swap2 integration.

## Phase 6B.3.1 — engine-selected candidate witness mapping
FR-023: Add opt-in bounded witness construction for a specific engine-selected move with validated alternating replay, exact root binding, complete legal defense coverage, cancellation and node/depth limits. Distinguish a Rust witness from a Lean-accepted proof; invalid histories/candidates and unknown must never be proven wins. No default chooser or expert changes.
FR-024: Independently verify actual baseline choose outputs for immediate, VCF and VCT cases using Lean, with candidate, horizon, replay, Renju and counterwin controls; four Rust example tests and seventeen generated guards. The separate V14.38 Expert solver remains a follow-up integration; do not merge unrelated engine work.

## Phase 6B.3.2 — Expert branch candidate
FR-025: On the actual V14.38 Expert baseline, preserve production search unchanged; call search_expert on replay-derived positions, bind its returned candidate to an independently reconstructed witness, and retain diagnostic proof_nodes/proven_win without trusting them. Test positive tactical outputs, zero witness budget despite a positive solver result, cancellation and invalid replay. Retain all copied formal gates and require seventeen additional guards and four Rust tests. No automatic cross-branch promotion.

## Phase 7B — Expert packed table candidate
FR-026–028: port accepted Phase 7A reference contracts and 2933 actual search guards to the packed-table Expert baseline, adapting test-only storage access. Keep all 21090 Expert baseline guards.
FR-029: Model the 225 two-bit digits as eight little-endian base-four words, validate length and colors, prove digit roundtrip/word bounds, chunk roundtrip and board encoding injectivity. Model bounded cyclic probing and prove returned slot identity and completeness conditional on a reachable occupied prefix. Prove payload identity, saturation freeze, invalid insertion no-op, count and admitted memory bounds. No global Rust refinement or allocator proof.
FR-030: Exercise actual BoardKey::pack, Table::locate/get/insert/try_new and the actual Search::visit path without production changes. Compare full packed words, physical slot traces, lookup payloads, independent bounded reference map, same-key and slot collisions, wrong board/turn, wrap-around, oversized requests, no reallocation and saturation. Require 4456 new guards, four test-only Rust tests, negative slot-collision control and all earlier gates (28479 cumulative).

## Phase 8A — Aeneas direct Rust primitive verification (candidate)
FR-031: Pin Aeneas release, Charon commit/nightly, matching separate Lean toolchain, Mathlib lock and artifact SHA-256. Verify release bytes and dependency revisions; extract exact production scalar source into LLBC and genuine generated Lean, never maintain a handwritten substitute or silently stub external calls.
FR-032: Refactor only equivalent scalar kernels into a shared caro-core module actually called by at, placement_legality, classify_move, Rule::wins_with_run and BoardKey::pack. Preserve public semantics, short-circuiting, search limits, and all 28479 baseline Expert guards; no runtime dependency.
FR-033: Author eleven direct theorem candidates referring to generated Rust functions: coordinates/index, side/cell/opening legality, three rule predicates, packed digit validity, word index and shift bounds. Require extraction, build, axiom allowlist and all baseline Rust/Lean checks. Full board access, recursive Renju and whole pack refinement are subsequent proof work.
