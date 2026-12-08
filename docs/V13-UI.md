# V13 — Arena UI refinement

Based on the V12 layout hotfix and user's 1440 x 930 screenshot. UI UX Pro Max public methodology: https://github.com/nextlevelbuilder/ui-ux-pro-max-skill. CLI unavailable (DNS failure); manually applied hierarchy, consistent components, spacing, state feedback and layout checks.

- Shared control style for SVG/text actions; full-width navigation and equal-width toolbar.
- Dark/light-specific action colors, teal selection, subdued disabled state.
- Stronger X/O vector marks, no double grid outlines, last-move border retained.
- Explicit turn indicator and status above board, narrower settings and log, revised board size budget.
- Difficulty as three visible choices; existing behavior (changing settings starts a new game) retained.
- Independent wide-mode scroll regions, fixed-height tracker in compact mode. No new nested Fill content on the scrolling axis.

Not validated: Rust compilation, actual rendering, keyboard focus traversal, small windows, OS scaling. Check at 1440x900, 1366x768, 1280x800, 1024x768, both themes. Confirm game controls, replay, self-play and review remain usable. Very small windows may still overflow. No changes to game engine or history schema.
