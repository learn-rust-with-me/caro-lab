# Feature Specification: V14.39 Phase 3.2 — Filesystem security, first slice

Branch: dev/v14.39-architecture-ui
Baseline: 5260996f709c2708d3a3f61e66411dec84f17102

- Reject explicit CARO_DATA_DIR containing parent traversal; preserve normal absolute override and existing portable/workspace resolution.
- Before taking the project lock, reject existing symlinks, Windows reparse points, wrong-kind or special files at the root, lock, managed directories, fixed session/settings slots and known SQLite paths/sidecars.
- Apply the same best-effort checks before JSONL append/history reads and SQLite open for the history store, catalog and scratch index. Keep direct root-relative GUI history index path.
- Reuse existing maintenance plain-file validation. Do not recursively traverse the whole data root, rewrite existing data, alter schemas, introduce dependencies, or change lock semantics.
- Threat boundary: trusted operator-selected root and ancestors, project-lock cooperating writers. Path checks are non-atomic; concurrent hostile replacement, ancestor aliases, hard links, permission isolation and all remaining checkpoint paths are not solved. Windows reparse validation uses existing metadata check; symlink regression tests are Unix-only.
- Retain engine internals, no player move grading, no deletion of historical data. Exact-head Windows/Linux strict CI required.

Acceptance: ordinary paths still work; malformed paths and Unix linked lock/root/JSONL/SQLite fixtures fail without modifying outside sentinels. Real Windows reparse UAT and stronger filesystem containment remain pending.
