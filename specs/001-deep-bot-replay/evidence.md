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

## Phase 2.2 observed results (3c752681960f9f678b92b78215f2ae031fb3892c)

- [Workspace run 48219401487](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48219401487): both OS baseline verify, dependency resolution, Cargo Audit and Gitleaks successful; strict source separate, manual GUI UAT not performed.
- [Expert run 48219401542](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48219401542): tactical 8 core + 35 engine tests passed, including local-counter differential scan. Both 100-game aggregates completed. Strict source failed one rustfmt hunk in threat.rs and Clippy needless_range_loop in history_replay.rs.
- VCT vs legacy: 66 wins / 34 losses / 0 draws, score 66%; Renju 83.33%, Exact 70.83%, Blocked 50%, Free 61.54%. Mean completed depth 6.95, maximum 15; VCF proof max 15, VCT proof turns 0. Logged max 150ms, no integer-ms overrun.
- VCT vs VCF-only: 48 wins / 48 losses / 4 draws, score 50%. Mean completed depth 7.95, max 15; VCF proof max 15, VCT proof max 5 (2 turns). Logged max 153ms, 27 integer-ms overruns. Rule scores: Renju/Exact 50%, Blocked 46.15%, Free 53.85%.
- Interactive sample: opening 14 ply, 350000 nodes, 5270ms; double-three 5-ply proof, 222 nodes, 0ms at integer-ms resolution. No basis to claim overall strength superiority or strict acceptance.

## Phase 2.3 bounded cache and reproducibility

- Repair the remaining exact CI formatting and loop diagnostic, no lint suppression. Cache update examines five-cell windows within radius four; longer-distance contiguous-run influence retained only across uniform occupied bridges. Verify against full recomputation on all rules, seeded boards and explicit long-run fixtures. No claim of speedup before measurement.
- Node-only VCT/VCF uses shared 8000-node caps, no wall deadline (test mode), deterministic proof budget. 100 additional paired games plus replay-repeat checks on five pairs. Keep 200 wall-clock games unchanged in scope, record microsecond maximum latency and precise deadline overruns; traces included for loss analysis. Node counts are algorithm accounting units, not equal CPU work. The 150ms mode remains best-effort; interactive 8s cap unchanged.
- Experimental VCT promotion requires evidence; PNS remains deferred. Current PvE API unchanged. No new dependencies or storage schema changes. Exact-head strict and benchmark rerun required.

## Phase 2.3 observed results (52586bf409877b18ef0840a42a661c30a2903895)

- [Expert CI 48220901193](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48220901193): 8 core + 37 engine tests passed (including four-rule cache differential and repeatability tests). All 15 tournament shards and three aggregates passed, including five repeat-pair comparisons. Strict Clippy passed on original source; rustfmt failed four hunks in three files. The overall workflow failed strict source; no claim of full green CI.
- Legacy, 150ms: 74W/26L/0D, score 74%; Renju 91.67%, Exact 62.50%, Blocked 65.38%, Free 76.92%. Mean completed depth 7.06, max 15; max VCF 15, VCT 5 (4 proof turns). Maximum turn 151218us, 1223 precise deadline overruns.
- VCF-only, 150ms: 49W/49L/2D, score 50%; Renju 50%, Exact 54.17%, Blocked 50%, Free 46.15%. Mean completed depth 8.22, max 15; max VCF 15, VCT 5 (1 turn). Maximum turn 153721us, 3275 precise deadline overruns.
- VCF-only, 8000 nodes: 49W/49L/2D, score 50%; 50% on each rule. Mean completed depth 7.07, max 15; max VCF 15, VCT 5 (4 turns). Maximum turn 148169us, no wall deadline. Repeat comparisons passed. Equal node caps are not equal CPU work. Results show parity, not VCT superiority.
- 8-second opening sample: position 99, depth 14, 350000 nodes, 3886ms (26.3% below previous 5270ms observation, different runners). Double-three proof 5 ply, 222 nodes, 0ms at integer-ms resolution; two other fixtures VCF 3 ply.
- [Workspace CI 48220901165](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48220901165): Linux baseline, security and resolution passed; Windows in progress at inspection. Manual GUI UAT not done.
- Applied the four exact rustfmt hunks in three files from original-head CI; current-head validation required. Do not attribute observed strength changes solely to cache optimization.

## Next decision
Keep existing interactive expert path unchanged. VCT is not established as stronger. Begin a separate, opt-in bounded proof-number search experiment rather than stacking unverified changes on the production search path. Strict source and GUI UAT remain release gates.

