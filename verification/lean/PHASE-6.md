# Phase 6A — Threat certificate soundness and archived Free VCF

## Scope and sequencing

Phase 5 repair aa0a72e passed both exact-commit Lean and Rust workflows
48261800977 and 48261801219. See PHASE-5.md for the independently verified
artifact and guard counts. Phase 6A was accepted after the unused simp argument repair at 90b276a.

The new generic finite-horizon Game contract separates trusted state
transitions and legal moves from untrusted certificates. A terminal
witness requires an attacker win; OR chooses one legal attacker move;
AND supplies the complete canonical list of legal defender moves,
including counterattacks. Empty AND is rejected. Fuel counts both
players' plies. The soundness theorem derives a mathematical bounded
winning strategy for any accepted witness. Certificate rejection does
not prove game loss; absent evidence is unknown. No completeness claim
for an external search solver. A synthetic three-reply example
exercises the AND shape also needed by VCT.

## Concrete Free-rule regression

Copy the exact historical fixture (Git blob
88652c5bccbdeaab10ac0c152cd36d007bea2b51) from the V14.38 branch,
source 36ec72d, run 48246875457, artifact 16257073651. Replay from empty,
reject illegal and post-terminal moves, check the final X win. Use
the prefix through ply 48 as attacker-X root. Rust constructs a
complete strategy from the historical 66/52 plan, preferring actual
immediate wins as checked by caro-core. Enumerate every legal defense,
including losing off-threat moves. Lean independently replays and
checks geometry using the existing board model.

An independently executed JavaScript directional check on this exact
fixture produced 351 OR nodes, two AND nodes with 176 and 174 replies,
349 winning leaves and 350 defense edges. The maximum horizon is
five plies. All reply coverage and four mutations (short fuel, missing
reply, duplicate reply, occupied attack) checked as expected. This
is executable evidence, not a kernel proof of the new module.

The Rust example targets five tests and twelve new generated guards,
retaining the full certificate and negative variants in CI. Expected
cumulative generated guards: 20952. The generic module has eight
additional executable guards. No new dependencies, production search,
game-data writes or default bot changes.

## Limits and follow-up

Soundness is relative to the supplied Game contract. The Free model
is used on replay-derived positions, not arbitrary manufactured
terminal fields. The finite Rust/Lean replay comparison is not a
global proof of Rust equivalence. Renju/Blocked/Exact, proof-number
search, compressed VCF threat reductions, general board VCT with
multiple quiet attacks, independently proven non-win certificates,
and production solver integration remain later work. Full board VCT
certificates may be large; introduce verified compression rather than
omitting defenses. Preserve the axiom allowlist and prior checks.

## Acceptance record
Exact source 90b276a90dce44f02a140e46704943999cdf30f0:
Lean run 48265600455 and Rust run 48265600383 succeeded. Kernel build,
797 audited declarations, 20952 generated guards, five archived-witness
Rust tests, Linux/Windows workspace checks, dependency audit and Gitleaks
passed. Retained artifact 16265162048, 161012 bytes, reported digest
sha256:125095c6345f0d2e04e651366e68db7b394e259c65bce51d797fc0d900a7cc50.
Artifact metadata verified, not independently downloaded/hashed. UAT and
release packaging skipped by workflow conditions, not counted as passes.
