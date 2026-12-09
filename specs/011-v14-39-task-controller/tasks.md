# Tasks: Task Controller

- [x] T001 Verify previous CI and branch state.
- [x] T002 Repair three exact Rustfmt differences.
- [x] T003 Specify lifecycle and shutdown contract.
- [x] T004 Encapsulate logical activity and cancellation state.
- [x] T005 Classify RAII tickets across five producers.
- [x] T006 Route completion/guard/view access and preserve existing tests.
- [x] T007 Add deterministic task and duplicate completion regressions.
- [x] T008 Enable independent strict-source diagnostics on V14.39.
- [ ] T009 Verify exact-head strict CI and security.
- [ ] T010 Real desktop equivalence and V14.38 reconciliation.

No source-complete milestone implies executed tests or release approval.

Six new tests (five TaskController, one typed Shutdown accounting); existing tests adapted. T004–T008 are source-complete, not execution-verified. T009/T010 remain open.

Run 48252628009 at c832858 passed Resolve, Cargo Audit and Gitleaks. Both platform verify jobs stopped at three Rustfmt differences. Independent strict_source reported original_format_exit=1 and original_clippy_exit=0; the original gate failed. Exact corrections committed in 7e2a7e0ddb6ae42e0f77c65ea1e8c393bbf05e5b. Combined strict CI acceptance remains open.
