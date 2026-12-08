# V14.37 RC1 hotfix — exact-commit evidence

Original RC1: eb25e49f3a19e7ab729ed85c9b742a45a7d23764, run 48024316586.

- Ubuntu resolve/check passed, test failed in caro-storage crash_tests at
  dataset_audit::audit after a parent recovery lock was closed, with
  WouldBlock (OS error 11). The first crash boundary had already passed.
  Concurrent subprocess/lock contention is a suspected cause, not a proven
  data-loss bug. No benchmarks ran on this failed Linux job.
- Strict-source artifact 16151566758: original fmt exit 1, original Clippy
  exit 101, clippy --fix exit 0, proposal strict Clippy exit 101.
- Formatting commit d70b6e133553996ccec5f10873ab9b4db9e9333f applies the
  exact 50-file artifact proposal, SHA-256
  f71b71dccb496a85eaa3a1471410b7e5bf6a60a77c1098692095ee71c14f4049.
  Original/proposed Git blob hashes validated; no non-Rust files changed.
  Temporary read-only proposal branch transferred these verified source
  blobs, not a runner with repository write permissions.
- Hotfix serializes crash-parent fixture cases and permits a 2-second
  bounded WouldBlock-only retry after known writer exit/lock close. Adds
  a helper regression test. Persistent lock failures and integrity errors
  remain test failures. Production locking is unchanged.
- Address remaining reported lint categories mechanically: SearchStyle
  groups existing profile/seed in ranked and choose_controlled; alpha/beta
  windows grouped for engine and review search; BatchOptions groups resume
  and worker count in run_batch_with_workers. Internal workspace call sites
  updated; this is a source-level API change for direct callers of these
  two functions, not an engine algorithm, checkpoint or data schema change.
  Existing public choose/choose_profile/run_batch wrappers stay unchanged.
  Other changes use slice fill in fixtures, alias the review scan result,
  initialize test fields directly, and use a unit message for the formerly
  ignored chart-selection payload. No broad lint suppression.
- CI on the acceptance branch uses a SHA-specific concurrency group to
  avoid cancelling the original benchmark run while the fix is tested.

The version remains 0.14.37-rc.1; no release, tag or merge. The hotfix must
pass baseline, extended and strict checks at the exact new commit. The old
Phase 5 passing results do not substitute for the new run. Actual 100/1000
engine games on target 8 GiB hardware and GUI/upgrade acceptance remain open.

## Original RC1 Windows extended evidence

Artifact 16152053221, run 48024316586, job 147333210816 (Windows 2022):
- 119 passed, zero failed, 2 ignored in the baseline run. Both ignored tests
  were subsequently run by the extended gate and passed.
- Synthetic 1000: 2 workers, replay + audit 202.859 s (295.77 games/min),
  whole test including fixture setup 317.12 s (189.20 games/min). This is
  storage pipeline throughput on scripted fixtures, not engine throughput.
- Parallel/sequential regression: pass in 4.08 s.
- Engine benchmark: 4 positions x 3 levels x 3 repeats. Median microseconds
  by level: 34.5 / 255 / 8226.5. Maximum: 62 / 668 / 31837.
- Actual self-play short benchmark, two games per profile: 1 worker 2.114 s,
  56.767 games/min, sampled RSS peak 5.296875 MiB; 2 workers 1.122 s,
  106.906 games/min, sampled RSS peak 5.46875 MiB. Observed speedup 1.883x.
  Sampled process CPU peak 13.51% / 16.01% of host total capacity.
- No exact hardware acceptance or 100/1000 real-engine results inferred.
- Original workflow conclusion remains failed due to Ubuntu test and
  strict-source jobs. Windows was BASELINE_ONLY with extended checks.

The new acceptance push additionally runs required fmt/Clippy -D warnings
on both OSes after the extended evidence steps, followed (only if passed)
by a locked optimized desktop release build and binary SHA-256 report.
Neither strict nor build checks are waived; the independent source proposal
job remains read-only. A release build does not certify GUI runtime.
