# V14.21
- Disk-backed deduplication for batch canonical keys, history scan IDs and journal projection keys.
- Separate scratch databases under data/checkpoints; rebuilt on open, caller must hold project lock. SQLite page cache target 4 MiB per connection; transaction batches of 1024 insert attempts. Not a hard RAM limit.
- JSONL and journal remain authoritative; no checkpoint schema or engine changes. GUI history still loads records in RAM. Projection still accepts an existing matching key without verifying payload equality.
- Added rusqlite 0.32 bundled; build needs C toolchain. Rust build/tests unavailable in current environment. Run quality-gate scripts before acceptance.
