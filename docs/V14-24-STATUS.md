# V14.24 — Async History Refresh

Base: V14.23. 8 GB RAM profile retained (2 workers maximum, 2 GiB process soft threshold, 1.5 GiB available reserve, 2 build jobs).

## Changes
- Move full history rebuild, Elo summary and first page into Tokio spawn_blocking via Iced Task.
- Single active refresh; revision invalidation on match save, retry and batch completion. Stale snapshots are discarded; prior GUI snapshot remains available on failure.
- Handle completion before pending-write and confirmation guards to avoid a stuck loading state. Block batch and deep review starts while refreshing to reduce resource contention.
- Show loading state and disable history navigation during refresh. Preserve the 50-record page / 64-point chart bounds.
- Propagate file enumeration/open/read errors rather than reporting an incomplete scan as success; absent history directory remains valid. Invalid JSONL records are still preserved and skipped as before.
- Added three GUI state regression tests and one SQLite rollback regression test.

## Not done
- Incremental SQLite catalog update: still a complete rebuild when dirty. Pagination queries and history writes remain synchronous. A match saved during rebuild invalidates the snapshot; user must refresh again. No hard RAM cap or CPU monitoring added.
- Remaining V14 backlog: worker checkpoint, cross-file atomic transaction, comprehensive rules/dataset tests, UI framework, refactoring, security and acceptance.
- Rust compiler and Cargo unavailable in this environment. Tests are source only, not executed. No GUI or performance measurements.
