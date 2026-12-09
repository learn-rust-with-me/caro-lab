# Tasks

- [x] T001 Verify CI, merge eligible PR #26, repair exact formatting.
- [x] T002 Specify barrier, completion identity and ordering contract.
- [x] T003 Add bounded bot slot and independent batch sequence.
- [x] T004 Add history request identity and adapt refresh tests.
- [x] T005 Protect message/tick/retry and stop/shutdown routing.
- [x] T006 Add offline fault-injection and lifecycle regressions.
- [x] T007 Exact-head strict CI and security verification on 152281a (run 48265857542).
- [ ] T008 Desktop UAT and integration reconciliation.

Seven additional deterministic tests authored (four Store/update cases, two TaskController cases and one refresh identity case). Run 48265857542 on 152281a passed all six applicable gates (Resolve, Audit, Gitleaks, strict_source, Windows/Linux Verify); ten conditional skips. T007 is verified on that exact source. T008 remains open. Next checkpoint: Phase 3.5 Async Persistence Worker. New commits require their own checks.
