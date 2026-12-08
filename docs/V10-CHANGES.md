# V10 UI upgrade

- Workspace root remains the application package, with independent `crates/iced-design-framework` library. `src/ui.rs` re-exports its public API. Engine, diversity, self-play and board modules unchanged.
- Seven locally embedded Feather-style SVG assets, reconstructed from known Feather geometries; original repository https://github.com/feathericons/feather, MIT notice in assets/LICENSE.txt. Direct download failed (DNS), so upstream byte-for-byte equivalence is not verified.
- Navigation and main toolbar use SVG and tooltip. Chart shows historical PvE Elo, hover crosshair and sample label, click opens the corresponding match. Initial Elo is not linked to a match. Existing 16/32/64 range controls remain.
- History provides an independent analysis action. Audit reconstructs moves with recorded rule, checks immediate wins and missed wins, and opponent immediate threats. Replay jumps to selected ply subject to existing timed-game protection. Unknown rule or illegal sequence stops audit with warning. No full search or proof of optimal play; Renju remains experimental. Audit runs synchronously; very long Renju records may briefly block UI.
- Daily project-local data paths unchanged. Copy existing data directory into new project to preserve history.
- Test source added for chart selection and audit validation. Rust toolchain unavailable in this environment; build, GUI, and unit tests not executed.

## Validate locally

```sh
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p caro-lab --release
```
