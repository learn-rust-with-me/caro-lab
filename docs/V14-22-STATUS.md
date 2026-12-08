# V14.22
- Rebuildable SQLite history catalog, keyset pages (maximum 100), offline CLI with project lock. JSONL remains authoritative. Rebuild on each CLI invocation; cursor valid only for unchanged source history. GUI still loads full history; migration pending.
- Fixed Elo chart record selection for unassigned Swap2 colors.
- Isolated self-play benchmark for 1/2 workers, elapsed time, throughput and endpoint RSS (not peak). Independent seeds; not a controlled same-position speed comparison. Temp data retained.
- Cargo build jobs default 2 for 8 GiB machines; override with CARGO_BUILD_JOBS=1.
- No change to engine rules or checkpoint schema. No compiler available; Rust tests and runtime pending. CPU monitoring pending.
