# Tasks: Cloud Coach security

- [x] T001 Verify Task Controller baseline and source gate diagnostics.
- [x] T002 Apply three exact prior Rustfmt corrections.
- [x] T003 Define cloud threat model, limits and compatibility.
- [x] T004 Implement configuration/transport and error boundary.
- [x] T005 Implement bounded response accumulation and text validation.
- [x] T006 Add offline regression tests and security documentation.
- [ ] T007 Verify exact-head strict CI, audit and Gitleaks.
- [ ] T008 Perform explicit real API/desktop UAT with authorized credentials.
- [ ] T009 Continue data-path/storage and failure-handling review.

No source-complete task is a claim of executed tests or final acceptance.

T004–T006 are source-complete, including eleven offline tests. No Rust execution or real API UAT is claimed yet. T007–T009 remain open.

Run 48254041467 on 0683393 passed Resolve, Audit, Gitleaks and original Clippy (exit 0), but both platform jobs and strict_source failed on two Rustfmt differences in coach.rs. Exact formatting correction 3a24f88b69d69d71a903e3838c4c7b9efb878fd9. Combined strict acceptance remains open.
