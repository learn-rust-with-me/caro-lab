# Tasks: V14.38 Phase 8

- [x] T001 Verify current branch, closed PR, prior CI and roadmap.
- [x] T002 Define acceptance contract.
- [x] T003 Verify exact Phase 7 formatting correction (62d21ec).
- [x] T004 Enable extended and independent source gates.
- [x] T005 Add cross-platform optimized benchmark/build and CSV validator.
- [x] T006 Add actual-engine profiles and aggregate hosted gate.
- [x] T007 Add target-device/manual endurance and gameplay checklist.
- [x] T008 Validate workflow and validator execution.
- [x] T009 Fix all exact-head CI build/test/lint/security failures.
- [x] T010 Review actual benchmark, stress, build and hosted gate evidence.
- [ ] T011 Perform 8 GiB GUI/recovery/cancel/gameplay tests.
- [ ] T012 Prepare versioned RC and exact package verification; seek owner
  decision before merging or publishing.

Do not mark acceptance based on scheduled execution. All Phase 3–7
acceptance tasks remain open until verified. No new CPU quota or PR.

T004–T007 are source-complete. T008–T012 remain open until execution and review; no hosted/device PASS recorded.

### CI convergence — 2026-12-09

Run [48233128987](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233128987) at `2ee4853` passed Resolve, Cargo Audit, Gitleaks and original Rustfmt. Independent strict source job 148061857980 reported original_format_exit=0 and original_clippy_exit=101 (`clippy::some_filter`, caro-engine/src/lib.rs:372). Apply the exact suggested `then_some` correction; retain -D warnings. Both platform verify jobs were still running at this snapshot; their logs were unavailable until completion. Extend existing exact-SHA concurrency grouping to the V14.38 branch so a repair push does not cancel older diagnostic evidence. T008–T012 remain open; the final acceptance evidence must match the new HEAD.



### Verified hosted baseline — 2026-12-09

[Run 48233719011](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48233719011) passed every required strict and security job on exact source `4dc7679ae3085a21ef737166ebe839e590df0a11`; see [hosted acceptance evidence](../../docs/V14-38-HOSTED-EVIDENCE.md). The checked CI tasks refer to that tested source, not a claim that subsequent commits passed. Real device, GUI and strength acceptance remain open.

## Pre-RC UAT distribution addendum

- [x] T013 Record measured accepted-baseline evidence and artifact references.
- [x] T014 Implement unsigned Windows/Linux portable pre-RC packages, independent byte verification, and mandatory aggregate gate dependency. Source complete; execution pending.
- [ ] T015 Verify new exact-head CI, both pre-RC package artifacts, SHA-256/architecture/identity and native CLI smoke.
- [ ] T016 Run manual target-device UAT with verified pre-RC artifacts; preserve version 0.14.37 until explicit versioned-RC approval.

T011/T012 remain open. A new workflow change requires new exact-head hosted acceptance; do not transfer the previous PASS to new HEAD.

## Paired-color diagnostic addendum

- [x] T017 Define fixed openings, colors, rules, deadlines and cap semantics.
- [x] T018 Implement isolated gameplay runner and four Rust harness tests.
- [x] T019 Add independent Python transcript validator and four tests.
- [x] T020 Wire hosted matchup diagnostic and artifact retention.
- [x] T021 Run all tests, review exact-head six-game transcript and report
  measured W/D/L/unfinished separately from package verification.
- [ ] T022 Collect larger paired-opening/human-game evidence and actual
  target-device GUI tests; no Elo or invincibility claim.

T017–T020 are source-complete, not CI-passed. T015/T016 remain open for
the exact new candidate; previous pre-RC run 48244876920 is retained.

## Tactical regression candidate addendum

- [x] T023 Define immediate-win and one-reply defense witness semantics.
- [x] T024 Implement offline extraction, provenance checks and eight Python tests.
- [x] T025 Run analyzer after validated matchup in existing hosted job.
- [x] T026 Verify tests and exact-head regression-candidates.json artifact.
- [x] T027 Review actual witnesses and promote individually reviewed cases
  into a future Rust Expert III regression suite; no strength claim or
  automatic engine tuning.

T023–T025 source complete; no executed matchup result yet. Preserve earlier
exact-SHA CI evidence. T011/T012/T015/T016/T021/T022 remain open.

### Real-game witness regression addendum

T021/T026 verified on `36ec72db0b32f3df6b059d6fb7d32781e9d1cc52`: six-game transcript, eight analyzer
tests and artifact bytes/digests. T027 reviewed a real Free-rule loss
and added four Rust regression tests plus exact 53-ply fixture; source
complete only. See [evidence](../../docs/V14-38-RULES-RESOURCE.md#real-game-tactical-regression--2026-12-09).
- [x] T028 Execute new Rust witness regressions and strict gates on exact
  new candidate, repair any failure, and review proof result.
- [ ] T029 Analyze earlier root alternatives before claiming avoidable
  loss or changing search policy; larger tournament remains pending.
T015/T016 remain open on the current candidate; previously verified
portable artifacts are exact to their respective older SHAs. No GUI/8 GiB
acceptance, versioned RC or release authorization.

### Archived root audit addendum

- [x] T030 Implement independent bounded Free-rule root VCF auditor.
- [x] T031 Run five self-tests and local nine-ply audit (22 positions,
  4378 legal roots, 3477 positive certificates; all checked).
- [x] T032 Wire existing matchup CI and archive certificate report.
- [x] T033 Verify auditor job and report on new exact-head CI.
- [ ] T034 Investigate earlier quiet/VCT alternatives; no safe move or
  first avoidable loss is established by negative VCF results.

T029 has partial bounded VCF evidence (all ply-48 roots refuted at five
plies), but broader causal analysis remains open. T028 Rust regression
CI remains pending after exact formatting repair. No package/GUI target
acceptance, version change or release waiver inferred.

### Selective VCT addendum

T028 verified on 672cbe1 by Windows/Linux all-target quality gates and
Strict Source/security (run 48249946917). Full hosted acceptance for
later SHAs remains separate.
- [x] T035 Implement bounded one-quiet-move VCT and independent AND checker.
- [x] T036 Execute four local tests and archived nine-ply diagnostic
  (920 legal roots, 902 VCF witnesses, 18 VCT roots, no new refutations).
- [x] T037 Add VCT test and report generation to matchup CI.
- [ ] T038 Review exact-head CI and report bytes.
- [ ] T039 Extend mixed forcing-prefix/quiet search and investigate earlier
  alternatives before changing engine evaluation or screening.

T034 is partially investigated, not closed. No first avoidable loss or
safe alternative established. No GUI/8 GiB acceptance, version or release.

### Mixed VCF/VCT addendum

T033 verified on f7523a6 (run 48250961055, matchup artifact 16259407931):
local and CI archived VCF report bytes match. T038 remains pending on
its exact selective VCT source. T039 investigated by T040–T042 below;
no new positive witness found, broader cause remains unestablished.
- [x] T040 Implement mixed forcing-prefix/one-quiet certificate search.
- [x] T041 Execute four local tests and both nine-ply archived audits
  (2090 roots, 2056 VCF refutations, 34 mixed roots, no new refutations
  or budget exhaustion).
- [x] T042 Add mixed tests and report generation to matchup CI.
- [ ] T043 Verify exact-head CI and both report bytes.
- [ ] T044 Design bounded proactive ordering experiment and compare
  against current Expert II before changing its default behavior.

No safety claim from unrefuted roots. T029/T034 causal analysis remains
open; no GUI/8 GiB acceptance, release or merge.
