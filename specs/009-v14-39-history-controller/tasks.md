# Tasks: History Controller

- [x] T001 Verify presentation baseline and V14.38 progress.
- [x] T002 Specify controller ownership, compatibility and scope.
- [x] T003 Extract private catalog state and read-only accessors.
- [x] T004 Extract refresh/paging coordination and update view consumers.
- [x] T005 Relocate three existing tests and add four deterministic tests.
- [ ] T006 Exact-head Windows/Linux strict CI, audit and Gitleaks.
- [ ] T007 Manual history/replay equivalence, including page changes.
- [ ] T008 Reconcile final accepted V14.38 changes before integration.

Source-complete does not mean test-passed. No new async page I/O,
schema, dependency, engine change, PR, merge or release.

Run 48249439384 at e27f69a passed resolve, audit and Gitleaks; both strict platform jobs failed five Rustfmt differences before build/test. Exact corrections in f3542bb4e70be4491433fc3e8eac199635bef2f5. Combined strict acceptance remains open.
