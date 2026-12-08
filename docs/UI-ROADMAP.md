# V9 UI delivery (uncompiled)
- UI-05 Canvas: implemented source, hit-test unit test.
- UI-06 SVG: one embedded board icon; full icon library pending.
- UI-07 native difficulty pick list; custom dropdown pending.
- UI-08 selected buttons remain; reusable segmented control pending.
- UI-09 light/dark palette and canvas, visual QA pending.
- UI-10 collapsible settings, modal and staged configuration pending.
- UI-11/12 live batch dashboard: atomic counters, completed matches, current match, ply, duplicates. No fake progress.
- UI-13 Elo chart range selection (16/32/64); hover and chart drill-down pending.
- UI-14 Ctrl+N, Ctrl+Z, Escape; verify keyboard conflicts on Windows.
- UI-15 English headings/navigation only; full localization pending.
- UI-16 existing common UI helpers retained; standalone design framework pending.
Engine P2 remains separate and is not implemented in this UI release.
Build: cargo check; cargo test; cargo run --release.

## V10 status

- UI-06: seven embedded SVG icons applied to sidebar and match toolbar; not a full library.
- UI-13: Elo line chart with hover and click, tactical per-match audit and replay selection implemented in source.
- UI-16: independent reusable workspace crate implemented in source.
- Runtime acceptance pending cargo check/test and Windows GUI QA.
