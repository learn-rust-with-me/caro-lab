# V14.6 — Quality gate and incremental hashing

## Implemented (source only)
- Search computes root Zobrist once and passes incremental XOR keys to children. Full board/side collision verification remains intact. Search limits and evaluation unchanged. Engine checkpoint version remains unchanged because this is intended to be behavior-preserving; equivalence must be tested before production use.
- Added hash equivalence regression test for a sequence of alternating moves.
- Projection index now reads JSONL one line at a time instead of allocating the entire file string. Key sets remain in memory; journal replay itself is not streaming.
- Windows PowerShell quality gate checks all targets, runs tests and Clippy, exports benchmark CSV. CI matrix adds Linux. Clippy warnings are advisory, not fatal unless Clippy itself fails.

## Not verified
No Rust compiler or Cargo available in this environment. No compile, runtime, benchmark, or unit-test pass is claimed. No measured speedup is claimed.

## Remaining scope
Renju recursive rules, full Swap2, incremental evaluation, streaming journal resume, selfplay crate, CPU/RAM limits, full transaction recovery, modal/toast, DPI/accessibility, SQLite, backup UI and secure API key storage remain pending. Run quality-gate.ps1 before proceeding to V15. Manually test all screens, resize, recovery after interrupted batch, and legacy data using a copy of the data directory.
