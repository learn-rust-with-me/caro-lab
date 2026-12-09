# Phase 6B.2 — Multi-rule VCT and fail-closed replay

Status: accepted and fast-forward promoted to integration/lean4 at ebda76c. Baseline a0ee5d5, accepted
Phase 6A and 6B.1 (see PHASE-6.md and PHASE-6B.md).

MultiRule fixes the selected Rule, attacker color, and no-center option
for replay and all certificate transitions. Free, Blocked and Exact use
basic legality; Renju uses renjuLegal, including black forbidden moves
and white basic legality. Rust fixtures call actual caro-core legal_for
and win. Terminal attacker wins, defender wins and full board draws are
distinguished; an ongoing position with no legal actions cannot provide
a vacuous AND win. Invalid or post-terminal histories reject rather than
fall back to an initial state. The proof is relative to this rule model
and does not assert Rust refinement or tournament-standard Renju.

Sixteen constructed legal-prefix cases: eight five-ply policies (Free,
Blocked, Exact and Renju white positive; black double-three and three
counterwin controls negative), eight one-ply rule-disagreement policies
(closed five, six-stone run, Renju exact-five/forbidden moves). The
full-board policy still enumerates all legal defense moves per successor
state; no heuristic defender pruning. Five additional invalid histories
check occupancy, bounds, first-move center, post-terminal and forbidden
black moves. Each valid case compares exact legal list, replay existence,
root outcome, first-move outcome and policy result; each invalid history
compares replay rejection and policy rejection. Expected 90 new guards,
21056 cumulative, five new Rust tests, four fixed Lean guards.

Require exact kernel/axiom, all fixture comparisons and Rust workspace
security evidence before promotion. The Renju white fixture is a
constructed tactical strategy, not a complete VCT solver. Renju black
double-three is illegal; a Free positive is not reusable unchanged.
No Swap2 state/actor integration, no production search proof, no default
bot, dependency, persistent data or master change. Phase 6B.3 will map
actual engine output to checked witnesses.

## Acceptance record
Exact source ebda76c1908ffd1f2d46570c0f148a4c1b1a697b:
Lean 48268828972 and Rust workspace 48268829022 succeeded. Kernel build,
911 audited declarations, 21056 generated guards, five multi-rule Rust
unit tests, Linux/Windows checks, dependency audit and Gitleaks passed.
Artifact 16267840253, 163868 bytes, reported digest
sha256:6bbd64f7ba2e9ad9ca9bf5a842b192ba30a42cf47f24108ebe5b208582fb8b6d.
Artifact metadata verified, not independently downloaded/hashed. UAT and
release packaging conditional jobs are not counted as passes. Fast-forward
promotion of exact source confirmed, no master merge.