## Phase 3.0 observed tactical results (f0d9c517dbf2dafd4e89a249096a07d393d134b5)

- [Expert CI 48221889165](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48221889165): tactical job passed, 8 core + 43 engine tests, including all six PNS tests. Free open-three proof 3 ply, 13 nodes/2 expansions, 198us; Exact 197us. Free double-three proof 5 ply, 5197 nodes/445 expansions, 29273us; Exact 28022us. Quiet fixtures Unknown, 8185 nodes, 556773/551821us. Search results are not independent certificates yet. Workspace and remaining expert jobs were in progress at inspection.
- Existing engine opening sample 14 ply, 350000 nodes, 5013ms. No new strength conclusion.

## Phase 3.1 certificate experiment

- Export only the proved attacker strategy. Replay from the original board with caro-core legality and win checks only. Enumerate every legal defense; omitted replies must demonstrably allow an immediate legal win. No dependence on cache, heuristic ranking or proof-number arithmetic. Validate unique reply cells, nonterminal initial board, terminal win, maximum ply, work cap and cancellation/deadline.
- Positive PNS results are now conditional on a successful replay with matching depth and root move; otherwise return Unknown and no certificate. Default verification budget 1,000,000 checks, absolute 2,000,000; shares search deadline, separate from PNS node cap. Both proof and verifier remain Free/Exact only and outside gameplay. New tests include actual five-ply certificate replay and mutated omitted reply, manual certificate and malformed/counter-win/duplicate/exhaustion cases. CI diagnostics record certificate status and checks.
- New code not yet validated; strict source, all regression benchmarks and GUI UAT remain required.

## Phase 3.0 strict quality follow-up

- Original strict source job 148023988928: Clippy exit 0, rustfmt exit 1; proposed patch had two formatting-only hunks in proof.rs. Both exact hunks applied to the descendant with matching source context. Also compacted the new verifier legality call; current-head rustfmt and Clippy remain to be checked.
- Prior 300-game regression had not finished when the certificate commit was pushed; several jobs were cancelled by concurrency. Do not reuse prior partial jobs as completed evidence. The current workflow will re-run the full regression.

## Phase 3.1 observed certificate results (f751c646f50f132c57aed9b42cf6b06e3a1881d1)

- [Expert CI 48222312752](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48222312752): 8 core + 48 engine tests passed, including all 11 PNS/certificate tests. Free/Exact open-three certified at 3 ply, 13 nodes, 670 verification checks, 212/334us; double-three certified at 5 ply, 5197 nodes, 144523 checks, 36948/36554us; quiet Unknown, 8185 nodes, 574715/552411us. Expert opening sample depth 14, 350000 nodes, 4828ms. Strict Clippy exit 0; rustfmt exit 1, one formatting-only hunk in certificate.rs. Applied exact hunk.
- All 300 regression games and five repeat-pair checks completed. Legacy 72W/28L/0D (72%); VCF wall 50W/50L/0D (50%); VCF 8000 nodes 49W/49L/2D (50%). Node-only result matches Phase 2.3. Wall max/overruns: legacy 151037us/1220, VCF 150936us/2313. No new comparative strength conclusion.
- [Workspace CI 48222312523](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48222312523): resolution, security and Linux verify passed; Windows still in progress at inspection. No manual GUI UAT.

## Phase 3.2 opt-in PNS experiment

- Preserve default Expert and VCF-only API; explicit choose_with_pns and CARO_EXPERT_PNS=1 opt-in only in the existing interactive level-3 path (no self-play, no unfinished Swap2 opening).
- Existing VCF/VCT first; if no proof, complete two alpha-beta iterations before one gated PNS attempt. Free/Exact and depth >=5, tactical candidate required. Cap PNS allocations at 8192 and one fifth of remaining shared node allowance; charge allocations against overall node cap. Time-limited calls reserve at most one eighth of remaining deadline or 250ms, whichever is lower; skip below 2ms. Separate bounded certificate check counter. Node-only mode has no clock deadline. Preserve completed fallback if Unknown; only accept legal independently certified move.
- Retain 300 regression games; add 100 paired PNS-vs-Expert games at shared 300ms and 100 at shared 40000 nodes, Free/Exact only, repeat five node-only pairs. New PNS metrics separate from VCF/VCT/selective depth. Strength promotion requires observed evidence and strict source; experiment remains off by default.
