# V14 consolidation candidate (0.14.16)
This is NOT a completed V14 acceptance release. Based on V14.10.

Implemented: cooperative search cancellation at node and root boundaries; optional deadline API (not enabled by default to preserve deterministic self-play); cancellation wired to sequential and parallel self-play; elapsed and new-games/minute display (wall clock, includes recovery overhead); offline locked backup example; expanded quality gate.

V14.11: build/test/runtime and Renju/Swap2 conformance remain pending. V14.12: search cancellation implemented; deadline API only; continuous scheduling, worker UI, hard CPU/RAM limits, per-worker checkpoints, profiling and comprehensive dataset checks pending. V14.13: offline backup tool only; SQLite, restore UI, atomic history/session transactions and migrations pending. V14.14: existing interface retained; remaining modal/toast/DPI/accessibility items pending. V14.15: remaining controller refactor, logging, security audit and credential integration pending (API keys remain environment-only). V14.16: acceptance blocked by unavailable Rust toolchain; no benchmark or GUI tests executed.

Run from project root, with desktop closed: `cargo run -p caro-storage --example backup -- ../caro-backup`. Destination must not exist; if copying fails, partial destination remains and must not be treated as complete. Restore manually only with app closed and after safeguarding current data. No automatic overwrite.

Checkpoint schema and engine compatibility version retained. Cancellation changes only interrupted searches; equivalence must still be tested. No hard deadline guarantee, because scoring/legal checks may run between polling points.
