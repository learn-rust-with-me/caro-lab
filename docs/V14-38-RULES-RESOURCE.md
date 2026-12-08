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

## Next phases

2. Expand rules fixtures (including fake threes/fours and Swap2 phase edges);
   assess tournament conformance separately from this compatibility contract.
3. Cooperative CPU throttling and telemetry.
4. Adaptive worker pool with bounded concurrency.
5. Explicit engine memory budget, measured rather than claimed.
6. Memory-pressure recovery with retained checkpoints.
7. Graceful shutdown and search cancellation.
8. Cross-platform benchmark, 8 GiB target acceptance and release review.

## Validation

    cargo test --locked -p caro-core
    cargo test --locked -p caro-engine
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings

Status: Phase 1 implementation submitted for CI; no local Rust toolchain
available in the authoring environment. Renju is still experimental, not
certified RIF compliance. Root version remains 0.14.37 until V14.38 acceptance;
no dependency, schema, engine version or lockfile changes. Resource management
phases are not implemented by this commit. Do not merge or release V14.38
before acceptance.
