# Tasks: Persistence Controller

- [x] T001 Verify branch and previous CI; identify exact fmt differences.
- [x] T002 Apply exact history formatting repair independently.
- [x] T003 Specify persistence state, storage boundary and write order.
- [x] T004 Extract private persistence state and startup/record adapters.
- [x] T005 Extract retry/autosave/forced shutdown policy.
- [x] T006 Preserve history guards and add deterministic fault tests.
- [ ] T007 Verify exact-head strict platform CI/security.
- [ ] T008 Verify desktop shutdown and persistence equivalence.
- [ ] T009 Reconcile final V14.38 changes before integration.

No async writer or release acceptance implied by this slice.

T004–T006 are implemented, including seven mock-store tests. Tests have not run locally; T007–T009 remain open.

Run 48250546385 at 6158e8b passed Resolve, Cargo Audit and Gitleaks, but both platform verify jobs stopped at three Rustfmt differences (including the history view loop). Exact corrections in 50d7f533c166d24329793f1af11dd0a2575a19c7. T007 remains open; combined strict CI is required.
