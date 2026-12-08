# V14 - Stability and search foundation

Implemented in source (not compiled in this environment):
- Expert bot iterative deepening, up to five plies including root; deterministic 30,000-node budget, retains last completed iteration. No wall-clock guarantee.
- Zobrist-style XOR position keys, side to move, bounded per-search transposition table (32,768 entries), full board verification, exact/lower/upper bounds at matching depth, preferred move ordering.
- Rule/side validation and five new engine regression tests.
- Review cache in data/analysis/<match-id>.json; validates complete input, schema, engine version and budget; skips incomplete/cancelled reviews. Temporary file then rename; cache write failure is nonfatal.
- Best move arrow in replay before selected move, when matching deep review exists. Existing tactical icons preserved.
- Initial match ID assigned on startup; schema_version added to completed match records; daily JSONL paths unchanged.
- Windows GitHub Actions check, test, clippy workflow.

Not complete: full Renju/Swap2 conformance, VCF/VCT, engine crate split, complete design framework, rating badges on canvas, save/resume active game, atomic history transactions, integration/runtime testing, self-learning, profiling. Existing review search is separate and has not gained a transposition table. No benchmark claims. No Cargo/rustc present, CI not run here.

Verification commands: cargo check --workspace --all-targets; cargo test --workspace; cargo clippy --workspace --all-targets; cargo run -p caro-lab --release.

Manual smoke tests: both themes and layouts; PvP/PvE, undo, new game, self-play watch/batch, stop; history replay; deep review cancellation, repeat review/cache, replay before move/arrow. Preserve existing data directory when upgrading. Search and cache changes require regression testing before production use.
