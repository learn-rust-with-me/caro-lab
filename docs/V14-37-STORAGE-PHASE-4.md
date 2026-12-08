# V14.37 — Phase 4: Backup / Restore & Dataset Export

Phase 3 verified by GitHub Actions runs 48019999703 and 48020009257:
resolve and both Windows/Linux jobs passed baseline. Strict format is open.

## Offline maintenance
Close CARO LAB. The app holds the project lock while it runs.
The standalone Iced window uses background blocking tasks and the same
library as the CLI; it does not modify the running game's state.

    cargo run --locked --example data_maintenance

Create a backup (destination must be new; parent must already exist):

    cargo run --locked -p caro-storage --example backup -- ../caro-backup
    cargo run --locked -p caro-storage --example backup -- --backup data ../caro-backup

Verify and restore:

    cargo run --locked -p caro-storage --example backup -- --verify ../caro-backup
    cargo run --locked -p caro-storage --example backup -- --restore ../caro-backup ../caro-restored-data

Backup envelope: manifest.jsonl plus data/. Manifest includes every ordinary
file and directory, byte counts, SHA-256 and final totals. The project lock is
excluded. Pending history, SQLite files/sidecars, worker checkpoints, settings
and incomplete records are preserved as bytes. Corrupt logical data can be
backed up for recovery; hash integrity does not certify game records.
Restore first verifies backup, copies to a new directory and rereads output.
It never overwrites the current data directory. To switch to restored data,
close the game, retain the old data directory and perform a deliberate manual
switch after verifying/auditing the restored copy.

Existing destinations, nested destinations, links and special files are
rejected. A failed operation may retain a new directory with
.caro-transfer-incomplete; the main app's project lock also refuses this marker.
A kill before marker creation can
leave an empty directory. Never automatically delete existing user data.
Completed backups must remain immutable while verifying or restoring.
Manifest hashes detect damage, not an adversary who can replace both payload
and manifest; they are not signatures. Unix directories are synced; Windows
directory metadata durability has not been verified. No cross-filesystem
atomic publication guarantee. Older plain-copy backups are not manifest-backed
and are deliberately rejected by the new verify/restore commands; keep them
as separate legacy copies. Use trusted local paths and do not edit source
files during operations.

## Dataset export
    cargo run --locked -p caro-storage --example dataset_export -- data ../caro-dataset

Export holds the project lock continuously from Phase 3 audit through output.
It rejects invalid/incomplete datasets, empty completed-selfplay datasets,
and existing destinations. It exports only board-result self-play matches
with matched plies, sorted by ID and ply, not human history or private
settings. Non-board matches are counted/excluded. JSONL includes rule, board
positions, winner, available plan and canonical metadata; original canonical
duplicate flags are retained, not recomputed or filtered. manifest.json records
schema, counts, encoding and SHA-256 of both output files.
This is a consistency gate, not a certification of training quality.
No data is sent to cloud services. Keep exports and backups private.

## Verification
Five backup tests (one Unix-only), one SHA-256 known-vector test and three
export tests cover roundtrip,
corruption/missing/extra entries, lock contention, no-overwrite and nesting,
incomplete manifest, symlink rejection, multi-day sorted export, human
history exclusion, invalid/empty datasets and destination safety.
The GUI is compile-tested by workspace all-targets CI; interactive runtime
acceptance is pending. Actual process-kill, disk-full and stress/throughput
testing remain Phase 5. No package version bump; ring 0.17.14 is now a direct
dependency of caro-storage, already resolved in Cargo.lock. Lockfile change
only adds the local crate dependency edge; CI must validate --locked.
