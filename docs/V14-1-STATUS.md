# V14.1 stability continuation

Implemented in source, not compiled in this environment:
* Human PvP/PvE checkpoint in data/session/slot0.json and slot1.json; monotonic generations, temporary file + sync + rename, fallback to previous valid generation. New game/mode changes or completed games clear active checkpoint via tombstone. A valid checkpoint is restored automatically; bot task restarts if necessary. One app instance per data directory. Power-loss durability is not guaranteed on every filesystem; fallback may restore an earlier state, including one preceding a new game if the latest tombstone is corrupted. The five-second clock checkpoint interval excludes time while app is closed.
* Shared history validation, duplicate ID filtering, partial-line separation, synced append for completed human and batch games. Invalid records remain on disk and diagnostics go to stderr. No multi-process locking or cross-file transaction. Legacy records without explicit terminal reason are validated conservatively. Self-play moves remain in existing JSONL logger.
* Canvas tactical badge for the last replayed move when its tactical audit is open/cached in app state. Uses colored vector circle + symbol from shared framework. Existing full SVG icons remain in analysis list. Deep Search Rating is not implemented.
* Four new regression tests for checkpoint validation, slot fallback, history result consistency, and corrupt-tail recovery/deduplication. Tests not run.
* Existing V14 CI and prior UI layout fixes retained. Engine and deep review algorithm unchanged.

## Acceptance checklist (not executed)
- cargo check --workspace --all-targets; cargo test --workspace; cargo clippy --workspace --all-targets
- Start PvP; play 6 moves; close app; reopen; verify board, turn and rule. Repeat with PvE when bot is thinking, and with user playing O.
- Play a timed match; wait >5 seconds; close; reopen; verify clock is near last saved value, not charged for closed duration.
- Test Swap2 phases at 3 and 5 moves. Verify color selection and turn ownership after resume.
- Complete match; reopen; confirm no completed game is resumed. New game clears checkpoint. Test switching to self-play.
- With app closed, corrupt newest checkpoint slot and confirm fallback to older valid slot. Back up data first.
- With app closed, copy a completed history line twice and add malformed line; reopen; verify only one match shown and malformed line remains on disk.
- History > Tactical analysis > choose X/O move; check badge in cell corner. Deep review > replay before move; confirm arrow remains functional.
- Run at 1024x768 and 1440x900, both themes; verify no scrollable panic.

## Still open for V14
Full Renju/Swap2 conformance, full design framework, engine crate decomposition, transactional history/storage and multi-process safety, integration/runtime verification, profiling, VCF/VCT, self-learning. No benchmark or compile-success claim. The project uses the same experimental Renju rules as V14. Do not use as an official Renju arbiter.
