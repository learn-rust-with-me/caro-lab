# Plan: Filesystem security first slice

1. Add private path_guard using existing data_transfer::plain.
2. Protect startup managed paths and relevant storage entry points; do not claim a sandbox or atomic no-follow.
3. Remove GUI history index parent traversal and reject parent traversal in explicit override.
4. Add four cross-platform policy tests (including override) and four Unix link regressions. Run strict gates; preserve original failing files for recovery.
5. Next slice: bounded reads and persisted-input validation, then stronger path/permission isolation and fault injection.
