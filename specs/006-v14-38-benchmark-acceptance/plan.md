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

## Pre-RC portable distribution

Use existing optimized binaries rather than recompiling in another packaging job. Download the canonical resolve metadata/lock; compare lock content normalized for Windows line endings. Hash the local built executable, run existing packer self-tests and native smoke, upload unsigned pre-RC packages. Independent job downloads packages and benchmark evidence, checks canonical lock and recomputes SHA-256 through the existing verifier. Extend hosted aggregate prerequisites; retain historical V14.37 job conditions. Record acceptance of the previous SHA before changing workflow. New packaging workflow must pass on its own exact head before any UAT artifact is offered as verified.
