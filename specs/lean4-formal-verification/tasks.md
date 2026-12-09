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
- [ ] T014 Verify exact-head Lean kernel, axiom allowlist and all 12748 generated guards; repair any proof or fixture failure.
- [ ] T015 Verify exact-head Rust workspace/security gates and record Phase 4 acceptance.
- [ ] T016 Extend AlphaBeta and later Aeneas with separately reviewed scope.

T011–T013 are source-complete; new kernel/Rust execution is pending. T007c3 remains open; no production implementation proof or automatic merge.
