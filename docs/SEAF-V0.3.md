# SEAF v0.3.0 — bounded continuous self-learning

The experimental registry can now run a bounded session without manual commands between individual trials. No production bot is changed. Continue using a registry tied to its claimed source revision and clean checkout; create a fresh registry for a changed engine revision.

## Commands

```sh
cargo test --locked -p caro-engine --example seaf
cargo run --locked --release -p caro-engine --example seaf -- registry init seaf-registry $(git rev-parse HEAD)
cargo run --locked --release -p caro-engine --example seaf -- registry learn seaf-registry 100 1 1 2 4 48 120 3
cargo run --locked --release -p caro-engine --example seaf -- registry list seaf-registry
cargo run --locked --release -p caro-engine --example seaf -- registry learn seaf-registry 200 3 8 32 4 512 3600 3
```

Arguments: ROOT FIRST_SEED LEVEL TRAIN_PAIRS HOLDOUT_PAIRS MAX_ROUNDS MAX_GAMES MAX_SECONDS PATIENCE. All limits are explicit, with maxima 16 rounds, 4096 games and 86400 seconds. The game cost is conservative: two games per training opening for each candidate plus two per holdout opening. The default profile with 8 training and 32 holdout pairs reserves 128 games per started round; skipped seeds consume a round, not games. The scheduler stops at a passing review proposal, level-three holdout failure, lower-level screening candidate, accumulated no-training-improvement patience, budget exhaustion, or any failed/incomplete experiment. It never installs a profile.

Review a verified proposal using the existing registry approve command. A later session automatically starts from the latest approved experimental profile. Level-one or level-two runs can never produce an approval. Patience counts verified no-training-improvement runs at the same generation and level, including earlier sessions; it is a stopping heuristic, not a statistical guarantee. The scheduler does not yet adapt candidate weights beyond v0.1's bounded neighboring variants.

## Data

sessions/session-<20 digit first seed>/plan.json, events.jsonl, report.json contain the fixed schedule, budget, reserved charges, outcomes and stop reason. A session identifier is consumed even if stopped or interrupted. Use a new first seed for a new session. The registry runs retain reservations and full game evidence. Missing or malformed reservation records fail closed for new runs; inspect and restore from trusted backup instead of deleting evidence.

Registered opening pools must be disjoint by final four-ply board, up to rotation/reflection and order of same-color stones. The check includes all previous valid reservations, including incomplete and unused holdouts. A seed may be skipped due to a collision; no guarantee of enough remaining unique pools. A level-three registered experiment that reached holdout, or may have reached it due to incomplete/invalid evidence, blocks further level-three registered experiments of that generation. A previously verified experiment with no training improvement does not consume the holdout opportunity. Existing historical generations remain readable; new approvals reject overlapping pools. The holdout is not secret or statistically independent of the generator; use external assessment before production.

## Resource and recovery policy

Only one registry v0.3 command executes per registry at a time. A cooperative exclusive .seaf-v03.lock file is removed on normal exit; if the process crashes or is killed, the lock may remain. Before removing a stale lock manually, confirm no process is using this registry and inspect the partial evidence. Do not mix v0.2 and v0.3 commands concurrently. Existing registry file writers are trusted; this is not an authentication or tamper-proof boundary.

One game/search runs at a time. The learning controller passes the deadline to the search and checks again before scoring; a cancelled or late search cannot become a normal game result. The memory sampler uses existing Caro thresholds (2 GiB process RSS/working set or less than 1.5 GiB available memory), on Windows/Linux when sampling succeeds. Other platforms and failed samples have no measured memory guard. No hard OS quotas, CPU percentage cap, exact wall-clock termination, or directory fsync guarantee. Evidence scans, a blocking system call, tactical checks, or an engine section without deadline checks can exceed the requested time. Existing standalone and manual registry run commands are not time-budgeted; only learn uses the guard. Recovery is fail-closed, not automatic resume.

## Verification

v0.2 exact-head CI was running when this branch was prepared; verify both versions before merge. Tests cover policy, evidence, resource thresholds, canonicalization, seed reservations, single holdout opportunity and no-play budget exhaustion. No claim of stronger bot or completed level-three benchmark.
