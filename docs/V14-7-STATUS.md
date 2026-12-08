# V14.7 - Incremental evaluation and move ordering

Based on V14.6. The desktop package is 0.14.7. Engine checkpoint version stays 0.14.3 because the intended ranking and evaluation semantics are unchanged; equivalence still needs Rust test verification.

- Cache hypothetical attack scores for both sides on empty cells.
- Refresh the changed cell and empty cells on its four lines after make/undo. Other cells cannot have their directional scores affected. Legality is NOT cached; Renju legality is evaluated on the live board.
- Select top K with partial selection, then sort just that prefix using the existing total ordering (score, seeded tie break, cell index).
- Leaf evaluation reuses cached scores; cancellation restores the board and cache before propagating None.
- Add cache/full recompute comparison across all four rules and make/undo, plus partial/full sort equivalence. Extend budget cancellation test.
- Keep node budget, branching width, weights, rules, storage formats and UI unchanged.

Not measured: runtime speedup, full workspace compilation, tests, GUI. Rust toolchain unavailable in authoring environment. The cache refresh scans entire affected lines, so this is not O(1) board evaluation. Benchmark before claiming a speedup.

Run `cargo test -p caro-engine`, then `powershell -ExecutionPolicy Bypass -File scripts/quality-gate.ps1`. Compare benchmark CSV with V14.6 on the same machine. Back up data before upgrading. Remaining: full Renju/Swap2 verification, self-play resource limits, streaming resume, parallel self-play, VCF/VCT.
