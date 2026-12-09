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
