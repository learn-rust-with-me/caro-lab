# V14.37 Final Acceptance — release candidate 1

## Verified baseline reference (not RC1 verification)

Repository: learn-rust-with-me/caro-lab.
Commit: d364e7cb658b542bbb05feefeaef33942db18cf0.
Run: https://github.com/learn-rust-with-me/caro-lab/actions/runs/48022817312

Both Linux and Windows quality-evidence artifacts inspected. Rustc 1.100.1.
- Ubuntu: 118 passed, 0 failed, 2 ignored. Artifact ID 16150499107.
- Windows: 117 passed, 0 failed, 2 ignored. Artifact ID 16151547009.
- All three process-termination parent tests pass (11 scenarios), SQLite
  max_page_count/SQLITE_FULL retry passes, synthetic 100-game test passes.
- Both quality gates BASELINE_ONLY; formatting warning remains; Clippy
  completed with warnings. Neither ignored expensive test was executed.
- No separate PR workflow for that SHA was found.

## RC1 changes
- Bounded 1 MiB journal record reads during repair and replay; oversized
  input fails closed without truncation. Preserve the first torn-tail backup
  and create a new, separately synced backup on later repairs. Two new tests.
- Root package version 0.14.37-rc.1 and corresponding local Cargo.lock entry.
  No engine version/schema change or additional dependency in RC1.
- On pushes to dev/v14.37-storage-recovery, both platforms run the existing
  baseline + extended gate (synthetic 1000, parallel comparison, engine
  benchmark, two real self-play games per supported worker profile).
- Independent Ubuntu strict_source job checks original formatting and
  warning-free Clippy. On failure produces rustfmt.patch and a review-only
  rustfmt-clippy-proposal.patch with diagnostics. No automatic source push,
  no broad write permission, no lint suppression; original failure remains
  a failed check even if a local proposal succeeds.
- New CI and artifact contents must be reviewed against the exact RC SHA.

## Release gate
| Gate | Baseline d364e7c | RC1 requirement |
| --- | --- | --- |
| Locked resolve | pass | pass |
| Windows/Linux baseline check/test | pass | pass including new tests |
| Process-kill and quota tests | pass | pass |
| Synthetic 100 | pass | pass |
| Synthetic 1000 | not run | pass Windows/Linux extended |
| Parallel/sequential comparison | not run | pass |
| Engine and self-play benchmarks | not run | inspect CSV, no fabricated threshold |
| Strict fmt/Clippy | fail/advisory | clean on committed source, strict gate both OS |
| Release build and desktop smoke | not verified | actual release build, human UI/upgrade check |
| Backup/restore migration rehearsal | unit tests pass | copied real legacy data, no live overwrite |
| Actual 100/1000 engine games and 8 GiB stress | not run | record separately; not synthetic evidence |
| Physical ENOSPC/power loss and observed per-ply atomicity | open | document/resolve before claiming full durability |

Run manual strict extended on both platforms after correcting committed source:
    bash scripts/quality-gate.sh --extended
    powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1 -Extended

The standalone source proposal job cannot substitute for strict acceptance
of the committed tree. Inspect/apply the proposal against its base SHA, review
semantic changes and rerun CI. Extended runtime results are independent of
strict-source status; inspect each job and its evidence.

No tag, release, merge, binary signing or production approval has occurred.
Before release, obtain exact-commit evidence, resolve blockers, bump RC
version to 0.14.37, update local lockfile package version and rerun required
checks. Record release notes and artifact checksums. Keep master intact until
review and explicit merge/release authorization.

## Stable version preparation — 2026-12-08

RC1 exact commit 5ff7e7fbbb0472e4eba1ebad64345875e647a09b passed all 12 jobs in run 48041305674, including six automated UAT profiles. The project owner explicitly requested skipping personal Windows target-machine testing. Record this as a waiver, not a pass; hosted Windows/Linux gates remain mandatory. Target 8 GiB and real user-data migration remain unverified; no claim of full durability or target compatibility. Root package and its local lock entry are promoted to 0.14.37 only. Final exact-version CI must pass before merge/release. No publication or merge performed.
