# V14.26 - Incremental summary and Elo

- GUI summary is serialized in SQLite with its last processed sequence. Only newly inserted rows are folded on normal append-only refresh.
- Cache state and cursor commit together; a failed fold rolls back. Full rebuild clears cache in the same transaction as records. Cache name is versioned; bump it when statistics semantics change.
- Existing 50-row history page, 64-point Elo chart, 2-worker maximum and 2 GiB soft memory limit remain unchanged.
- Added direct serde dependency in caro-storage (already used transitively). No engine or checkpoint schema changes.
- Added Rust regression covering initial fold, no-op, append, failed fold retry and rebuild. Rust toolchain unavailable, so test is not executed here.
- SQLite statements checked independently using Python sqlite3. This does not validate Rust integration or runtime.
- Outstanding: CPU monitoring, worker-level checkpoint, hard RAM limit, rules conformance, full runtime/build acceptance. Existing append-only metadata assumptions remain. Cache corruption requires rebuilding the derived catalog with app closed.
