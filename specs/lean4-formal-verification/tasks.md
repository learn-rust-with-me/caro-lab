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

T011–T015 accepted. T007c3 remains open; no production implementation proof or automatic merge.

## Phase 5 — fail-hard alpha-beta reference
- [x] T017 Record Phase 4 exact-commit PASS and artifact identity.
- [x] T018 Author clipping refinement, bound, cutoff and leaf-count proofs.
- [x] T019 Author Rust reference, 8192 generated guards, five tests.
- [x] T020 Extend CI and positive/negative guard pair; preserve baseline.
- [x] T021 Verify Phase 5 Lean proof/axiom and all 20940 guards (aa0a72e; run 48261800977).
- [x] T022 Verify Phase 5 Rust workspace/security, example tests and retained evidence (aa0a72e; run 48261801219; artifact 16263148144).
- [x] T023 Specify Phase 6A threat certificates; later TT and Aeneas remain pending.

Phase 5 accepted; see exact evidence below.
T016 remains open for later extraction. No production engine proof or merge.

### Phase 5 repair
- [x] T024 Diagnose 48260180504: redundant rewrite in clip_high; Rust
  baseline 48260180527 passed on 3ca247c.
- [x] T025 Replace the redundant rewrite with reflexivity, preserve all
  proof statements and verification gates.
- [x] T026 Review repaired exact-commit CI, including 20940 guards and
  five alpha-beta reference tests, before Phase 6.

T021–T023 accepted/implemented as specified; see Phase 5 exact-commit evidence.

## Phase 6A — certificate verifier
- [x] T027 Specify generic bounded AND/OR certificate contract.
- [x] T028 Author verifier soundness and exact coverage theorems.
- [x] T029 Independently enumerate archived Free witness (350 defenses,
  349 winning leaves; maximum five plies) and reject four mutations.
- [x] T030 Author Rust replay/certificate example, five tests and twelve
  generated guards, and wire formal CI.
- [x] T031 Obtain exact Phase 5 acceptance before advancing integration.
- [x] T032 Obtain Phase 6A kernel/axiom, 20952 generated guards and Rust
  workspace/security evidence; fix failures without weakening checks.
- [x] T033 Phase 6B actual board VCT and verified compression; other rules
  and production solver mapping remain open.

Phase 6A accepted on 90b276a (Lean 48265600455, Rust 48265600383). No master merge.

## Phase 6B.1 — compressed Free VCT candidate
- [x] T034 Author shared-policy verifier and generic soundness theorem.
- [x] T035 Author legal replay double-three fixture, independent defense enumeration and counterwin controls.
- [x] T036 Add Rust example tests, fourteen differential guards, imports and retained CI artifact.
- [x] T037 Verify Phase 6A repaired exact CI and Phase 6B exact kernel/axiom, all 20966 generated guards and Rust evidence.
- [x] T038 Promote accepted compression a0ee5d5 to integration/lean4 by fast-forward; no master merge.

## Phase 6B.2 — multi-rule candidate
- [x] T039 Record exact Phase 6A and Phase 6B.1 acceptance in documentation.
- [x] T040 Author MultiRule game and fail-closed replay entry point.
- [x] T041 Author replay-level soundness and move/terminal theorems (kernel pending).
- [x] T042 Author four-rule Rust differential fixtures.
- [x] T043 Add forbidden-move, counterwin and invalid-history tests.
- [x] T044 Wire CI, imports and retained fixtures; expected cumulative guards 21056.
- [x] T045 Verify exact-commit kernel, axiom audit, all 21056 generated guards and Rust workspace/security; promote only after success.
- [x] T046 Inspect baseline and V14.38 Expert source; split engine mapping to preserve branch isolation.

## Phase 6B.3.1 — engine-selected witness candidate
- [x] T047 Record Phase 6B.2 CI acceptance and promotion.
- [x] T048 Implement opt-in bounded candidate witness synthesis and Lean root-binding theorem (kernel pending).
- [x] T049 Add real choose immediate/VCF/VCT fixtures, invalid/cancel/budget/negative tests and seventeen generated guards.
- [x] T050 Wire formal CI and retained artifact; expected cumulative 21073 guards.
- [x] T051 Accept df67aa6: Lean 48270420942 and Rust 48270422142 PASS; fast-forward promoted to integration/lean4.
- [x] T052 Implement actual Expert VCF/VCT witness mapping on isolated compatible V14.38 source; retain exact evidence.
- [x] T053 Create isolated Expert candidate from 48b9ff4.
- [x] T054 Implement opt-in Expert adapter and actual solver fixtures.
- [x] T055 Accept df2b68c: Lean 48270901522 and Rust 48270900635 PASS, 21090 generated guards.
- [x] T056 Promote shared engine mapping to integration/lean4; keep Expert-specific adapter on accepted Expert source, copy compatible acceptance documentation only; no unrelated engine merge.

## Phase 7A — transposition source candidate
- [x] T057 Inspect actual legacy HashMap TT and isolated Expert packed Table.
- [x] T058 Author BitVec hash/undo, collision/side/depth, bound and reuse theorems (kernel/axiom PASS on e2ee010, run 48272484725).
- [x] T059 Add test-only actual private hash/probe fixtures and warm-cache versus full ranked-tree traversal.
- [x] T060 Wire 2933 differential guards, four Rust tests, collision negative control and retained artifacts.
- [x] T061 Accept a5d0333: Lean 48272780539 and Rust 48272780564 PASS, 24006 guards.
- [x] T062 Fast-forward integration/lean4 to a5d0333.

## Phase 7B — accepted Expert and compatible model promotion
- [x] T063–T068 Implement Expert packed model, actual storage and cache tests.
- [x] T069–T071 Repair Lean elaboration without weakening gates; accept b10341d: Lean 48282437018 and Rust 48282436995 PASS, 28479 guards.
- [x] T072 Copy exact accepted PackedTable.lean model and acceptance records to isolated common candidate; no Expert production changes.
- [ ] T073 Verify exact common candidate (24006 legacy guards, all fixed Lean model guards) and fast-forward integration only on full CI success.
- [ ] T074 Phase 8 pinned Aeneas extraction and direct primitive proofs on Expert-compatible candidate.
