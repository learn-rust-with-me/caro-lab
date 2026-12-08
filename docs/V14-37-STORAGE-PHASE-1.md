# V14.37 development — storage phase 1

Base: verified V14.36 master. This is an incremental review branch; package
version and Cargo.lock remain unchanged until the complete milestone passes CI.

## Changes
- SQLite history commit schema 1, durable payload before JSONL projection.
- Global completed-match IDs, conflict rejection, legacy migration and pending recovery.
- Watched completed matches projected from the same commit as history.
- Batch journal projection indexes match IDs and move (match ID, ply) globally across dates.
- Bounded line readers and on-disk scratch index; no new dependencies.
- Offline history_store status/recover utility.
- Six history-store tests (including legacy replay, staged and appended crash boundaries,
  projection I/O failure, schema mismatch and migration/conflict) and a cross-day
  projection conflict regression test.

## Safety
Back up data before opening the application on this branch. All writers must hold
the project lock. Do not run older writers against migrated data. JSONL remains
a compatibility projection; this is not an atomic transaction across files.
Malformed legacy lines are retained and require dataset audit. The watched
move log is still separate from the session checkpoint. Legacy history is not
rewritten. A status operation can initialize the v1 database.

After closing the app:
    cargo run --locked -p caro-storage --example history_store -- status data
    cargo run --locked -p caro-storage --example history_store -- recover data

## Remaining
Worker-level checkpoint and mid-match resume, full dataset cross-validation,
crash-process/real disk-full testing, backup/restore GUI, export and performance
acceptance. New branch CI must pass on Linux and Windows before merging;
strict formatting/Clippy gate and 8 GiB performance acceptance remain separate.
