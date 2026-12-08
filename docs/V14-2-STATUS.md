# V14.2 - Stability follow-up

Implemented (source only; Rust toolchain unavailable in authoring environment):
- Project-wide advisory exclusive OS lock using fs2 0.4.3. Lock file is persistent and must not be deleted while any instance runs. Older versions and external editors do not honor the lock.
- Shared JSONL append for completed matches and self-play move/match logs; missing final newline repaired, sync_data after every append. This can reduce self-play throughput.
- Reject unknown result reasons for versioned history; retain legacy compatibility for unversioned records. Invalid records remain on disk.
- Deep Review exact-only transposition table (8192 entries per position), keyed by full board, side, depth and ply. No cutoff bound used as an exact PV. Cache schema bumped to 2, with basic shape/range checks and replacement on Windows. Cache replacement is not transactional; it can be regenerated.
- Four new test functions: exclusive lock, engine/history/review roundtrip, partial selfplay line, exact cache reuse and cancellation. These are headless tests, not GUI integration tests.

Verification: archive and manifests inspected; cargo check/test/runtime not run. No benchmark claims.

Outstanding: official Renju adjudication, Swap2 bot strategy, GUI integration tests, transaction across files, self-play checkpoint/resume, engine/core crate split, Design Framework components, performance profiling. A failed completed-match write is still not transactionally coupled to session checkpoints. Do not run old and new versions against the same data directory simultaneously.

Windows manual gate: launch twice from the same project, second process should exit with a diagnostic. Close first and reopen. Verify PvP/PvE restore, replay, both layouts, review, and self-play. Run cargo check --workspace --all-targets and cargo test --workspace first.
