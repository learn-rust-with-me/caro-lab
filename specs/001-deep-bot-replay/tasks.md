# Tasks

- [x] T001 Verify repository, create branch from master, record constitution/spec/plan.
- [x] T002 Implement bounded expert engine, legal threat prioritization and selective deep search.
- [x] T003 Add tactical regression tests and expert diagnostic benchmark.
- [x] T004 Route only interactive level 3 to expert, cancel obsolete worker.
- [x] T005 Implement validated replay state with boundary tests.
- [x] T006 Implement board-first history, compact selector, slider and controls.
- [x] T007 Persist design-system page override and UAT checklist.
- [ ] T008 Run CI, fix failures and capture results.
- [ ] T009 Run paired strength/depth benchmark and Windows/Linux UI acceptance.
- [ ] T010 Converge spec and evidence; open review, do not merge master.

## Phase 1 verified baseline 2372326
- [x] T011 Linux/Windows baseline CI, security, 100-game tournament and depth evidence captured in evidence.md.
- [ ] T012 Strict rustfmt/Clippy and manual UI acceptance (still outstanding).

## Phase 2 — conservative VCT fork proof
- [x] T013 Add scoped five-ply double-three proof with every defender reply checked; separate proof telemetry, cancellation and budgets; Free/Exact only.
- [x] T014 Add positive/negative/exhaustion tactical fixtures and diagnostic position.
- [ ] T015 Run exact-head tests, repeat paired comparison against legacy and VCF-only ablation, measure latency and proof frequency.
- [ ] T016 Enable and converge strict source proposal; no auto-push by workflow.
- [ ] T017 General VCT and Proof Number Search (future work, not implemented).

## Phase 2 follow-up
- [x] T018 Record exact-head 200-game evidence and failure of >=50% VCF ablation target.
- [x] T019 Apply reviewed source-quality patch and fix remaining Clippy visit argument count.
- [x] T020 Optimize VCT candidate shortlist and local counter-win scan; add differential tactical tests.
- [ ] T021 Re-run strict CI and paired benchmarks on exact new head; fix failures and assess ablation before promotion.
- [ ] T022 Start general VCT/PNS only after conservative VCT quality/strength gates are reviewed.

## Phase 2.3 follow-up
- [x] T023 Record exact-head 200-game evidence, 50% ablation and unresolved strict gate.
- [x] T024 Repair remaining rustfmt/Clippy diagnostics without suppressing checks.
- [x] T025 Bound pattern cache invalidation with full-recompute differential tests across four rules.
- [x] T026 Add deterministic 100-game node-budget ablation, repeated pair validation and full traces; use precise timing for deadline overruns.
- [ ] T027 Verify exact-head strict source, workspace and 300-game evidence; review per-rule losses and timing before further search changes.

## Phase 2.3 evidence and quality follow-up
- [x] T028 Record 300-game result, deterministic repeat success, precise deadline overruns and parity decision.
- [x] T029 Apply the four remaining rustfmt hunks from exact-head CI.
- [ ] T030 Verify strict source on new head; manual replay UAT remains outstanding.

## Phase 3.0 — Experimental PNS
- [x] T031 Specify a separate, bounded Free/Exact proof-number solver; no default gameplay integration.
- [x] T032 Implement AND/OR tree, proof/disproof propagation, most-proving frontier selection, bounded resources and sound defender reductions.
- [x] T033 Add tactical, exhaustion, cancellation and incomplete-branch tests; add proof diagnostic example to CI.
- [ ] T034 Verify strict source, workspace and proof diagnostics on exact head; add independent deeper-proof certificate validation before any playing-engine integration.

## Phase 3.1 — Independent proof certificates
- [x] T035 Record initial PNS tactical evidence (6/6 tests, 3/5-ply proofs).
- [x] T036 Export a compact strategy certificate from proved AND/OR nodes; separate caro-core-only verifier replays all defender branches, including directly verified immediate-win reductions.
- [x] T037 Fail closed on illegal/missing/duplicate replies, counter-wins, depth/work/cancellation; require independent depth match before a PNS result is published.
- [x] T038 Add five-ply replay, tamper and manual negative tests, certificate diagnostics.
- [ ] T039 Verify exact-head CI and measure verification overhead before opt-in gameplay ablation.

## Phase 3.2 — Opt-in PNS integration
- [x] T040 Record exact-head 56-test/certificate and 300-game regression evidence; apply the remaining rustfmt hunk.
- [x] T041 Add bounded one-attempt experimental PNS stage with legal fallback, shared cancellation/node/deadline, and certificate telemetry; preserve default engine.
- [x] T042 Wire explicit environment opt-in only to interactive level 3; add stage and unsupported/low-budget fallback tests.
- [x] T043 Extend paired tournaments with two PNS-vs-Expert groups and deterministic repeat checks; document opt-in and promotion criteria.
- [ ] T044 Verify strict source, locked workspace, 500-game regression/ablation and PNS-specific metrics on exact head; review before any default promotion.
