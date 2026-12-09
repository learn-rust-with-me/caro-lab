# V14.38 — Rules Engine & Resource Management

Base: merged V14.37 `cf6b80969503a7549d32642b32ed496b258a8c7b`.
[Master baseline CI](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48103708088)
passed all five applicable jobs; the previous exact-tree release acceptance
passed fourteen jobs. Official V14.37 tag/release remains pending.

## Phase 1 — rules contract

- `Rule::stable_id()` preserves the four persisted identifiers; legacy display
  labels remain supported.
- `classify_move` reports typed placement and experimental Renju forbidden
  reasons; `legal` and `legal_for` retain their existing boolean semantics.
- `Rule::wins_with_run` is the single geometric win predicate for board
  adjudication and engine scoring. It does not validate turn order, game
  termination, or Renju forbidden-move legality by itself.
- Preserve exact-five priority, existing blocked-end convention (only enemy
  stones block both ends; an edge is not an enemy), and asymmetric Renju
  overline handling. No migration or reinterpretation of old match records.
- Eight integration tests cover legacy identifiers, placement rejection,
  blocked/edge/overline rules, Renju reason priority and symmetry, and the
  frozen geometric predicate across all run lengths, colors and block states.
- Strict locked Windows/Linux gates on this development branch and its PRs:
  formatting, workspace check/test and warning-free Clippy, plus existing
  dependency audit and Gitleaks. No additional token permissions.

## Phase 1 — acceptance evidence

Exact head `c8a27b56d8658c58a76d6610833b6de2e8327992`:
[push CI 48106446380](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48106446380)
and [PR CI 48106464246](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48106464246)
both completed successfully. Five applicable jobs passed per run, six
conditional release/UAT jobs skipped per run. Both strict Windows/Linux
verification jobs passed on each run. This is Phase 1 evidence only.

## Phase 2 — rules edge-case suite

`crates/caro-core/tests/rules_edge_cases.rs` adds ten integration tests:

- Opponent-blocked false three with an unblocked positive control.
- Board-edge false three and broken double-three.
- Recursive three extension rejected by overline.
- False four whose only completion makes six.
- Open four counted once despite two winning ends.
- Genuine crossing and same-direction double-four.
- Overline rejection and crossing exact-five priority.
- Swap2 phase/ply matrix, invalid phases/colors, and both color choices
  on direct and extra-pair paths.

Fixtures use zero-based (x, y) coordinates on the 15x15 board. They are
hand-labelled static positions, not complete games or a tournament corpus.
Every tested Renju placement checks typed legality, boolean API parity,
board immutability and unrestricted white placement. Swap2 fixtures test
the current helper contract, not the complete interactive opening flow.

No runtime rule changes, version bump, dependency or schema change.
The ten new tests plus eight Phase 1 integration tests must pass both
strict platform gates. Do not weaken a fixture to conceal a defect:
investigate and document any failure before changing implementation or
expected outcomes. Renju remains experimental; independent RIF conformance
and complete Swap2 integration remain open.

## Next phases

3. Cooperative CPU throttling and telemetry.
4. Adaptive worker pool with bounded concurrency.
5. Explicit engine memory budget, measured rather than claimed.
6. Memory-pressure recovery with retained checkpoints.
7. Graceful shutdown and search cancellation.
8. Cross-platform benchmark, 8 GiB target acceptance and release review.

## Validation

    cargo test --locked -p caro-core
    cargo test --locked -p caro-core --test rules_edge_cases
    cargo test --locked -p caro-engine
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings

Status: Phase 1 CI passed; Phase 2 implementation submitted for CI. No local Rust toolchain
available in the authoring environment. Renju is still experimental, not
certified RIF compliance. Root version remains 0.14.37 until V14.38 acceptance;
no dependency, schema, engine version or lockfile changes. Resource management
phases are not implemented by this commit. Do not merge or release V14.38
before acceptance.

## UI change — plain move journal (owner request)

Remove automatic live move evaluation from the arena and replay journal.
The journal retains move count, number, side, coordinate, latest visible
move highlight and replay controls. Remove the automatic evaluation worker,
messages, state, heuristic chart, live rating badges and recommendation
arrows; the separate user-initiated tactical/deep review pages and their
explicit replay overlays remain available. Bot search, manual hints, heatmap,
Elo, session checkpoints, match history and self-play datasets are unchanged.
No persisted data deletion, new dependency or schema change.

