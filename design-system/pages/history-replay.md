# History replay — page override

Based on CARO LAB Studio MASTER and UI UX Pro Max public design-system workflow (manual adaptation, CLI unavailable).

- Pattern: board-first analysis workspace, not a data table. Largest panel is 15×15 board with coordinates and X/O; last move outlined amber. No evaluation annotations.
- Secondary: compact match selector, metadata and recent up to 8 moves. Replay opens at final recorded position. Show ply count, first/previous/next/end and seek slider. Disabled controls at bounds, empty/loading feedback.
- Reuse MASTER surface, typography, dark/light tokens, 8–16 logical-pixel gaps and accessible text; X/O distinguished by shape as well as color. No decorative charts or unrelated metrics.
- Separate board from live match and keep read-only. Pagination changes selection to newest record on page. Never expose invalid move as playable.
- QA: 1024×768, 1280×800, 1440×900; check contrast, clipping, keyboard focus, selected and disabled controls, corrupt/empty record, navigation while live match continues.
