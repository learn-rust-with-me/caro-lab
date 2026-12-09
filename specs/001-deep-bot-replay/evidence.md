# Spec 001 — CI repair and strength evidence

## Baseline failure
Push run 48216164181 (0bdfeaf) finished with Cargo Audit, Gitleaks and dependency resolution successful; both Windows and Linux verify jobs failed on E0425 because the History refactor removed the shared analytics stats declaration. Repair commit ddc6c8e restores the original declaration. New CI evidence is required.

## Acceptance protocol
- 50 paired openings, two games per opening, expert alternates X/O; four rules rotate deterministically and the seed/opening are recorded.
- Both engines receive the same best-effort wall-clock budget (150 ms in the CI tournament). Legacy uses its unchanged default profile and seed; expert uses the new 15-ply maximum and default node cap. The benchmark is not an 8-second full-strength tournament.
- Legal moves, terminal outcomes, actual elapsed time, completed selective depth and forcing proof length are recorded. Draw includes a full board or no legal moves. Illegal moves or a missing move with legal cells fail the benchmark.
- Score = (wins + 0.5 * draws) / 100. Target >=60%; report rather than fabricate or force a pass. The 8-second positional benchmark separately measures actual depth.
- Use release builds and committed Cargo.lock. Paired tests do not establish invincibility or a universal depth.
- Manual visual acceptance is outstanding; no Windows/Linux GUI screenshots or UAT asserted.

Local commands:
```sh
cargo test --locked -p caro-engine
cargo run --locked --release -p caro-engine --example expert_benchmark
cargo run --locked --release -p caro-engine --example expert_tournament -- 0 50 150 > tournament.csv
```

## Verified Phase 1 baseline (exact commit 2372326b95bc7847642af544523423a2f5faeaa6)

- [Workspace run 48217364155](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48217364155): cargo audit, Gitleaks, lockfile resolution, Linux and Windows verify successful. Both verify jobs reported BASELINE_ONLY; format check advisory failure. Strict source and GUI UAT were skipped, not passed.
- [Expert run 48217364128](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48217364128): tactical tests, five shards and aggregate successful. 8 core + 30 engine unit tests passed. No illegal/missing move failure.
- Aggregate: 100 games / 50 pairs, 72 wins, 28 losses, 0 draws, score 72.00%; mean completed selective depth 6.92 ply, max 15; max VCF proof 15 ply. Shared 150 ms budget; logged max turn 150 ms, zero recorded over-budget turns (millisecond resolution).
- 8-second position sample: opening p99, depth 14, 350000 nodes, 5216 ms; midgame p84 and forced-four p109, VCF 3 ply, 2 nodes each, elapsed 0 ms at integer-millisecond resolution.
- Strength artifact ID 16242893576, GitHub metadata digest sha256:810634eb7af17f1879f92ca07323c8d457811d1f3c2a1ff35075ae2718e7e141. Depth artifact ID 16244575310. Results transcribed from job logs; ZIP bytes not independently downloaded or hashed. These results apply only to the exact baseline commit, not future changes.

## Phase 2 observed results (9f13c84d3ccf71da33f4eb80aabe4aaeaaac2066)

- [Expert run 48218661194](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48218661194): all 200 games completed; tactical 8 core + 34 engine tests passed. Strict source job failed rustfmt and Clippy (expert visit 8 arguments); overall expert workflow is not green.
- VCT vs legacy: 77/23/0, 77% score; Renju 91.67%, Exact 75%, Blocked 73.08%, Free 69.23%. Mean completed selective depth 6.99, max 15, max VCF proof 15, VCT proofs 2 turns, max 5 ply.
- VCT vs VCF-only: 49/51/0, 49% score; target >=50% NOT MET. Free 46.15%, other rules 50%. Mean completed depth 7.63, max 15, max VCF 15, VCT proof turns 3, max 5. Both matches had logged max 150ms and zero integer-ms overruns. No demonstrated improvement vs VCF-only; 77 vs 72 across separate runs is not causal evidence.
- Interactive sample: opening depth 14, 350000 nodes, 5152ms; double-three position 112, VCT 5 ply, 222 nodes, 2ms. Both other positions VCF 3 ply.
- Workspace run 48218661024: security/resolve/Linux successful; Windows still in progress at time of inspection. Baseline mode only; strict source separate.
- Applied exact-head CI rustfmt/Clippy patch with verified context in six Rust files; fixed remaining Clippy argument-count error by grouping depth and ply. Revalidation required on new commit.

## Phase 2 optimization experiment

- Filter double-three candidates before sorting; preserve original ordering for root candidates. Skip irrelevant fork candidates before legality checks; witness order has no bearing on proof validity.
- Replace per-defender-reply cache rebuild with local counter scan for Free/Exact only. The no-existing-counter precondition is checked before reply enumeration. Any new win must include the new defender stone in a five-cell window. Rule verification still mandatory; all legal replies still checked. Compare local scan to full scan on seeded boards and edge/gap fixtures. No assumption of performance or strength gains until rerun.
- Keep budget and fallback, no new rule support or PNS claim. VCT remains experimental until ablation shows no regression. Repeat 200 games and strict CI.
