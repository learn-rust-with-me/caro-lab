# Feature Specification: V14.38 Phase 8 — Benchmark & Release Acceptance

Feature: 006-v14-38-benchmark-acceptance
Branch: dev/v14.38-rules-resource
Status: acceptance infrastructure pending verification; no release approval.

## Owner constraints
Continue existing branch; PR #3 stays closed; no new PR or merge.
No hard CPU quota. No restored automatic move ratings. Retain Expert II
PvE and deterministic legacy batch search. Do not change version or
publish until the owner authorizes an accepted release candidate.

## Requirements
- FR-001: Require exact-head Windows/Linux strict Rustfmt, locked
  check/test/Clippy, Cargo Audit and Gitleaks. Independent source
  diagnostics run even if strict verification fails; proposals never
  auto-push or turn an original failure into a pass.
- FR-002: Run extended synthetic and parallel regression, legacy and
  self-play benchmarks using the existing quality gate on both OSes.
  After strict and security success, run optimized Expert versus
  legacy position benchmark; validate six CSV rows, actual legal move
  assertions, depth <=13, total nodes <=200000, proof/tactical subset
  counts, table <=8 MiB and <=32768 entries. Record exact source and
  lock digest. Maximum settings are not attained depth or win rate.
- FR-003: Run isolated actual-engine UAT profiles (100,1), (100,2),
  (1000,2) on hosted Windows after strict verification and security.
  Reuse prior stress harness; preserve historical V14.37 review.
  Each profile must pass dataset audit and sampled soft RAM budget.
- FR-004: Upload evidence even on failure; aggregate hosted gate checks
  all required exact-head job results. Skips, cancellations and missing
  results are not success.
- FR-005: Build both optimized desktop binaries and test --version
  against committed Cargo.toml. Current 0.14.37 is pre-RC engineering
  identity, not an accepted V14.38 release. Later versioned RC must
  rerun package integrity verification and exact-source quality gates.
- FR-006: Manual 8 GiB target UAT covers measured RSS, throughput,
  responsiveness, shutdown/cancellation, checkpoint/recovery and copied
  legacy data. Hosted evidence is not real-device evidence. Optional
  10000-game endurance campaign consists of ten isolated 1000-game
  audited runs, not one uninterrupted 10000-game batch.
- FR-007: Record paired-color gameplay W/D/L and actual tactical
  regressions separately. Do not claim unbeaten play or improved win
  rate without measured match results.
- FR-008: No new dependencies, schema, CPU quotas, engine policy or
  permissions. No PR or release publication.

## Acceptance
SC-001: All required hosted gates pass on the exact current commit.
SC-002: Both OS benchmark artifacts, three audited stress profiles and
both optimized binary smoke checks pass.
SC-003: Device and gameplay evidence recorded, or explicitly waived by
owner (waived does not mean passed).
SC-004: Versioned RC acceptance and release authorized separately.

## Hosted acceptance convergence addendum

The exact baseline 4dc7679 passed all required hosted gates in run 48233719011. For manual UAT only, produce unsigned portable engineering packages after optimized benchmark/build, with source SHA, workflow run/attempt, canonical lock digest, executable SHA-256 and native --version/--print-data-dir smoke. Reuse the existing release_package.py format and pinned actions. Download both packages on a separate verification runner and validate every manifest file, architecture, build identity and independent build checksum without executing downloaded binaries. The new aggregate gate must require this verification. Artifact names explicitly say pre-rc; root version remains 0.14.37. No versioned RC, tag, GitHub Release, permission change or merge is authorized. Real 8 GiB UAT remains pending.

## Paired-color hosted strength diagnostic addendum

The pre-RC workflow 48244876920 is in progress on 9ec49f7; do not cancel it
or transfer its acceptance to a new SHA. To address the still-open strength
evidence task, add a small isolated configured-engine comparison: three
fixed legal four-ply nonterminal prefixes (Free, Blocked, Exact), Expert II
as each color, legacy level 3 as its opponent. Each side gets the same
12-second cooperative deadline, but the existing node/depth budgets differ.
At most 60 new plies per game, six games total; terminal win/loss, full-board
draw and capped unfinished must be distinct. No outcome threshold, no
engine policy change, no production dataset writes. Emit JSONL moves and
per-turn timing/Expert diagnostics; independently replay with the documented
rule semantics and verify pairing, bounds, counts and exact SHA/lock.
Run on Ubuntu after strict/security gates; keep the hosted package aggregate
independent of win/loss measurement. A successful diagnostic proves only
that the small campaign was executed and validated, not stronger play or Elo.
Actual human gameplay, other openings/rules, longer matches and 8 GiB UAT
remain open. No CPU quota or release changes.

## Tactical regression candidate extraction

After the six-game transcript has passed independent replay, analyze every
Expert turn using the same Free/Blocked/Exact rule geometry. Detect missed
immediate wins and avoidable next-turn opponent wins by enumerating all
legal empty-cell alternatives; for Blocked include defenses on the far
end of a run. Distinguish positions with no one-ply defense from actual
missed defenses. If a lost game has no witness at its last Expert turn,
retain that last position as loss context only. Save complete prefix,
board, side, selected move, exact acceptable move set when witnessed,
opponent immediate replies and deterministic position hash. Record attained
depth histogram, source SHA, lock digest, transcript and validation hashes
and analyzer source separately. This is an offline diagnostic, not
automatic UI move grading, a deep tactical proof, a production regression
gate, or a training/promotion policy. Renju/Swap2 are explicitly outside
the scope. A validated report is consistency evidence, not a signature.

Run eight Python self-tests and generate regression-candidates.json in
the existing matchup artifact after replay; never overwrite input or
existing analysis. Historical evidence may be analyzed with its explicit
source SHA and matching validation report. CI requires current-source
and lock agreement. No new dependencies, engine tuning, or game-data writes.

## Real-game witness regression requirement

After validating the archived matchup artifact, preserve the exact legal
53-ply Free loss as a Rust test fixture with source/run/artifact identity.
Verify the five-ply forcing refutation of historical move 99 with exhaustive
legal immediate-win/defense enumeration, check engine defense selection
under a one-node budget, exercise eight symmetries and both colors, and
verify positive bounded proof search and score/board rollback. A positive
refutation is not evidence that a safe root alternative exists. Do not
adjust engine behavior or claim additional games from transformed fixtures.

## Archived root alternative audit

Enumerate all legal Free-rule root moves in the archived loss, checking
bounded VCF positive proofs at odd horizons up to nine opponent plies.
Independently verify every certificate, including counterwins, forced
single replies and double winning squares. Bound memoization and search
nodes; fail on exhaustion. Archive full evidence and keep unrefuted
positions distinct from certified safety. No engine or live-data changes.

## Selective VCT extension

After same-horizon exhaustive Free VCF root enumeration, investigate one
quiet attack followed by VCF. Require complete legal defender coverage,
independent certificate verification, explicit counterwin rejection,
finite per-root budget and a distinct budget_unknown state. No safety
claim from negative results; no production engine policy or data changes.

## Mixed forcing-prefix VCT extension

Allow the single quiet attack after a forcing prefix, then require a
verified VCF continuation for every legal defense. Preserve horizon and
counterwin checks and exact AND coverage; bound shared work and caches.
Audit archived turns 26–46 at nine opponent plies in two intervals.
Do not infer safety from negative results or change the default engine.
