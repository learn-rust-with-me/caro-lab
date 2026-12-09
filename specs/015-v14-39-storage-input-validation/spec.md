# Feature Specification: V14.39 Phase 3.3 — bounded persisted JSON, first slice

Baseline d41f5be633338d19d952cf4458eab2033ff0fbde. User decision: no move evaluation UI.

## Requirements

- Bound each physical JSONL read (including LF/CRLF) to 1 MiB. Read at most one extra byte to detect overflow, return InvalidData, and abort instead of parsing a truncated record. Preserve blank lines, CRLF, legacy unterminated tails, and invalid smaller record handling.
- Apply common bounded reading to the history visitor, incremental/full history catalog, and completed-match projection scan. On error, transactional catalog changes roll back. Force one full revalidation by advancing the incremental refresh marker to 2; no database schema or source-file migration.
- Reject newly serialized JSONL payloads of at least 1 MiB before creating/writing files. Delimiter-inclusive record limit is consistent with the prior transaction limit. Retain final-newline repair and single write_all followed by sync_data.
- Read ordinary small files with explicit caps and both metadata and actual length checks. Pending history and session slots: 1 MiB; settings slots: 64 KiB. Oversized session/settings slots are invalid and use the existing latest-valid fallback; reads never modify slots. Subsequent normal saves may replace the alternate invalid slot, as before. Reject oversized session serialization before writing any checkpoint file.
- Preserve existing rules validation, match-level statistics, replay, and engine internals. No dependencies, lockfile or engine changes.
- Byte caps limit persisted bytes, not every allocation: serde parsing overhead, serialized input already resident in memory, SQLite payloads/summary cache and whole-dataset resource use require separate review. Legacy load() may still return records visited before an error; error-aware transactional consumers must propagate failures. Path guards inherit Phase 3.2 assumptions, not an atomic sandbox.

## Acceptance

Nine deterministic regressions for exact size, overflow, blank/CRLF/tail, bounded file, append/no side effects, visitor abort, incremental/full rollback, session/settings fallback. Exact-head locked Windows/Linux strict verify and independent source check, audit and Gitleaks required. No actual device acceptance claimed.
