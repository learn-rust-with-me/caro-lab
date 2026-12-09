# Feature Specification: V14.39 Phase 3.3 — SQLite and self-play input boundaries

Baseline 26ef5c1ef6e98faede936a0496d51bde5c87cf01, run 48259726002 PASS (six applicable jobs, ten conditional skips).

## Requirements
- Check SQLite TEXT byte length and UTF-8 through borrowed ValueRef before making a Rust-owned String. Reject non-TEXT/oversized values; no silent truncation. Bound history, commit and projection payloads to 1 MiB minus one delimiter byte. Bound cached summary to 65 MiB to accommodate the existing 64 full-record samples plus counters. Preserve source data and return errors. Bound serialized history/summary/scratch admissions as well. Revalidate records from the GUI catalog using the existing core validator. Refresh marker v3 forces one full revalidation; no SQL schema change.
- Reuse bounded input constants and ordinary-file checks for active/worker journal reads, torn-tail repair and backup source, daily projection/audit reads. Check managed workers ancestors and run directory, active journal and projection scratch names. Reject symlinks/reparse points and wrong kinds at covered boundaries. Preserve existing validated torn-tail repair, archive, checkpoint prefix and coordinator transaction semantics.
- Keep prior tests and add 10 isolated tests, including oversized/invalid SQLite payload, malformed summary, staging preservation, scratch index, linked journal/worker/audit and oversized worker. Unix-only link tests; no real hostile concurrent process. No player move evaluation UI, no new dependencies, no data deletion/migration, no engine changes.
- Do not overstate: SQLite may allocate internally before exposing ValueRef, serialization can allocate before its check, cached summary shape and whole-dataset/aggregate memory remain separate risks. Not atomic no-follow, no hard-link defense, trusted root/ancestors and cooperating writers required.

Acceptance: exact-head strict Windows/Linux verification, independent source check, audit and Gitleaks; actual desktop/Windows reparse UAT remains open.
