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
