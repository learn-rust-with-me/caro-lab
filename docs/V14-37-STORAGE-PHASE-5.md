# V14.37 — Phase 5: Crash Injection & Stress Testing

## Automated baseline
The process harness is unit-test-only; no runtime crash flag or user-data
directory is accepted by the shipped app. Each child is the current Rust
unit-test executable, restricted to a uniquely owned temporary case. Parent
waits up to 30 seconds for a synced boundary marker, kills the child via OS
process termination, waits for exit, then reacquires the data lock and uses
the real recovery path. Children have a finite fallback timeout. Failed test
cases retain their temporary evidence; successful cases are removed.

History tests kill at four real boundaries: SQLite stage, daily history
projection, watched match projection, projected acknowledgement. Assert
one physical record per match, repeated recovery, integrity_check and audit.

Maintenance tests kill backup, restore and export before publication.
Assert incomplete marker rejects use and an independent fresh destination
succeeds without altering source or overwriting incomplete output.

Batch tests kill at worker checkpoint, move journal, match journal and
match projection. The first uses a legal eight-ply prefix and a real final
forced-move search. Other fixtures are precomputed legal terminal games.
Resume one-worker child with two workers when the host supports it. Assert
completed counts, legal moves, no physical duplicates and consistency audit.
This is 11 process-termination scenarios in 3 parent tests (plus helper
entry tests), not a guarantee against arbitrary power loss.

SQLite quota test forces SQLITE_FULL with max_page_count, keeps the first
commit intact, raises the test database quota, retries and audits counts.
This is a real SQLite quota error, not a full physical filesystem test.

Synthetic stress uses the real batch coordinator, checkpoint and projection
pipeline with 100 legal short scripted games per supported worker profile.
The 1000-game test is ignored by baseline and runs in the existing extended
quality gate (Windows/Linux). Synthetic fixtures are intentionally repetitive,
not engine strength or real-play throughput tests.

## Commands
From root, using locked dependencies:

    cargo test --locked -p caro-storage killed_ -- --nocapture
    cargo test --locked -p caro-storage sqlite_full_retains_prior_commit_and_allows_retry -- --nocapture
    cargo test --locked -p caro-selfplay killed_batch -- --nocapture
    cargo test --locked -p caro-selfplay synthetic_storage_100 -- --nocapture
    cargo test --locked -p caro-selfplay --release synthetic_storage_1000 -- --ignored --nocapture

Actual engine stress, using separate temporary directories and JSON evidence:

    cargo run --locked --release -p caro-selfplay --example stress -- 100 1 3600
    cargo run --locked --release -p caro-selfplay --example stress -- 100 2 3600
    cargo run --locked --release -p caro-selfplay --example stress -- 1000 2 86400

Arguments are games, workers, cooperative deadline seconds. Actual worker
count must be supported. The program returns nonzero unless all requested
games finish, the dataset passes audit, and sampled memory meets the
existing 2 GiB process / 1.5 GiB available reserve soft policy. Metrics are
sampled, not hard limits. Deadline is cooperative, not an OS watchdog.
Temporary data paths are printed in the report and retained for review.
Large engine runs are opt-in; they can take a long time and consume disk.
No real 100/1000 game engine run is claimed by baseline CI.

## Acceptance limits
Tests target process termination at defined completed-I/O boundaries.
They do not simulate power loss, arbitrary torn writes or disk controller
failure. Torn arbitrary JSONL projections may require manual investigation;
no automatic deletion of corrupted source rows is introduced here.
Full filesystem ENOSPC, interrupted GUI session/observed per-move recovery,
GUI runtime, 8 GiB hardware stress/benchmark, strict formatting and
warning-free lint remain open. No dependency or lockfile changes. No package
version bump or production acceptance claim. Keep draft until verified.
