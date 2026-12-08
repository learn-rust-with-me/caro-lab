# V14.5 - architecture, preferences and optimization

Implemented in source:
- Independent `caro-storage` and `caro-review` crates. UI and cache path remain in desktop adapter. Shared rule-label parsing in caro-core.
- Stream history JSONL by line, preserve malformed lines, avoid holding complete daily file strings. History still loads valid records into memory.
- History pagination (50 rows), create archive widgets only on History page.
- Release journal replay vector after recovery; do not accumulate new journal entries in RAM. Avoid cloning each event. Resume still reads existing journal into memory.
- Persist UI preferences in recoverable alternating slots. No API key persisted. Explicit new-game confirmation panel. Clock continues while confirmation is visible.
- Design Framework showcase example. Data table/notice/confirmation are basic components; no true overlay or timed toast.
- Engine smoke benchmark example (CSV output, three runs per sample/level); no measured results available here.
- Prevent starting a batch while review worker is active to avoid stale record indexes. Reject inconsistent no-legal-move journal outcomes.

Remaining: full Renju recursive adjudication; advanced Swap2 opening selection and clocks; PvP/PvE and watched-self-play transactions; timed toast and true modal; parallel self-play; full dataset indexing; integration and UI runtime verification. No Rust toolchain available in this environment. No claim of compilation, test success, or benchmark speedup. Engine search unchanged, so existing compatible batch engine version is retained. Keep backups before migrating.

Verification:
```
cargo fmt --all
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p caro-engine --example benchmark --release
cargo run -p iced-design-framework --example showcase
cargo run -p caro-lab --release
```
