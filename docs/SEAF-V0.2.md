# SEAF v0.2.0 — persistent experiment memory

The v0.1 standalone CLI remains unchanged. This release adds a local experiment registry and audited experimental profile generations; the live Caro engine is unchanged.

## Usage (Bash; PowerShell also supports $(git rev-parse HEAD))
Run from a clean checkout with Cargo and Git:
```sh
cargo test --locked -p caro-engine --example seaf
cargo run --locked --release -p caro-engine --example seaf -- registry init seaf-registry $(git rev-parse HEAD)
cargo run --locked --release -p caro-engine --example seaf -- registry run seaf-registry 42 1 1 2
cargo run --locked --release -p caro-engine --example seaf -- registry list seaf-registry
cargo run --locked --release -p caro-engine --example seaf -- registry run seaf-registry 44 3 8 32
```
Only after independently reviewing a successful level-three report and recorded games:
```sh
cargo run --locked --release -p caro-engine --example seaf -- registry approve seaf-registry 44 "operator"
cargo run --locked --release -p caro-engine --example seaf -- registry list seaf-registry
```
Approval can fail: it requires the current generation, verified report, passing policy, and an unused next generation record. Approval changes the experimental registry champion only; the application uses its original production profile. A subsequent registered run uses the approved experimental weights. New source revision requires a new registry; the revision is an operator claim, not binary attestation.

## Layout
- registry.json: schema, source revision, initial champion and scope
- runs/seed-<20 digits>/reservation.json: generation, seed, level, budgets, profile
- runs/seed-<20 digits>/evidence/{manifest.json,pairs.jsonl,report.json}: raw evidence
- generations/000001.json, ...: experimental approval lineage

A new directory and exclusive file creation prevent ordinary overwrites; seed reuse is rejected even if a process crashes. Do not edit records to force approval. Incomplete runs are retained and require a fresh seed. A partial generation record fails closed and requires manual investigation from a backup. Keep the registry private and back it up while idle. No automatic crash resume or directory fsync guarantee.

## Verification and limitations
The audit recomputes expected openings, candidate order, color assignment, paired scores, holdout selection and gate decision. Each game is replayed to ensure legal moves, correct winner, no post-win moves and full-board draws. It compares reconstructed results to the stored report. This verifies consistency, not that moves came from the claimed binary. The audit does not re-run all searches or use cryptographic signatures. Local file writers can fabricate consistent evidence. Reviewer labels are not authentication. The registry does not yet prevent cross-run overlap or seed selection bias. Use separate independently controlled holdouts, external opponents, tactical regressions and latency checks before production consideration. All results are experimental; no automatic deployment.

## Validation status
v0.1.0 commit e030f1e: push run 48217018238 and PR run 48217062160 succeeded. v0.2.0 source and new tests require exact-head CI. No level-three strength improvement or production promotion claimed.
