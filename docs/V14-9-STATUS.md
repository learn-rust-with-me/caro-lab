# V14.9 — Bounded parallel self-play

- `CARO_SELFPLAY_WORKERS` selects 1 (default) through min(logical CPUs, 8).
- Scoped worker waves compute independent fresh games, using the original plan/seed/index and expert level. Only the coordinator commits records, strictly by index, to the existing journal and daily projection.
- A partially committed game resumes sequentially. On cancellation uncommitted speculative games are discarded and recomputed on resume; no parallel checkpoint schema change.
- Progress reports committed moves, not speculative progress. Each wave waits for all workers. Memory for speculative game results is bounded by workers * 225 move records; engine allocations and existing history indexes are not hard-limited.
- Tests: cancelled wave; opt-in expensive parallel/sequential move equivalence. No Rust compiler available in this environment; tests and benchmarks not executed.
- Pending: persistent worker pool, UI worker selector, OS CPU/RAM limits, per-worker checkpoint, runtime verification, Renju/Swap2 completion.

Windows PowerShell: `$env:CARO_SELFPLAY_WORKERS="2"; cargo run -p caro-lab --release`

Run `cargo test -p caro-selfplay` and `cargo test -p caro-selfplay parallel_matches_sequential --release -- --ignored`.
