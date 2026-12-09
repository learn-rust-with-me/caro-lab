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
