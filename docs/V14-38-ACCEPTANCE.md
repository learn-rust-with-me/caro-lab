# V14.38 manual target-device acceptance (pending)

Use a clean checkout of the exact candidate SHA, pinned Rust toolchain,
an actual nominal 8 GiB Windows/Linux device, and disposable copies only.
Record source SHA, lock SHA-256, date, OS, CPU, installed/visible memory,
power mode and other workloads. Do not use production data or publish
private history. Hosted runners are not a substitute.

## Automated commands on the target device
Run strict extended quality gate:
- Windows: `pwsh -File scripts/quality-gate.ps1 -Extended`
- Linux: `bash scripts/quality-gate.sh --extended`

Run `cargo run --locked --release -p caro-engine --example expert_benchmark`
and retain its CSV (stdout only). Validate with:
`python scripts/validate_expert_benchmark.py validate --csv reports/expert.csv --out reports/expert.json`.

Run each profile into a new output directory:
```text
python scripts/uat_v14_37.py stress --games 100 --workers 1 --deadline 1800 --require-target-8g --out reports/v14-38-device-100-1
python scripts/uat_v14_37.py stress --games 100 --workers 2 --deadline 1800 --require-target-8g --out reports/v14-38-device-100-2
python scripts/uat_v14_37.py stress --games 1000 --workers 2 --deadline 7200 --require-target-8g --out reports/v14-38-device-1000-2
```
Record sampled RSS/available RAM, CPU, elapsed seconds, games/minute and
dataset audit; compare against the same-host V14.37 baseline if available.
Soft policy: RSS <2048 MiB, available >=1536 MiB at recorded samples.
No claim of an OS quota or absence of between-sample spikes.

## Desktop UAT
Use a disposable project data directory. Record PASS/FAIL/BLOCKED with
observed times and exact reproduction steps, not expected values.

| Case | Procedure | Actual |
|---|---|---|
| GUI-01 | Launch, play PvP and PvE on all three levels; verify rule legality | Pending |
| GUI-02 | While expert is thinking, undo/new and confirm stale result is ignored | Pending |
| GUI-03 | Close during Expert search; verify drain, latest session and restart | Pending |
| GUI-04 | Close during watched Bot × Bot, review and history refresh | Pending |
| GUI-05 | Stop/close during active headless batch and memory-recovery wait | Pending |
| GUI-06 | Resume same run and audit journal, worker checkpoint and projected dataset | Pending |
| GUI-07 | Induce reversible storage write failure on disposable data; verify exit remains blocked | Pending |
| GUI-08 | Observe RAM recovery/admission hysteresis; no forced process termination | Pending |
| GUI-09 | Copy V14.37 data, validate upgrade/restart/rollback on copy | Pending |

Measure close/cancel latency with a stopwatch, RAM working set and
responsiveness while workers run; retain screenshots/logs without personal
data. Do not intentionally exhaust OS memory or kill an active live-data
process. Use reversible, controlled test conditions. Record a blocked
test instead of claiming an induced condition occurred.

## Strength evidence (not automated by the hosted gate)
Run a documented paired-color match protocol: same legal starting
positions and rule, Expert II versus legacy at level 3, swap engine colors
for each opening, record moves, time and terminal outcome. Report W/D/L,
total games, time budgets, opening fixtures and unfinished-game handling.
Human gameplay may supplement this with saved loss positions for
regression tests. Position benchmark and proof tests do not imply Elo or
unbeatable play. All actual match counts/results are pending.

## Optional 10000-game endurance campaign
Ten independent audited 1000-game runs with unique output directories
and two workers (or record unsupported device). Retain all ten evidence
manifests and report aggregate completed count, failures and timings.
Do not describe this as a single 10000-game continuous batch. Run only
by deliberate owner choice; long-duration test, not automatic CI.

## Release decision
Hosted gate, manual target evidence, strength evaluation and versioned RC
packaging are separate. Mark waivers explicitly with owner/date/scope;
a waiver is not PASS. Current builds still carry 0.14.37, so do not
publish as 0.14.38. Obtain explicit authorization, bump version with real
lockfile consistency, rerun strict gates and independent SHA-256 package
verification before any release or master merge.

## Hosted baseline and pre-RC package procedure

