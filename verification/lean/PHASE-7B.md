# Phase 7B — Packed BoardKey and bounded open addressing

Status: accepted at b10341d on isolated Expert baseline df2b68c (accepted
21090 guards). Phase 7A a5d0333 (24006 guards) was accepted and promoted
to integration/lean4. See PHASE-7.md. The common Transposition.lean
model is copied unchanged; the test-only Search::visit fixture uses
the Expert Table::try_new/get/insert API instead of HashMap. Both
Expert-specific and prior formal gates are preserved.

## Board key model
The real BoardKey packs 225 cells (0,1,2) into eight u64 words with
two bits per cell, 32 digits per full word and one in the final word.
The Lean model encodes little-endian base-four words with exact
chunk sizes [32,32,32,32,32,32,32,1]. It rejects other board lengths
or colors. Prove digit roundtrip, digit encoding bound, chunk roundtrip,
whole-board roundtrip and injectivity for valid boards. Actual Rust
word representation is compared with the arithmetic model, including
all single cells/colors, invalid colors, dense seeded boards and zero
padding; this is finite implementation evidence, not a global
bitwise Rust refinement theorem.

## Open addressing
The implementation allocates power-of-two slot count at least twice
the entry cap, probes from key & mask and wraps linearly. The Lean
model rotates the slots using modulo and scans to first empty or
equal full hash. Prove scan soundness (returned offset/slot identity)
and completeness conditional on a reachable prefix of occupied
different-key slots. Payload lookup checks board words and side;
exact depth and bound reuse retain the Phase 7A contracts. Prove
saturation freeze, invalid-entry no-op, entry count bound, and
admitted allocation size bound. The cap is 32768 entries, 8 MiB
reserved slot payload, excluding allocator overhead. These are
contract and conditional reachability proofs, not yet a universal
invariant-preservation proof of Rust open addressing or allocator.

## Actual implementation evidence
The test-only packed_verification module accesses private production
BoardKey::pack, Table::locate/get/insert/try_new. No production code
paths change. Compare full word values and independent decoder,
physical slot snapshots, same-key replacements, wrap-around
collisions, missing entries, wrong board/side, disabled/saturated
tables and full entry metadata against a bounded Rust reference map
and independently executed Lean model. The four traces (caps 0,1,4,8)
use 24 insert attempts each and eight colliding keys per step.
19 allocation boundary cases check physical slot count, cap and
actual reserved bytes; fill to cap, verify no extra insertion and
no reallocation. The previous actual Search::visit probe and
warm-cache tests are repeated with Expert packed storage.
New guards: 1135 packing, 3264 physical trace, 57 allocation = 4456.
Four Rust tests (three substantive plus explicit exporter), six fixed
Lean guards and positive/negative slot collision controls. Expected
cumulative: 21090 + 2933 + 4456 = 28479. No production dependency,
behavior, storage schema or master changes. Full exact CI is required.

## Initial CI repair
Initial source ea466d8, Lean run 48282095764, failed kernel elaboration
in scan_sound and scan_reaches: reflexive branch simplification, a
variable substituted by equality elimination, and reserved identifier
prefix. Repair simplification, derive the induction fact before
equality elimination, and rename the binder. All theorem propositions,
axiom gates and fixture counts are preserved. Exact repaired CI pending.

Second Lean attempt 48282274373 at 1f608bd reached the strict
unused-simp-argument check: Nat.succ_eq_add_one was redundant in
scan_reaches. Remove only that argument, retaining warningAsError,
all theorem statements and every CI gate. Exact repaired CI pending.

## Acceptance record — Phase 7B
Exact source b10341df523a827993f8f57910263019e87f3a8c: Lean run
48282437018 and Rust run 48282436995 completed successfully. Kernel,
1186 audited declarations, all 28479 generated guards (4456 packed,
2933 adapted Phase 7A), both four-test suites, expected negative
controls, Linux/Windows, dependency audit and Gitleaks passed.
Artifact 16272574043, 209010 bytes, reported digest
sha256:c6bf4263167d79b63265ddda6cb2cf4ab5d2ae0d50cdb0e6658a1455e3da5392.
Metadata and exact source verified; archive bytes not independently
hashed. Conditional UAT, benchmark and release jobs skipped, not passes.
The shared model is eligible for isolated common integration CI;
Expert-specific engine and fixtures remain on the accepted branch.
No master merge or cross-branch engine import.
