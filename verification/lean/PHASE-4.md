# Phase 4 — Minimax correctness for finite trees

## Verified starting point

PR #8 merged the Phase 1–3 Lean foundation into master
`62a48cb53e5d3eff2f1acce2f132e5fe59049c6f`. The dedicated
`integration/lean4` branch starts from that exact accepted commit.
[Lean run 48255398511](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48255398511)
passed 1100 bootstrap, 3968 Phase 2 and 5632 Phase 3 generated guards
(10700 total), axiom audit of 325 declarations, and false-guard rejection.
[Workspace run 48255398651](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48255398651)
passed Windows/Linux, resolution, Cargo Audit and Gitleaks. Branch-only
extended gates were intentionally skipped; not a desktop UAT result.

## Model and proof scope

`CaroVerify/Minimax.lean` defines finite binary trees with exact Int leaf
utilities and explicit maximizing/minimizing nodes. No assumption of
balanced depth or alternating node types is necessary. The independent
logical lower-bound and upper-bound strategy predicates are proved
equivalent to the computed minimax value. Together they characterize a
unique value achievable by optimal play in this model. Further theorems
cover legal optimal child selection, leaf/no-action behavior, deterministic
left tie handling, existence of an attained leaf utility, and invariance
of value under reversal of every node's child order. Theorems cover all
finite trees of the declared type; ties need not preserve action identity
under mirroring.

This is not a proof of Caro's production engine: arbitrary branching,
move generation, heuristic evaluation, Renju legality in search,
truncation, transposition tables, deadlines, cancellation, memory use and
machine-integer search windows require separate specifications. The
Rust example is an independent reference evaluator, not an extracted
implementation. Do not claim production Rust equivalence from finite
differential checks.

## Executable comparison

`crates/caro-engine/examples/lean_minimax_fixtures.rs` uses Rust i64 min/max,
four fixed seeds, 128 trees per seed (512 trees), generated depth at most
6, and fixed leaf/extreme-integer, tie and mixed-depth cases. Four guards
per tree check value, root action, selected value, and mirror invariance:
2048 new generated guards, 12748 expected cumulative generated guards.
Four Rust unit tests cover fixed cases and seeded metamorphic properties.
No new Cargo dependency or production engine code.

Local commands (Rust and pinned Lean required):
```sh
cargo test --locked -p caro-engine --example lean_minimax_fixtures
cargo run --locked --quiet -p caro-engine --example lean_minimax_fixtures -- 17 > /tmp/CaroMinimax-17.lean
cd verification/lean
lake update
lake build
lake env lean /tmp/CaroMinimax-17.lean
```

CI checks all project imports, the existing axiom allowlist, 512 generated
guards per seed, negative controls (including an intentionally false
minimax result), and stores generated fixtures. New source is authored,
not accepted until exact-commit CI passes. Do not merge master or promote
an engine based on this reference model. Phase 5 will formalize alpha-beta
on the same tree model, proving exactness for a sufficiently wide window
and valid bound behavior for narrower windows.

## Exact-commit acceptance

`e61fab44d0bc4300bf8c18371806ca963e8dfc2d` passed Lean CI 48257645696 and Rust workspace CI
48257645586. Axiom audit covered 487 declarations, 12748 generated guards,
four minimax example tests and both negative controls. Five baseline
workspace/security jobs passed; extended gates skipped. Artifact
16262330133. Phase 4 reference model accepted, not production engine proof.
