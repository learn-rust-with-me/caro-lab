# V14.8 — Self-play architecture

Implemented: GUI-independent caro-selfplay crate, explicit data root, streaming journal replay, streaming validation of torn tails with on-disk backup, progress snapshot API and two new recovery tests. Existing sequential scheduling and journal schema preserved. Caller must hold project lock. Replay still keeps projection keys and historical canonical keys in RAM. No parallel worker pool, CPU/RAM hard limits, or model learning yet. Tests and compilation not executed (Rust toolchain unavailable). No measured performance claim.

Run `cargo test -p caro-selfplay` and `powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1` from the root. Back up data before migration.
