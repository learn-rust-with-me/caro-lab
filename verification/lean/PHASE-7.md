# Phase 7A — Transposition table verification

Status: accepted on feat/lean4-phase7-tt-verification, based on
df67aa6af08502b04ee0bca9a5e62daed0e8b604 (6B.3.1, accepted and promoted). The legacy actual
table in caro-engine/src/lib.rs uses HashMap<u64, Entry> and verifies full
board and side before using the entry. Exact depth is required for value
reuse; a different depth may still supply a move-ordering hint. The
table is root-local, with fixed rule, root/evaluator/profile, width and
seed. No cross-context reuse is certified. The Expert branch separately
uses a packed BoardKey and bounded open-addressing Table; that structure
is not imported into integration/lean4 in this candidate.

## Kernel contracts
Transposition.lean models the exact wrapping 64-bit mix and XOR salts.
Prove factorization of XOR fold, appending a stone with turn change,
and applying the same move delta twice to undo. These are algebraic
proofs on sparse occupied-cell sequences; valid play additionally
requires unique occupied indices, an empty target and valid side.
A hash need not be injective. ProbeKey explicitly includes canonical
board, side and exact depth. Prove rejected collisions, wrong turns,
wrong depth, and identity of accepted value hits. Bounds are conditional:
Exact = truth, Lower <= truth, Upper >= truth. A valid fail-soft hit
has the same clipped value as the true value under an ordered query
window. Prove strict-window store classification for the Phase 5
fail-hard reference and reference cache reuse. This does not establish
global validity of every fail-soft production entry or of the unpruned
game tree.

## Executable evidence
Test-only tt_verification calls actual private zobrist/next_hash and
Search::visit. No production methods are changed. The one-node probe
test inserts actual Entry values and isolates hits versus exhausted
child recursion on nonterminal boards without immediate wins. It
includes deliberate same-key different-board collisions, wrong key,
turn, exact depth and three bounds with extreme i64 values. Another
test computes a full traversal of the same ranked finite tree using
fresh scores and no cache or cutoff, then warms actual Search with
fail-high, fail-low and full windows; validates bound polarity,
clipped value, actual one-node reuse and state restoration.

Counts: 2312 hash guards (450 empty-board and 128 seeded placements,
four checks each), 525 actual probe guards (three bounds, seven stored
values, five windows, five identity variants), 96 warm-cache guards
(48 searches, two checks each). Total 2933 new generated guards;
expected cumulative integration 24006. Three substantive Rust tests
plus one explicit fixture export test; six fixed Lean guards.
Fixture exporter writes only the explicit CI-provided file from a
test-only module. CI requires a true and false collision guard pair
and retains the generated data and expected failure log.

## Limits and follow-up
Proofs are for the mathematical contracts and finite-tree reference;
the Rust checks are finite evidence against the actual legacy cache
path, not formal Rust extraction. No benchmark or full engine
optimality claim. No production behavior or dependency changes.
Require exact candidate CI before promotion. Phase 7B should prove
packed BoardKey injectivity/roundtrip, slot collisions, bounded
open-addressing lookup and saturation refinement on the separate
Expert-compatible source. No master merge.

Initial candidate e2ee010b1ee14caaca2babbd5ebf65e288d3af33:
Lean 48272484725 kernel/axiom step passed; full differential and Rust
workspace 48272484650 acceptance pending at record time. Subsequent
candidate changes require their own exact-source verification.

## Acceptance record — Phase 7A
Exact commit a5d03337db653b182845a45a339106d7699c2f57: Lean run
48272780539 and Rust run 48272780564 completed successfully. Kernel,
1015 audited declarations, all 24006 guards (2933 new), four TT tests,
collision negative control, Linux/Windows, dependency audit and Gitleaks
passed. Artifact 16269000838, 184860 bytes, reported digest
sha256:fdb85d1865fcbf086262615533fb1645ae4d5adf9416ef33c4c03baecaff1836.
Metadata verified; archive bytes not independently downloaded/hashed.
Fast-forward integration/lean4 from df67aa6 to a5d0333 confirmed. Skipped
conditional UAT/release jobs not counted as passes. No master merge.
