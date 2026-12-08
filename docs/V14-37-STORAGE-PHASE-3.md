# V14.37 — Dataset Cross-validation

Phase 2 baseline verified by push workflow 48018076015 and pull request
workflow 48018081475 on Ubuntu and Windows. Strict formatting remains open.

## Audit
Close CARO LAB before running (the tool takes the project lock):

    cargo run --locked -p caro-storage --example dataset_audit -- data
    cargo run --locked -p caro-storage --example dataset_audit -- data --json

Checks:
- Validate records using current supported rules, bounded JSONL reads (1 MiB).
- Global match and move keys across dates; count duplicate physical records.
- Check each match against every expected ply, coordinate, side and compatible
  metadata (rule, no-center, plan, level, batch identity where available).
- Detect missing/extra/mismatched moves and history/match discrepancies.
- Normal PvP/PvE history does not require self-play logs.
- Terminal no-legal-move self-play records are not required in history.
- Validate the active batch journal header and sequential legal prefixes,
  compare its events with projected files in both directions and classify pending projections.
- Distinguish verified active batch prefixes from unresolved move-only records
  (e.g. stopped/abandoned observed games). These are not automatically corrupt.
- Inspect SQLite commit store schema 1 and integrity, check payloads against
  history/self-play projections, report pending commits and legacy pending file.
- JSON report and bounded diagnostics (first 50); no new dependencies.

Exit codes: 0 consistent and no unresolved recovery; 1 integrity error;
2 incomplete/recovery required or execution error. JSON is intended for
automation; an execution error is emitted to stderr. A zero exit code is
a consistency result only, not statistical dataset quality or proof of engine
strength. Empty datasets and older data with absent optional fields are not
sufficient evidence of training quality.

## Scope and limits
The disk scratch DB uses a 4 MiB SQLite cache target and file-backed temporary
storage. It is removed after normal completion; a process kill may leave a
temporary directory. Source files are not edited or repaired; the audit takes
the normal project lock and opens an existing commit store read-only.
An active journal is checked under the current rules, not historical engines.
Archived journals, worker checkpoints, observed-session slots and full
historical engine/plan reproducibility are not audited in this phase.
Move-only records not proven active remain unresolved. Matching pending SQLite
commits explain missing match/history projections, but still block completeness.
Perform explicit recovery and rerun before treating incomplete records as permanent corruption.
No-legal-move validation follows the current engine rules, not certified Renju.
Recovery, actual disk-full/crash-process tests, and backup/restore/export
remain follow-up work. No Cargo version/lockfile changes.

## Tests
Eleven synthetic filesystem/SQLite tests cover clean multi-day matches, normal
human history, missing/extra/wrong plies, cross-day duplicate/invalid rows,
missing/conflicting matches/history, valid active prefix and unresolved watch,
pending, mismatched and projection-ahead-of-journal events, damaged journal retention, commit-store
consistency/missing projection, pending durable commit, and bounded reading.
CI must verify these on both operating systems before merging.
