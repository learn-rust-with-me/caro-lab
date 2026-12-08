# CARO LAB V14.37 — draft release notes

Status: release candidate 0.14.37-rc.1, not yet released.

## Storage & recovery
- SQLite authoritative completed-match commits, idempotent daily JSONL
  projections, global match ID and batch move-key conflict detection.
- Per-match worker checkpoints, resumable batch journal and validated prefix.
- Offline dataset audit with cross-day move/match/history comparison and
  pending-commit diagnostics.
- SHA-256 backup manifest, verified restore into a new directory, offline
  maintenance window, audited self-play JSONL export.
- Process-termination recovery test suite, SQLite quota regression and
  synthetic/actual engine stress tooling. Bounded journal parsing and
  independently retained torn-tail crash evidence.

## Upgrade safety
1. Close all CARO LAB instances and stop/resume or retain active batches.
2. Make an independent verified backup of the whole data directory before
   migration. Legacy plain-copy backups are not manifest-backed.
3. Use a copied data directory for initial upgrade and verify/audit it
   offline. Do not run older writers against migrated data.
4. Open the candidate only after backing up. SQLite commit store schema 1 is
   initialized on first use; existing history JSONL is retained.
5. Run dataset_audit and history_store status after closing the app.
   Use explicit recover only when needed. Never automatically delete logs.
6. Roll back by restoring the pre-upgrade data copy to a new directory,
   not by using an old executable on the migrated database.

CLI examples:
    cargo run --locked -p caro-storage --example backup -- --backup data ../caro-pre-v14-37
    cargo run --locked -p caro-storage --example backup -- --verify ../caro-pre-v14-37
    cargo run --locked -p caro-storage --example backup -- --restore ../caro-pre-v14-37 ../caro-restore
    cargo run --locked -p caro-storage --example dataset_audit -- data --json
    cargo run --locked --example data_maintenance

## Known limitations
Synthetic tests do not establish engine strength, real 1000-game throughput,
or full power-loss durability. Observed move/session projection is not atomic.
Physical disk-full, arbitrary torn projections, archived journal/worker
full audit, Windows directory metadata durability, GUI runtime, 8 GiB hardware
acceptance, strict source quality and later game-rule/architecture milestones
remain open. Backup hashes establish byte integrity, not authenticity.
No autonomous training or unbeatable bot claim.

See V14-37-FINAL-ACCEPTANCE.md for exact-commit gate requirements.