The Phase 2 test fixtures first failed strict CI at rustfmt only
([push 48207284592](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48207284592)).
An independent style-only commit applies the exact reported correction;
this UI change is a separate commit. Revalidate the combined head with both
strict platform jobs. Interactive desktop UI verification remains pending.

## Interactive Expert upgrade — owner feedback

The previous level 3 search used up to five plies (root plus four),
12 root candidates, six inner candidates, and a 30,000-node limit.
The new interactive PvE level 3 path targets up to nine completed plies,
20 quiet root candidates, 12 quiet inner candidates, a 100,000-node cap,
and a cooperative six-second per-move deadline (shortened when the
player's clock is nearly exhausted). A 32,768-entry collision-verified
transposition table remains bounded. Alpha-beta uses previous-iteration
best-first ordering and a shared root alpha. Gap-aware five-cell windows
supplement contiguous scoring; immediate wins and all verified replies
to immediate threats bypass ordinary width limits. Up to six additional
selective tactical plies extend forcing continuations. Deadline/node
exhaustion preserves the last completed result or legal defensive fallback.
Reset/undo/epoch changes cancel stale interactive expert searches.

The existing batch and watched self-play engine and its checkpoint version
remain unchanged; normal Swap2 placement search is upgraded after color
assignment. No automatic move ratings are restored. The new expert path
does not constitute an exhaustive VCF/VCT proof or an unbeatable solver.
Selective search and cooperative deadlines can still miss wins; actual
completed depth, time and playing strength are machine/position dependent.

Five Rust regression tests cover gap-aware cache updates, open-four fork,
Blocked-rule compound defense, Renju overline legality and cancellation/node
limits. Run `cargo test --locked -p caro-engine expert::tests` and compare
the legacy engine with `cargo run --locked -p caro-engine --example expert_benchmark --release`.
CI and real-device gameplay acceptance remain pending; no win-rate claim.

## Expert II — selective tactical proof search

The preceding Expert commit e169b55 failed both strict workflows at
rustfmt (three formatting differences in expert.rs). This commit applies
those corrections and upgrades the interactive PvE path.

- Up to 13 main plies, 24 quiet root candidates, 12 inner candidates,
  200,000 total nodes, eight extra selective tactical plies, and a
  12-second cooperative clock-aware deadline.
- Principal Variation Search (PVS): first child full window, later
  null-window probes with full-window re-search when necessary.
- VCF AND/OR search up to 17 plies: all legal evasions of immediate
  threats checked; defender counterwins invalidate a proof.
- Restricted VCT up to nine plies: at most one non-four transition,
  every legal defender reply checked at that transition.
- Opponent VCF screening removes positively refuted candidates only
  if another candidate remains unrefuted. Unknown is not safe.
- Proof stage limited to 16,000 nodes, one eighth of total nodes,
  and one third of available time (at most three seconds with deadline).

Five new proof tests cover a VCF chain, VCT crossing threes, counterwin,
Renju forbidden attacks, and cancelled/exhausted proof rollback.
Benchmark CSV adds proof nodes, positive proof flag and refuted moves.
The legacy batch engine, persisted history and no-live-rating UI remain
unchanged. CI and comparative playing strength are pending; not a full
VCF/VCT solver or an unbeatable engine. Opening book improvement,
full proof-number search and self-learning remain future work.

## Phase 3 — cooperative CPU throttling and telemetry (Spec Kit)

PR #3 was closed without merge at the owner's request. Continue on
`dev/v14.38-rules-resource` without a new PR. Existing work is retained.
Phase 2 and journal changes passed push 48208846903 and PR 48208853207.
Expert II failed two workflows at four Rustfmt differences; those exact
corrections are in a separate commit. Compile/test acceptance is pending.

The Spec Kit-compatible feature artifacts are under
[`specs/001-v14-38-cpu-throttling`](../specs/001-v14-38-cpu-throttling/spec.md),
with a constitution in `.specify/memory/constitution.md`. The Specify CLI
is unavailable here; artifacts were manually authored from its SDD workflow.

Phase 3 adds cooperative yielding before each fresh sequential or parallel
headless Self-play search. Hysteresis enters at process >=50% or system
>=85%, exits at process <=40% and system <=75%. CPU samples are normalized
to total logical CPU capacity. Missing/invalid sampling means no wait.
Requested waits are at most 200 ms, in 25 ms slices with cancellation
checks. The dashboard shows wait events and summed worker-wait milliseconds
per batch. Search timing excludes waits. No sleep during cached replay,
no timing-based cutoff inside batch search, no changes to engine choices,
dependencies, persisted formats or PvE.

Six deterministic policy/telemetry tests and a completed-checkpoint
assertion were added. Phase 3 is source-complete, not accepted by CI or
8 GiB measurements. This is not an OS quota and may not meaningfully
lower CPU during a long search. Phase 4 remains gated on verification.

## Phase 4 — adaptive worker admission

Owner instruction: skip hard CPU quota and proceed with later roadmap
steps. No new CPU limit or CPU-driven admission is introduced. Existing
cooperative yield and telemetry remain. Previous Phase 3 run 48224435085
failed at three Rustfmt differences (Expert proof imports, parallel test,
throttle predicate); all three are corrected separately. Source work on
Phase 4 proceeds by owner instruction, without waiving CI acceptance.

See [Phase 4 spec](../specs/002-v14-38-adaptive-worker-pool/spec.md).
The existing fixed one/two-thread pool now has RAM-based admission:
start at one; sample no more than every 500 ms; reduce at RSS >=1536 MiB
or available <2048 MiB (also reduce when sampling is unavailable).
Restore the configured maximum after three consecutive samples at
RSS <=1280 MiB and available >=2560 MiB. Drain in-flight work without
preemption; bound pending plus in-flight to twice configured capacity.
The existing memory-pressure guard still stops the batch safely at its
existing thresholds. GUI exposes requested/capped/admitted workers,
parallel in-flight/buffered games and down/up transitions. Five tests
cover admission, telemetry and simulated out-of-order dispatch.

No engine, journal, dependency or lockfile change. Phase 3 and Phase 4
acceptance require combined exact-head strict CI. Real target-device
measurements remain deferred. Phase 5 (engine memory budget) is next;
no new PR, merge, or release.

## Phase 5 — bounded engine table memory

See [Phase 5 spec](../specs/003-v14-38-engine-memory-budget/spec.md).
The previous Phase 4 run 48225404561 passed audit, resolve and secret scan,
but stopped at one Rustfmt difference before compiling. Corrected that
formatting in its own commit. Continue source work without waiving gates.

Replace the growing legacy and Expert transposition HashMaps with a
root-local bounded table. A valid board uses 450 packed bits (eight u64
words); every lookup checks the exact key, complete packed board and side.
Store at most 32,768 distinct keys in a power-of-two slot array, with at
most 50% occupancy. Allocate once using fallible reservation; actual
Vec capacity times slot size must be <=8 MiB per table. Smaller visit
budgets use smaller arrays. Freeze both insertion and replacement when
the logical cap is reached, as in the original map. No eviction or
search-limit changes. Under successful allocation, logical cache behavior
is intended to preserve the legacy deterministic search; CI and actual
comparative runs are required to confirm this.

On reservation failure legacy returns no move so the batch caller stops
without substituting a different search result. Expert may continue with
an empty table and keeps its existing bounded search/defensive fallback.
This is not a process-wide OOM guarantee: OS overcommit, allocator
metadata, stack, vectors, Renju memoization, GUI and storage are excluded.
Two batch search tables have at most 16 MiB slot payload in aggregate.
VCF/VCT keeps its existing recursion and node limits without adding a
persistent proof cache. Expert benchmark reports table_allocated,
table_bytes and table_entries (zero/false when skipped or unavailable).

Five deterministic codec, collision, saturation, reference-map and
budget tests added. No CPU quota, dependency, persisted schema or
engine-version change. Phase 5 source complete; CI, strength regression
and measured 8 GiB device performance still open. Phase 6 is next.

## Phase 6 — bounded memory pressure recovery

See [Phase 6 spec](../specs/004-v14-38-memory-pressure-recovery/spec.md).
Previous Phase 5 run 48226511176 passed security and resolution gates
but stopped at one Rustfmt difference; the exact correction is separate.

The GUI headless batch now opts into a bounded recovery wrapper.
The existing memory guard returns a typed pressure error, with unchanged
RSS >=2048 MiB or available <1536 MiB thresholds. Only that error is
automatically retried. A full attempt returns first: existing Pool drop
sets stop, joins workers and drops buffered results; local search and
projection resources are dropped before waiting. The caller retains the
existing exclusive data lock. No promise of immediate physical RSS drop.

Recovery requires three consecutive samples at RSS <=1536 MiB and
available >=2048 MiB. Unknown or intermediate samples reset the streak.
Up to 60 samples per episode, roughly one second apart, at most two
episodes per invocation; 100 ms cancellable sleep slices. The actual wait
depends on OS scheduling. After recovery, reopen the existing journal
or retry the original fresh request if no header was created. Never
adopt a preexisting batch on a new request. Run identity, seed, durable
prefixes, worker checkpoints and journal validation remain authoritative.
If RAM does not recover, stop with the active checkpoint retained for
manual Resume (or start again if none exists). Cancellation during a
history scan is a pause; unrelated errors are not retried.

Dashboard reports waiting/retrying/paused state, episode count, retries
and measured wait milliseconds. Eight tests cover injected memory,
bounded waits, cancellation, retry selection/cap, unrelated errors and
a temporary durable journal replay with dataset audit. The replay test
injects a guard error, not an actual OS OOM. Existing low-level and CLI
behavior, engine strengths, schemas and dependencies remain unchanged.
Phase 6 is source-complete, not accepted by strict CI or real-device
measurement. Phase 7 (graceful shutdown/cancellation) is next.

## Phase 7 — graceful shutdown and search cancellation

See [Phase 7 spec](../specs/005-v14-38-graceful-shutdown/spec.md).
Phase 6 run 48227419383 passed resolution/security but stopped at four
Rustfmt differences; corrected exactly in a separate commit.

Disable Iced 0.13 automatic close and intercept window close requests.
On first request freeze clock, suppress ordinary updates, cancel bot,
batch and deep review, and disable automatic watched games. RAII tickets
cover all five GUI async work producers: bot (including watch delay),
batch, history snapshot, deep review and cloud coach. Actual blocking
closures own their tickets until exit/unwind. Closing waits for all
tickets, even stale jobs whose results are no longer applicable. This
does not attempt to force-stop blocking history or OS calls. The cloud
coach retains its existing network timeout.

After drain, persist pending history, current session/clock and changed
preferences using existing recovery-safe storage. Save failure blocks
exit and retries after five seconds. The shutdown view shows outstanding
work and failure status. Successful exit explicitly closes the window;
main retains the project lock through the GUI runtime and returns
normally. Fatal runtime error/OS kill remains outside this guarantee.

All bot difficulty levels and watched search now use cooperative
SearchControl; stop/undo/reset signal cancellation. Legacy search
returns no move when cancelled, but retains deadline-only fallback.
No changes to search strength settings, rule semantics, batch seed,
dependency or persistent schema. Four new lifecycle tests, plus existing
engine cancellation tests, require strict CI. Desktop shutdown tests,
actual cancel latency and benchmark remain Phase 8 acceptance. No CPU
quota, new PR, master merge or release.

## Phase 8 — benchmark and release acceptance infrastructure

See [Phase 8 spec](../specs/006-v14-38-benchmark-acceptance/spec.md).
Phase 7 run 48230702121 passed resolve and security checks but failed
at two Rustfmt differences before compilation. The current branch
already contained the exact corrections in 62d21ec (verified).
No previous failed or cancelled run is treated as acceptance.

Enable extended strict Windows/Linux gates and independent strict-source
diagnostics on the V14.38 branch. Add dependent optimized Expert/legacy
position benchmarks and desktop build/--version smoke on both OSes.
The validator checks all six measured CSV rows, node/depth/table bounds,
and records source and lock SHA-256 identity. Three hosted Windows
actual-engine profiles (100/1, 100/2, 1000/2) use the existing isolated
stress harness with dataset audit and sampled memory validation.
A final hosted gate requires success of all seven prerequisite job
groups; missing, skipped or cancelled groups are not success.
No workflow write permissions or automatic code fixes/pushes added.

See [manual device protocol](V14-38-ACCEPTANCE.md) for actual 8 GiB GUI,
recovery, cancellation, paired-color gameplay and optional 10000-game
endurance measurements. Endurance means ten separate audited 1000-game
runs, not a single continuous batch. No actual win rate, RAM reduction,
or target-device result claimed yet. Desktop builds retain current
0.14.37 pre-RC identity. Versioned RC, package verification and release
remain separately authorized. No new PR, master merge or CPU quota.

### Phase 8 convergence: first strict Clippy repair

Run 48233128987 at 2ee4853 passed resolution, security and the original
Rustfmt check; independent strict-source job 148061857980 failed on
`clippy::some_filter` in caro-engine/src/lib.rs:372. Apply the exact
suggested `then_some` replacement without changing cancellation semantics
or suppressing warnings. Platform verify jobs were still in progress
at the initial diagnosis. Use per-commit concurrency groups on V14.38
(as already used for V14.37) to retain evidence while repairing; only the
current exact-head run can satisfy acceptance. No engine budget, rule,
dependency, persisted data, version or release change.

### Hosted technical acceptance completed — 2026-12-09

Exact source 4dc7679 passed run 48233719011: 12 successful jobs, five intentionally skipped historical V14.37 jobs, no failed/cancelled jobs. Windows/Linux strict gates, both Expert benchmark jobs, three actual-engine stress profiles (1200 games total) and hosted aggregate passed. See [measured evidence](V14-38-HOSTED-EVIDENCE.md). This supersedes earlier pending CI statements for the accepted source, not any subsequent commit. Pre-RC package workflow is now extended for unsigned portable test builds and independent verification. It must pass anew on the changed head. No version bump, target-device waiver, release or merge.

### Phase 8 — paired-color gameplay diagnostic

Pre-RC run 48244876920 on 9ec49f7 was still in progress; Resolve, Audit,
Gitleaks and strict_source passed at review. Retain that workflow evidence.
Add an isolated Expert II vs legacy level 3 six-game diagnostic: three
fixed four-ply Free/Blocked/Exact openings, both colors, 12-second soft
deadline per engine move, existing unequal search budgets, 60 new plies
maximum. Record wins/losses/full-board draws/unfinished and complete
transcripts; no cap-as-draw, no strength threshold, no game-data writes.
A Python validator independently replays rule geometry and validates
the report and exact source identity. Separate hosted job after
strict/security checks, not part of the package aggregate. Four Rust
and four Python tests added. Execution and larger strength/real 8 GiB
acceptance remain pending. No engine, dependency, version, CPU quota,
PR, merge or release change.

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

### Real-game tactical regression — 2026-12-09

Pre-RC runs [48244876920](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48244876920)
at 9ec49f7 and [48245665559](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48245665559)
at 6d5dfb6 both passed all required hosted and independent package-byte
verification jobs. The latter also passed the six-game matchup.
At source `36ec72db0b32f3df6b059d6fb7d32781e9d1cc52`, matchup job
[148112595902](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48246875457/job/148112595902)
passed four Rust runner, four Python validator and eight Python analyzer
tests, plus transcript replay and analysis. Hosted aggregate for that SHA
was still pending at this review.

Artifact [16257073651](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48246875457/artifacts/16257073651)
was downloaded; local SHA-256 matched the GitHub archive digest
`001a26645c6beb8f8235113ca21725b08eaaa703d1ddb39a7d5c00ef34e5f769`.
The games.jsonl SHA-256 matched both reports:
`3e2d796a607c2ec026dd85245e6e084d987d4516883a42348f210f9902deb4a9`.
Summary SHA-256 also matched the analyzer report
(`af8ead8a4cedacc789241a0e83ceebb329b140aa84766b2167db9aed76100596`).
Expert won 5/6, lost Free as O, no draws/unfinished. Of 75 Expert
turns, 13 achieved 10–13 main plies (3 at depth 13). These are six fixed
paired-color games with unequal node budgets, not a general win rate.
Analyzer recorded one no-one-ply-defense witness at ply 52; no missed
immediate-win or avoidable-immediate-loss witness.

Review the earlier history using independent Free-rule five-cell window
enumeration. After Expert O plays 99 at ply 48, X plays 66 at 49,
forcing O to 36 at 50 (single immediate winning square, no counterwin).
X plays 52 at 51, creating distinct winning squares 38 and 108; no
one-ply defense or counterwin exists. This establishes a five-ply VCF
refutation of historical move 99, not that the root had a safe alternative.
Archive the exact legal 53-ply game as a test fixture; exercise complete
replay, rule-based exhaustive defense enumeration versus production
winning_moves/forced_replies, unique-defense behavior and legal fallback
across eight board symmetries and two color assignments (16 variants).
Add a bounded positive VCF proof and board/score rollback regression.
Rust tests are newly authored and not yet executed on their own SHA.
No new engine policy, search budget, dependencies, automatic UI ratings,
persistent game data, CPU quota, version bump, new PR or release.

### Archived Free loss — exhaustive bounded root audit

Run 48246875457 completed all hosted and independent pre-RC package gates.
The archived Rust witness run 48249635411 failed formatting; commit
672cbe1 applies the exact rustfmt correction. Its strict-source/security
checks passed in run 48249946917; platform tests were pending at review.
Do not claim the new Rust regression passed before platform results.

Add a standalone Free-only VCF auditor (Python standard library) with
five-window bitboard search and a separate directional certificate checker.
Enumerate every empty root cell; each positive proof checks terminal wins,
defender counterwins, unique forced replies, double winning squares, and
remaining ply horizon. A 100000-cache-miss node cap fails the whole audit
on exhaustion rather than calling unchecked moves unrefuted. Use bounded
caches; no live data, engine policy, UI ratings or dependency changes.

Local execution: five self-tests passed. The historical fixture hash is
`1024babda40c7d103c09f1975950e0bb1b222c656b91d51dd0432760400aa3e1`.
Audit at 9 opponent plies over Expert turns 6 through 48 processed 22
positions, 4378 legal moves, 3477 independently verified positive
certificates and 34091 search cache misses (no node-cap exhaustion).
The full JSON report SHA-256 locally was
`baae075be098ea6f3003ba2e5f6e184210d0a8176441339bb743f43fc68fc264`.

| Expert ply | Chosen | Legal | Refuted at 9 plies | Unrefuted cells |
|---:|---:|---:|---:|---|
| 38 | 39 | 188 | 187 | 39 |
| 40 | 49 | 186 | 180 | 49,94,168,182,188,204 |
| 42 | 19 | 184 | 179 | 19,168,182,188,204 |
| 44 | 168 | 182 | 178 | 168,182,188,204 |
| 46 | 188 | 180 | 178 | 188,204 |
| 48 | 99 | 178 | 178 | none |

At ply 48 all 178 legal root moves are positively refuted even at five
opponent plies. Earlier historical choices from ply 6 through 46 remain
unrefuted at nine plies. This establishes that changing move 99 cannot
save that position, not that an earlier choice was safe or a specific
earlier move was the first avoidable mistake. The threat may lie beyond
VCF: evaluate proactive VCT/quiet alternatives and broader search before
tuning. No improvement or winning guarantee claimed.

The existing matchup job now runs the five auditor tests and saves the
full archived certificate report alongside current-match evidence. New
exact-head CI remains required. No release/merge/version change.

### Selective VCT root audit — 2026-12-09

The exact formatting repair 672cbe1 passed both platform quality gates,
Strict Source and security in run 48249946917; the remaining benchmark
and stress work was pending at initial review. T028 is satisfied by
the all-target tests on that exact source.

Add scripts/audit_expert_vct.py: first enumerate all root moves at the
same VCF horizon; for roots without a VCF witness, select one quiet
attacker move from an unobstructed five-cell window with two own stones,
then check a VCF continuation after every legal defender reply. A
separate geometric checker requires an exact complete reply set, rejects
counterwins, missing/duplicate branches and horizon violations. A
heuristic prefilter/order is not a completeness claim. Only positive
proofs are accepted; exhausted per-root budget is budget_unknown.
No production game or search-policy writes, dependencies or engine changes.

Four local Python tests passed, including a crossing-threes example with
a fully checked AND node and negative missing/duplicate-reply and
counterwin checks. The archived fixture SHA-256 remains
`1024babda40c7d103c09f1975950e0bb1b222c656b91d51dd0432760400aa3e1`.

Measured local nine-opponent-ply audit, plies 38 through 46, per-root
4000 VCF cache-miss cap: 5 positions, 920 legal roots, 902 independently
validated VCF refutations; the remaining 18 roots were searched by
selective VCT, with zero additional positive refutations and zero
budget_unknown. VCF cache misses 10633; VCT cache misses 4082.
The five historical moves remained unrefuted within this scope.

| Expert ply | Legal | VCF-refuted | VCT-refuted | Unrefuted |
|---:|---:|---:|---:|---:|
| 38 | 188 | 187 | 0 | 1 |
| 40 | 186 | 180 | 0 | 6 |
| 42 | 184 | 179 | 0 | 5 |
| 44 | 182 | 178 | 0 | 4 |
| 46 | 180 | 178 | 0 | 2 |

Full local report SHA-256:
`b0d37a6d7addfa90382478f5a0a02455e7f1395fd6c5a7fa27348483c1b88737`.
Unrefuted is not safe; the search does not allow a quiet move after a
VCF prefix, multiple quiet moves, arbitrary attack candidates, or
Renju/Blocked/Exact. At several roots existing counterthreats prevent
a quiet attack. Next investigate mixed forcing prefixes and quiet
continuations, earlier positions and proactive evaluation. Do not infer
an identified first mistake or improved playing strength. CI runs the
four tests and exact report in the existing matchup job. All new
candidate gates and manual device acceptance remain required.

### Mixed forcing-prefix / selective VCT diagnostic — 2026-12-09

The archived VCF run 48250961055, matchup job 148127587858, passed the
five VCF tests and reproduced the report on f7523a6. Downloaded artifact
16259407931; recomputed archive SHA-256
`c6713fe2b3c28bcf23902550305e8fa31c660245eaa2400da67fda7c83bda6ec`.
Its archived-free-vcf.json bytes exactly match the local report, SHA-256
`baae075be098ea6f3003ba2e5f6e184210d0a8176441339bb743f43fc68fc264`.
22 positions, 4378 legal roots, 3477 positive witnesses, 34091 cache
misses. T033 closed for that exact report. Other hosted gates on f7523a6
were pending at review. The earlier formatting repair 672cbe1 passed
all hosted gates including independent pre-RC verification in run
48249946917. No GUI/device or release acceptance.

Add scripts/audit_expert_mixed.py. Retain one quiet-attack allowance
through an arbitrary forcing prefix within the selected horizon. At the
quiet AND node, require a VCF continuation for every legal defense,
including counterattack. Reuse the independent geometric verifier and
reject altered forced replies, incomplete/duplicate defense sets,
counterwins and horizon violations. Per-root work cap combines mixed
and VCF cache misses and selected candidate/reply visits; it is not an
exact CPU-instruction or time cap. Exhausted searches are unknown.
Caches are bounded and explicitly cleared after each root. No production
engine calls, game writes or automatic policy changes.

Four local Python tests passed, including an explicit forcing-prefix
then quiet AND certificate. Nine opponent plies, 12000 work units per
root. Two local archived audits (26–36 and 38–46) cover 11 positions,
2090 legal roots and 2056 positive VCF refutations; all remaining 34
roots were checked using mixed search, zero additional refutations and
zero budget exhaustion. Historical choices remained unrefuted.
Early report: 3087 baseline cache misses, 7081 mixed work units, SHA-256
`21a6f96b3908e940b040452e7d5e22cf0fb1db839e835ba6e2290acbded212e0`.
Late report: 10633 baseline cache misses, 5028 mixed work units, SHA-256
`401815fb9a6b16be35914f6df14cae1f544848cf06e8c81e204d621592c37d7f`.
Fixture hash remains
`1024babda40c7d103c09f1975950e0bb1b222c656b91d51dd0432760400aa3e1`.

| Expert ply | Legal | VCF-refuted | Mixed-refuted | Unrefuted |
|---:|---:|---:|---:|---:|
| 26 | 200 | 199 | 0 | 1 |
| 28 | 198 | 197 | 0 | 1 |
| 30 | 196 | 195 | 0 | 1 |
| 32 | 194 | 187 | 0 | 7 |
| 34 | 192 | 187 | 0 | 5 |
| 36 | 190 | 189 | 0 | 1 |
| 38 | 188 | 187 | 0 | 1 |
| 40 | 186 | 180 | 0 | 6 |
| 42 | 184 | 179 | 0 | 5 |
| 44 | 182 | 178 | 0 | 4 |
| 46 | 180 | 178 | 0 | 2 |

The mixed diagnostic is selective, Free-only, at most one quiet move.
Unrefuted does not prove safety or identify the first avoidable loss.
No additional evidence of a tactical mistake within the measured
scope. Next prioritize an explicitly bounded proactive threat ordering
experiment in Rust, compare against Expert II without changing the
default policy until measured, and retain tactical regression gates.
No strength improvement, release, version change, CPU quota or merge.
