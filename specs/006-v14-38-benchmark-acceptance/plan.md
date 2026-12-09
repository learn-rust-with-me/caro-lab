# Implementation Plan: V14.38 Phase 8

1. Verify the two Phase 7 Rustfmt fixes on the current branch. Another
   session already applied the exact changes in 62d21ec; preserve them.
2. Enable extended quality gates and independent source diagnostics for
   the V14.38 branch using existing scripts; retain original strict errors.
3. Add a Windows/Linux benchmark/build matrix after all strict gates and
   security. Reuse expert_benchmark; validate structured metrics and source
   identity with a Python standard-library validator and its self-tests.
4. Add three hosted actual-engine stress profiles using the existing
   isolated V14.37 stress harness. Do not change historical review logic.
5. Aggregate all required job results and fail on anything but success.
   Store exact source/lock and artifacts; keep failed run evidence.
6. Write reproducible 8 GiB manual UAT, endurance and paired-color gameplay
   protocol. Keep real results pending. Preserve current version until RC.
7. Fix exact CI failures; only then review acceptance and obtain owner
   decision before release or merge.

Keep existing pinned actions/toolchain and read-only workflow permissions.
No local Rust toolchain is available. New validators are exercised in CI.
