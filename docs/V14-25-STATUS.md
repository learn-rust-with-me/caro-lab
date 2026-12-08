# V14.25 Incremental History Catalog

- GUI asynchronous refresh now calls refresh_checked; source offsets and records commit in one SQLite transaction.
- First refresh migrates the old catalog by rebuilding. Explicit rebuild invalidates incremental metadata.
- New files after the last indexed file and append-only extension of the last indexed file are supported. Changes to earlier files, deletion, truncation, or extending a non-newline tail trigger a rebuild.
- Modification time and size are not cryptographic identity checks. The app assumes its own append-only writer; external edits require a full rebuild. Concurrent source changes detected while processing abort the transaction; the existing UI revision guard remains necessary.
- Summary and Elo still scan SQLite; pagination remains bounded. File metadata list scales with number of daily files, not match count.
- Added incremental append/deduplication/rebuild regression test; not executed because Rust toolchain is absent.
- No new dependencies; 8 GB profile and engine/checkpoint version retained.
- CPU monitoring, worker checkpoints, full rule conformance, UI framework, security and final acceptance remain open.
