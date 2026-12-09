# Tasks

- [x] T001 Verify baseline CI and inspect storage/self-play paths.
- [x] T002 Specify byte limits and trust boundary.
- [x] T003 Implement bounded SQLite payloads and catalog v3 marker.
- [x] T004 Extend journal, worker and audit path checks.
- [x] T005 Add 10 regression tests.
- [ ] T006 Exact-head strict CI and security verified.
- [ ] T007 Summary semantic/aggregate limits, remaining paths and real-device UAT.

Run 48262243305 on 57fa195 failed both platform jobs and strict_source on nine Rustfmt hunks across five files; Resolve, Audit, Gitleaks and independent original Clippy (exit 0) passed. Apply the exact formatting corrections. No test pass inferred until subsequent exact-head verification.
