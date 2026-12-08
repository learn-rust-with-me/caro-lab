# V14.10
- Reuse fixed worker threads across waves, with bounded job and result channels.
- Preserve ordered journal commit and checkpoint schema; cancellation discards uncommitted wave results. Worker cancellation is checked between moves, not inside search.
- No hard CPU/RAM cap; worker count remains environment-configured.
- No Rust toolchain available: compile, tests, runtime and benchmark not verified. Renju, Swap2, worker-level checkpoints and full transaction recovery remain open.