The accepted hosted baseline is recorded in [V14-38-HOSTED-EVIDENCE.md](V14-38-HOSTED-EVIDENCE.md). The new V14.38 workflow produces unsigned `v14-38-pre-rc-<os>-<sha>-a<attempt>` portable package artifacts only after successful benchmark/build and native CLI smoke. Require the same-run independent `v14_38_verify_pre_rc` job and aggregate hosted gate to pass. Download the matching platform artifact; extract it into a new writable directory, verify every file listed in SHA256SUMS.txt, and check BUILD-INFO.json against the candidate SHA and run. On Windows verify each SHA-256 with Get-FileHash; on Linux use sha256sum -c SHA256SUMS.txt. Set CARO_DATA_DIR to a new absolute disposable path before launching. The binary still identifies as 0.14.37, not a published 0.14.38 release. Never overwrite a live install or load original production data during UAT. New exact-head verification and all manual cases remain pending until observed.

## Automated initial strength diagnostic

The V14.38 branch also runs a small paired-color hosted comparison using
`cargo run --locked --release -p caro-engine --example expert_matchup`.
For a local rerun set GITHUB_SHA to the exact clean checkout SHA, redirect
stdout to games.jsonl, and run
`python scripts/validate_expert_matchup.py validate --input games.jsonl --out summary.json`.
The three fixed Free/Blocked/Exact prefixes produce six games. Both
engines have a 12-second soft move deadline, but different existing
node limits (Expert 200k; legacy level 3 30k). At most 60 newly played
plies per game; capped games are unfinished, not draws. The separate
validator independently replays every move and recomputes the outcome.
Hosted artifacts contain moves, per-turn timing, Expert diagnostics and
summary. This is an initial small campaign, not equal-compute testing,
a win-rate acceptance threshold, or evidence for Renju/Swap2. Results
remain pending until verified. Larger paired-color and human tests
remain part of target-device acceptance.

## Offline tactical candidate review

The matchup job now emits regression-candidates.json after replay validation.
Run `python scripts/analyze_expert_matchup.py self-test` and then
`python scripts/analyze_expert_matchup.py analyze --input games.jsonl --validation summary.json --source-commit EXACT_40_HEX_SHA --out candidates.json`
with a clean checkout and fresh output path. Verify GitHub artifact
provenance separately. For each missed immediate win or avoidable immediate
loss, replay the prefix, compare the chosen move against acceptable_moves,
and review before adding a Rust regression. No-one-ply-defense and
loss-context-only records are not proof of prior engine errors. All results
remain pending until a real transcript passes. This is not GUI move grading.

## Archived Free-rule VCF root audit

Run `python scripts/audit_expert_vcf.py self-test` and
`python scripts/audit_expert_vcf.py analyze --plies 9 --start 6 --end 48 --out reports/archived-free-vcf.json`
with a fresh output path. The archived fixture is replayed before analysis;
positive certificates are checked by a separate geometric oracle. Root
coverage is exhaustive only for Free and the specified VCF horizon. An
unrefuted move is not proven safe. A node-limit failure invalidates the
whole audit. See the recorded measurements in V14-38-RULES-RESOURCE.md.

## Selective VCT root audit

Run `python scripts/audit_expert_vct.py self-test` and
`python scripts/audit_expert_vct.py analyze --plies 9 --start 38 --end 46 --node-limit 4000 --out reports/archived-free-vct.json`
with a fresh output path. After exhaustive same-horizon VCF, try a selected
quiet attack followed by VCF against every legal defender reply. Preserve
all certificates and distinguish VCF-refuted, VCT-refuted, unrefuted and
budget_unknown. This restricted Free diagnostic does not prove safety or
cover quiet moves after a forcing prefix. Do not treat it as GUI grading.

## Mixed forcing-prefix VCT audit

Run `python scripts/audit_expert_mixed.py self-test`, then run
`python scripts/audit_expert_mixed.py analyze --plies 9 --start 26 --end 36 --work-limit 12000 --out reports/archived-free-mixed-early.json`
and repeat with `--start 38 --end 46 --out reports/archived-free-mixed-late.json`.
Use fresh output paths. Independent geometric certificates cover the
forcing prefix and every legal reply to the one quiet attack. Work
budget exhaustion is unknown; an unrefuted result is not a safety proof.
This is diagnostic evidence only, not production engine or GUI UAT.
