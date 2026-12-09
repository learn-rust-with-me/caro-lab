# Plan: bounded persisted JSON

1. Record exact Rustfmt repair separately; preserve gates.
2. Add shared bounded_io line and small-file readers.
3. Replace unbounded history scans, reuse in transaction scan and pending migration, enforce write admission. Advance catalog refresh marker to 2 for full revalidation.
4. Bound session/preferences reads and session writes; preserve two-slot fallback.
5. Add nine regressions, document remaining limits, run exact-head CI.
6. Next: SQLite payload/summary bounds, self-play checkpoint and dataset-reader review; then task completion safety.
