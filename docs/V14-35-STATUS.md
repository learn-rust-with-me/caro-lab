# V14.35 consolidated candidate (base V14.31)

- V14.32: CPU utilization sampled at one-second intervals, normalized to total CPU capacity (Windows GetSystemTimes/GetProcessTimes, Linux procfs); dashboard and benchmark fields. Existing 2 GiB cooperative RAM threshold and 1.5 GiB reserve retained; observed bots pause before the next search under memory pressure. No OS-enforced RAM limit, CPU throttle or adaptive scheduling.
- V14.33: observed nonterminal matches checkpoint through existing two-slot session path, including plan metadata, match ID, moves and session counters. Restore paused, auto-next disabled. Existing engine version checked; old human checkpoints deserialize with defaults. Authoritative history scan prevents restoring a committed match even when not in GUI page. No per-worker batch checkpoint or mid-search recovery. Observed move projection is not transactional with checkpoint: crash may leave duplicate/orphan move events. Completed-session stats not persisted independently.
- V14.34: offline read-only dataset audit for daily history, selfplay moves and matches. Validates match replay, move shape and duplicate IDs/plies via temporary disk SQLite. Caps input line at 1 MiB, refuses concurrent app, never repairs sources. Does not cross-join move records with matches, audit active journals or provide atomic cross-file recovery.
- V14.35: cloud coach extracted from main.rs; environment-only key retained. Separate cargo-audit scripts, ignore local secrets/pending history. No OS keyring integration or full controller split. No dependency change.

## Verification
Rust compiler and Cargo unavailable in this environment. Rust tests added but not executed. No runtime, benchmark, security audit or rules conformance certification. This is not V14 Final.

## Commands (from project root, close GUI before dataset audit)
```
cargo check --workspace --all-targets
cargo test --workspace --all-targets
cargo run -p caro-storage --example dataset_audit -- data
cargo run -p caro-selfplay --example benchmark --release -- 5
```
Windows: `powershell -ExecutionPolicy Bypass -File scripts/security-audit.ps1` (requires cargo-audit installed). Linux: `bash scripts/security-audit.sh`.
