# SEAF — Self-Evolving Application Framework v0.1.0

Experimental offline vertical slice for Caro Lab. The engine currently in production is unchanged. SEAF automatically proposes bounded evaluation-weight variants, runs paired matches, selects the best training challenger, and evaluates it once on separate holdout openings. It writes evidence for an operator, not a new executable or installed profile.

## Run (from the repository root)

Use a clean checkout. The source revision in the evidence is supplied by the operator, not cryptographically verified. Ensure the parent directory exists. Each run directory must be new. The examples work in Bash and PowerShell (Git and Cargo available).

```sh
cargo test --locked -p caro-engine --example seaf
cargo run --locked --release -p caro-engine --example seaf -- seaf-smoke $(git rev-parse HEAD) 42 1 1 2
cargo run --locked --release -p caro-engine --example seaf -- seaf-screen $(git rev-parse HEAD) 43 2 4 16
cargo run --locked --release -p caro-engine --example seaf -- seaf-level3 $(git rev-parse HEAD) 44 3 8 32
```

Arguments: RUN_DIR SOURCE_SHA SEED LEVEL TRAIN_PAIRS HOLDOUT_PAIRS [ATTACK DEFENSE]. Default champion 100/100, accepted weight range 50..200, level 1..3, training 1..64 pairs, holdout 1..128 pairs. Every pair plays two games, swapping candidate color. Maximum 4 candidates. Level 3 may be expensive; no time estimate or strength promise. Cancel via Ctrl+C; a cancelled/failed directory is retained as incomplete, never resumed or overwritten. Select a new directory to retry. Free rule only (15x15); no Renju or Swap2 validation.

## Evidence
- manifest.json: run configuration, supplied commit SHA, policy, champion, variants, predeclared training and holdout openings.
- pairs.jsonl: one flushed and synced event for each completed pair, both move histories, outcomes and timings. Partial tail after a crash is possible.
- report.json: final selection, training metrics, holdout metrics, reasons and decision. Treat missing or malformed final report as incomplete. Keep outputs private if using future private datasets. The directory is not cryptographically sealed.
- eligible_for_human_review is not promotion. retain_champion means no approved candidate. Low-level runs can never pass the level-3 gate.

## Evaluation
The candidate scores 1 for a win, 0.5 for a draw and 0 for a loss. Each pair shares an opening and per-ply seed, with colors swapped. Training selects a single best challenger; ties use fixed candidate order. If none beats 50% training score, holdout is not used. The holdout pool is disjoint under rotations/reflections of the ordered opening. Gate: level 3, 32 or more complete holdout pairs, score >= 55%, one-sided paired sign-tail <= 0.05, and immediate-win/block checks for both profiles. The tail statistic is descriptive screening, not a formal guarantee of independent population sampling. Repeated runs or choosing favorable seeds can overfit. No Elo or stronger-bot claim without a larger independent test and external baseline. Latency is logged but not yet a promotion gate.

## Next milestones
1. Persistent experiment registry with independently controlled holdout datasets, complete replay verification and resource/latency gates.
2. Reusable SEAF crate and a second application adapter; supervised generation of algorithm challengers on isolated branches.
3. Agent provider integration, Spec Kit workflow, restricted sandbox, read-only evaluator, security gates, human-approved signed release and rollback.
4. Optional Iced dashboard to inspect experiments and approve profile changes under policy.

Current implementation is a candidate for CI verification; no production upgrade or automatic merge.
