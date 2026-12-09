# Phase 3 — Invariants and generated property testing

Status: candidate pending exact-commit CI, not a release.

## Accepted Phase 2 baseline

The PR Lean workflow 48224216615 at commit 198038610070355c61098dd84430708db1180104 passed all steps: build, 22 theorem declarations, axiom audit, 1100 Bootstrap and 3968 Phase 2 guards, negative control and evidence upload (artifact 16247605690). The preceding failed run 48223658469 was repaired by normalizing Array.setIfInBounds and closing the Swap2 actor case without suppressing warnings or weakening theorem statements. This acceptance is the Lean gate, not all Rust workspace jobs.

## New proof obligations

Invariants.lean establishes basic legality and side constraints, empty-cell measure decrease for valid black placements, an upper bound of 225 for a valid-size board, stability of blackLegalFuel once fuel covers empty cells, sufficiency of 225 relative to additional fuel, and rejection when at least two distinct recursively real threes are known. The stability theorem compares the Lean model at different fuel amounts, not Rust termination or international Renju conformance.

Opening.lean represents all eleven opening/choice/terminal states and nine event types. It defines valid transitions and proves phase validity, actor, move-count, placement-helper and color-choice agreement, and no transitions after the opening machine reaches play. Board coordinates, placement legality, application event integration, checkpoint encoding and full post-opening gameplay are outside this abstract machine.

## Seeded properties

The new lean_property_fixtures Rust example uses a fixed integer PRNG and four seeds (17, 101, 991, 65537), 64 boards per seed. A generated board is a mixed sparse board, not necessarily a reachable game position. Cases deliberately include corners, exact five, overline, both sides, four rule variants, endpoint blockers and both first-center options. It compares the public Rust API with independent executable Lean functions (22 guards/board, 1408/seed, 5632 in total) and also checks Rust metamorphic invariants: square symmetries, non-Renju color reversal, legal-for implies basic legality, white basic legality and returned winning-line cell/length conditions. These are deterministic generated property tests, not exhaustive model checking and not the proptest library. No shrinking is implemented. Seed and case comments preserve reproducibility. No new dependency or engine changes.

Local reproduction:
```sh
cargo run --locked --quiet -p caro-core --example lean_property_fixtures -- 17 > /tmp/CaroProperty-17.lean
cd verification/lean
lake update
lake build
lake env lean /tmp/CaroProperty-17.lean
```

Acceptance: all previous 5068 guards plus exactly 5632 generated guards, successful Rust assertions, all new theorems compiled, axiom allowlist, negative control, fixture artifact, and independent workspace CI review. Required-status configuration and merge remain unapproved.

Next: complete acceptance and evaluate minimax/alpha-beta on a fixed finite search tree. Do not claim a proof of the production bot or the entire Rust codebase.
