# Tasks: Presentation extraction

- [x] T001 Document source and behavior-preserving extraction contract.
- [x] T002 Move view methods to app_view.rs and limit entry visibility.
- [x] T003 Remove wildcard board imports and unused root GUI imports.
- [x] T004 Enable strict resolve and platform verification for development branch.
- [x] T005 Compare relocated view body text exactly and retain existing tests.
- [x] T006 Verify exact-head Windows/Linux strict CI, audit and Gitleaks.
- [ ] T007 Verify desktop view equivalence, including replay and shutdown.
- [ ] T008 Reconcile V14.38 final acceptance fixes before integration.

This is the first Phase 2 slice, not completion of modular architecture.

Baseline 687b578 passed run 48246940793: five applicable jobs (resolve, audit, Gitleaks and both strict platform verify jobs), eleven conditional skips. Actual desktop equivalence and V14.38 reconciliation remain open. This does not accept later commits.
