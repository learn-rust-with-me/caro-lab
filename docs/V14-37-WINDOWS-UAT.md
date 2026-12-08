# V14.37 — UAT, actual engine and migration rehearsal

## Baseline and scope

Exact RC1 commit 0a8ec4d4901986aef410a0ff7a2cbea9ac3e9fc0 passed all
five jobs of run 48032569660, including extended, strict, release builds
and independent binary SHA-256 on Windows/Linux. Linux Xvfb launch/lock
smoke passed. New UAT tooling requires new exact-commit evidence.
Version stays 0.14.37-rc.1; no stable tag, merge or production approval.

## Automated CI

Acceptance-branch pushes run six additional evidence profiles:
- migration/rollback on Ubuntu 24.04 and Windows Server 2022;
- actual engine on Windows: 100 games/1 worker, 100 games/2 workers,
  1000 games/2 workers (cooperative deadlines 1800/1800/7200 seconds,
  separate external watchdog, 165-minute maximum job duration);
- Windows native CLI UAT on the downloaded, independently verified
  executable, with version and relocated/override data path checks.

An aggregate job verifies every profile and checksum at the same source SHA,
committed lock, run ID and attempt. It only certifies automated UAT. It cannot
approve a stable release or a human checklist. Hosted runner RAM is recorded,
not assumed to be an 8 GiB PC. CI artifact names include commit and attempt.
Retain a complete run; rerun all jobs if an attempt is mixed.

## Windows target-PC acceptance

Use Python 3.11+ and a clean Git checkout of the exact candidate commit.
Rust/Cargo (pinned toolchain 1.100.1) required for stress/migration; not for
binary smoke itself. No new Rust dependency. Use a normal writable location,
not a system directory; allow sufficient free disk and time. Download the
matching Windows release artifact and independent verification artifact
from the same run. Extract both separately; windows.json is in the latter.
Run from the repository (PowerShell):

    .\scripts\windows-uat.ps1 -Mode Smoke -PackageDir C:\uat\package -VerificationJson C:\uat\verification\windows.json -ReportDir C:\uat\smoke-new
    .\scripts\windows-uat.ps1 -Mode Migration -ReportDir C:\uat\migration-new
    .\scripts\windows-uat.ps1 -Mode Stress100OneWorker -ReportDir C:\uat\engine-100-1-new
    .\scripts\windows-uat.ps1 -Mode Stress100TwoWorkers -ReportDir C:\uat\engine-100-2-new
    .\scripts\windows-uat.ps1 -Mode Stress1000 -ReportDir C:\uat\engine-1000-2-new

All report directories must be new. Never point report output at existing
data. Stress profiles default to requiring an approximately 8 GiB OS-visible
physical RAM profile (7–8.5 GiB) and a non-hosted-CI machine. This is a
heuristic, not proof of hardware configuration. Use -AllowNonTargetHardware
for non-target evidence; do not label it target acceptance.
Builds use locked dependencies and target/uat-v14-37. The runner records
actual completed game count, elapsed seconds, sampled RSS/available RAM/CPU,
audit counts, tool hashes, source and lock identity. Failure, partial
completion, deadline, missing memory readings or inconsistent data fail.
2 GiB process and 1.5 GiB available reserve are sampled soft limits, not
OS-enforced caps. External watchdog bounds the headless stress executable.
Report evidence/ holds logs and SHA256SUMS.txt; work/ retains isolated data
locally. Hosted CI uploads evidence only, not full engine dataset bytes.

Smoke uses exact verified binary and checks the native CLI, then launches a
real visible Studio window with a new CARO_DATA_DIR, confirms second-instance
lock rejection, requests WM_CLOSE, waits for successful exit and checks the
SQLite store. No synthetic clicks, no live user data. If the Windows desktop
or graphics stack cannot open a window, smoke fails rather than pretending
success. Run on an interactive desktop, not an unattended service. It does
not verify game interaction or accessibility. The generated
manual-uat-template.json remains pending until a person completes PvP,
PvE, rules, bot watch/headless, history/restart, settings/DPI and copied-data
upgrade checks. Preserve real notes/evidence separately and verify before
sign-off. Do not edit a generated evidence file without updating its checksum
and recording the human reviewer and date separately.

## Synthetic migration and rollback

Fixture uses V14.36 history and watch row shapes (reference master commit
c22f343e20d9cf00b8d7d15e2d99e1be85595706): one watched game across dates,
one human game, one pending human commit and a preferences slot. It is
synthetic and does not contain real user data. Actual backup/restore,
history_store recover (twice), SQLite integrity, dataset_audit and export
tools are used. Verify original legacy files unchanged, imported IDs and
exactly-once pending projection, selfplay only export and its hashes,
verified migrated backup/restore, refusal of an existing destination,
refusal of a tampered backup, and byte-exact restore of the original legacy
tree to a separate rollback directory. Older executable is not run on
migrated data. A real legacy dataset and old-version runtime compatibility
remain separate target-PC rehearsal; never overwrite live data.

## Final gate

Do not publish stable until exact-head automated UAT passes, independent
target Windows smoke + actual engine 100/1000 on 8 GiB and manual UAT
are reviewed, real copied-data upgrade/rollback evidence is reviewed, and
remaining durability limitations are accepted/documented. Physical ENOSPC,
arbitrary power-loss/torn writes and per-ply observed-session atomicity
remain outside proven coverage. Then bump stable version and lock entry,
repeat exact-version release evidence, review and explicitly authorize merge
and release. Unsigned RC1 remains a candidate, not production.
