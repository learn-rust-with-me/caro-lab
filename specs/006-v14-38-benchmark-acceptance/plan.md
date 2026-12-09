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

## Hosted matchup diagnostic

Add caro-engine/examples/expert_matchup.rs using existing engine APIs and
serde_json. Fixed prefixes are shared by each color pair. Check every move
through legal_for, stop at the first real win or full board, classify a
60-new-ply cap as unfinished. Use a 12-second cooperative deadline on
both sides, retaining their different node budgets. Report each completed
game and summary as JSONL. Add four Rust harness tests; an independent
Python standard-library validator replays Free/Blocked/Exact geometry,
checks turn/fixture identity, counts and table/node bounds, and writes a
source/lock-bound summary. Four validator unit tests cover replay,
duplicates, blocked ends/edge and overline. Hosted CI runs the six-game
diagnostic separately from package acceptance, with a finite job timeout.
Do not require a winning score, modify search budgets, or claim actual
results until the logs exist.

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

## Real-game regression

Download and verify the matchup artifact SHA-256, match transcript and
summary digests, locate the last forced defense and reconstruct the preceding
VCF chain. Store the exact prefix/full transcript in a test-only fixture.
Use direct win/legal_for as an exhaustive geometric oracle and compare the
production threat and reply sets; test legal fallback and a bounded proof
with rollback. Test all eight symmetries and color reversal under Free.
Run strict workspace all-target tests in existing CI. Do not change engine
policy before validating the regression and investigating root alternatives.

## Root audit implementation

Use five-window bitboard enumeration and independent directional certificate
validation. Replay historical fixture, test horizon/counterwins/node caps
and exact root counts, then run bounded full audit and retain JSON evidence
in existing hosted matchup artifact. Investigate proactive VCT and quiet
alternatives before any Expert policy change.

## Selective VCT implementation

Reuse the VCF auditor and independent geometric oracle. Select quiet
attacks using two-own-stone five-cell windows. Check each legal defender
reply with a bounded VCF search; independently validate the complete AND
certificate. Test crossing threes, missing/duplicate replies, counterwins,
horizon and budget exhaustion. Run five archived late positions with a
4000-node per-root cap and save exact report in matchup CI.

## Mixed forcing-prefix implementation

Reuse the independent VCF and quiet AND verifiers. Retain one quiet
allowance during forcing recursion, consume it on a complete AND node,
and use VCF-only descendants. Share a finite per-root work budget and
clear caches at root exit. Test a forcing-prefix then quiet witness,
invalid forced/AND replies, counterwins, horizon and budget exhaustion.
Retain two archived reports in matchup CI; measure proactive ordering
as a separate Rust experiment rather than automatically promoting policy.
