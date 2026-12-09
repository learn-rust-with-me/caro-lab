# Tasks: V14.38 Phase 6

- [x] T001 Verify prior CI and branch/PR state.
- [x] T002 Specify recovery requirements and plan.
- [x] T003 Repair exact Phase 5 formatting difference.
- [x] T004 Implement typed memory-pressure error and bounded wait policy.
- [x] T005 Integrate attempt recovery with safe fresh/resume semantics.
- [x] T006 Expose recovery telemetry in GUI headless Self-play.
- [x] T007 Add deterministic wait, cancellation, retry and error tests.
- [x] T008 Add temporary journal replay regression.
- [ ] T009 Verify combined exact-head strict platform/security CI.
- [ ] T010 Converge and record evidence before Phase 7 acceptance.
- [ ] T011 Actual 8 GiB target measurement (deferred to Phase 8).

T004–T008 are source-complete; test execution remains unverified. T009/T010 remain open.

Run 48227419383 failed four Rustfmt differences; exact corrections committed separately. Phase 7 source continuation does not waive Phase 6 acceptance.
