# Tasks

- [x] T001 Inspect runtime root, project lock and storage entry points.
- [x] T002 Specify trust boundary and compatibility.
- [x] T003 Implement path type guards and fixed managed path checks.
- [x] T004 Guard selected JSONL and SQLite entry points.
- [x] T005 Add eight deterministic tests; four symlink cases Unix-only.
- [x] T006 Combined baseline 26ef5c1 passed exact-head Windows/Linux locked CI and security (48259726002).
- [ ] T007 Windows reparse-point UAT, broader checkpoint paths, atomic containment and permission review.

Run 48256747545 at 6b4cf4e: Resolve, Audit, Gitleaks and independent original Clippy passed; strict verify and strict_source failed on one trailing-comma Rustfmt difference in app_view.rs. Apply the exact hunk; no test execution inferred. T006 remains open until the new exact head passes.
