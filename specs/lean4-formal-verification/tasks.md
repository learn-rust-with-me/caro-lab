# Tasks

- [x] T001 Inspect actual caro-core baseline and identify exact rule semantics.
- [x] T002 Author pinned Lean package and initial specifications/theorems.
- [x] T003 Author Rust API differential fixture generator and independent Lean board model.
- [x] T004 Author CI with axiom allowlist, minimum fixture count and negative control.
- [x] T005 Obtain Bootstrap exact-commit Lean CI proof and differential evidence (c9b6cb7; runs 48223364893 and 48223374671).
- [ ] T006 Obtain review and configure required check if approved; no automatic merge.
- [x] T007a Author executable Renju and Swap2 helper models, theorems, fixed and differential guards.
- [x] T007b Obtain Phase 2 exact-commit Lean CI evidence (1980386; PR run 48224216615; 5068 guards, artifact 16247605690).
- [x] T007c1 Author fuel-stability and typed opening protocol theorems.
- [x] T007c2 Validate new invariant proofs and opening model in CI (merged master 62a48cb; run 48255398511).
- [ ] T007c3 Integrate opening protocol with actual UI/checkpoint/replay semantics.
- [x] T009a Author deterministic generated property/differential fixtures (4 seeds, 5632 guards).
- [x] T009b Confirm 10700 guards, Rust metamorphic assertions, proof audit and artifact on merged Phase 3 source 62a48cb (run 48255398511).
- [ ] T008 Extend to search proofs and Aeneas extraction.

## Phase 4 — minimax reference model
- [x] T010 Verify consolidated baseline on integration/lean4.
- [x] T011 Author binary-tree minimax and strategy correctness theorems.
- [x] T012 Author independent Rust reference and 2048 generated guards plus four tests.
- [x] T013 Extend pinned formal CI, imports, negative control and artifacts.
- [x] T014 Verify Phase 4 Lean kernel, axiom allowlist and all 12748 generated guards (e61fab4; run 48257645696).
- [x] T015 Verify Phase 4 Rust workspace/security gates and record acceptance (e61fab4; run 48257645586).
- [ ] T016 Extend AlphaBeta and later Aeneas with separately reviewed scope.

T011–T013 are source-complete; new kernel/Rust execution is pending. T007c3 remains open; no production implementation proof or automatic merge.

## Phase 5 — fail-hard alpha-beta reference
- [x] T017 Record Phase 4 exact-commit PASS and artifact identity.
- [x] T018 Author clipping refinement, bound, cutoff and leaf-count proofs.
- [x] T019 Author Rust reference, 8192 generated guards, five tests.
- [x] T020 Extend CI and positive/negative guard pair; preserve baseline.
- [ ] T021 Verify exact-head Lean proof/axiom and all 20940 guards.
- [ ] T022 Verify exact-head Rust workspace/security, example tests and retained evidence.
- [ ] T023 Phase 6 threat certificate specification; later TT and Aeneas.

Phase 5 source is complete; proofs and Rust comparisons are not yet executed.
T016 remains open for later extraction. No production engine proof or merge.

### Phase 5 repair
- [x] T024 Diagnose 48260180504: redundant rewrite in clip_high; Rust
  baseline 48260180527 passed on 3ca247c.
- [x] T025 Replace the redundant rewrite with reflexivity, preserve all
  proof statements and verification gates.
- [ ] T026 Review repaired exact-commit CI, including 20940 guards and
  five alpha-beta reference tests, before Phase 6.

T021–T023 remain open. No kernel or axiom audit acceptance for Phase 5 yet.
