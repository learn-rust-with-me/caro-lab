# Phase 8A — Aeneas Rust extraction and first direct proofs

Status: source candidate, pending actual extraction and proof CI. Expert
baseline b10341d passed 28479 differential guards and Rust workspace.
Shared packed model promotion candidate bb7661b remains separate.

## Exact pins (2026-12-09)
- Aeneas source: https://github.com/AeneasVerif/aeneas/tree/0a8562fa5bf989a4ecfd7d89af51f6b70509142b
- Release: nightly-2026.12.09-0a8562f, linux-x86_64.
- Release SHA-256: f12b4bab3fbc08a1f021432a8dd00a819aaf9e7f533d47b087e0d83f6e55a829
- Charon pin: 3f69bd9f4c823f77943875ae377a43b7e2c3117a.
- Rust nightly-2026-11-25, Lean 4.36.0, Mathlib fc4f59e577feb1a4956671bc04ac18aaaf8cd842.
- Existing verification/lean remains on 4.32.1. No Rust runtime dependency.

## Production source boundary
crates/caro-core/src/verified_primitives.rs contains eleven simple
scalar kernels. Actual at, placement_legality, classify_move,
Rule::wins_with_run and BoardKey::pack now call them. This is a
semantics-preserving refactoring candidate; all existing guards and
workspace tests must pass before acceptance. Board dimensions remain
15 by 15; opening-empty-board scan remains short-circuited. The
test-only extraction stage copies the identical production file
byte-for-byte to a dependency-free temporary Cargo crate. No maintained
Rust or Lean mirror, no generated code hand-editing. The original
source and exact commit hashes and LLBC/generated output are retained.

## Pipeline
Download the pinned binary release, verify checksum, install exact
Charon nightly, run charon cargo --preset=aeneas, translate LLBC with
Aeneas -backend lean, compare transitive dependency revs to the verified
bundle, build isolated Lean package and audit CaroAeneas proofs.
Reject unfinished proof bodies and external opaque declarations.
CI must fail closed on extraction, missing generated symbols,
dependency mismatch, proof failure or nonallowed axioms.
The Aeneas package dependency is verification-only, separate from
the original dependency-free reference and production Cargo workspace.

## First direct theorem candidates
Theorem file CaroAeneas.lean imports actual generated CaroPrimitives.
Eleven propositions cover coordinate bounds, index, side validity,
cell emptiness, opening-center predicate, Free/Exact/Blocked run
classification, two-bit digit validity, word index and shift range.
No full BoardKey packing or array safety proof yet, no recursive Renju
proof, no Aeneas extraction of entire engine. Actual kernel acceptance
is not claimed until exact CI succeeds. Next prove complete board
access, move legality composition, packed word update and BoardKey
roundtrip refinement; retain the mathematical model from Phase 7B.

## Acceptance
Require original Lean 28479 guards, Rust workspace/security and new
Aeneas extraction/proof workflow on the same commit. Retain actual
generated LLBC and Lean, proof log, toolchain and dependency manifests,
source and release hashes. Do not count skipped conditional UAT
or benchmark jobs as passes. No master merge.

## Initial CI repair
Run 48344676351 on 45e8c3b downloaded and verified the pinned release
and installed the exact nightly successfully. Extraction stopped at
Charon's CLI version probe: this pinned Charon uses the `version`
subcommand, not `--version` (verified in its pinned cli.rs). Correct the
probe without changing the pinned versions, checksum or proof gates.
