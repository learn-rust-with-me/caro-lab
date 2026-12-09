# Implementation plan

## Technical context
Rust workspace, existing Iced canvas, caro-core rules, caro-engine cached scores and legacy Minimax, SQLite history catalog with bounded 50-match pages. No new runtime dependencies or lockfile edits.

## Design
1. Add independent expert module for PvE level 3: cached tactical window ranking, explicit legal winning-cell detection, mandatory defense before width limit, selective iterative alpha-beta to 15 ply, bounded transposition table, terminal distance, deterministic ordering, deadline and node budget. A forcing-four proof pass may search narrow tactical lines before broad search. Never conflate target depth with actual completed depth.
2. Keep baseline choose/choose_profile for self-play and levels 1/2. Iced spawn_blocking routes only human-vs-bot expert to new engine; abort obsolete searches on new board/undo/time expiry. Return a legal fallback on budget exhaustion.
3. Add replay model validated from existing JSON moves. Add independent history selection/ply state, reset selection after page install, show newest final board. Add read-only canvas and recent moves, first/prev/next/end/slider, no ratings. Keep analytics separate.
4. UI UX Pro Max adaptation: existing MASTER tokens, page override, board-primary visual hierarchy, accessible label and controls, responsive stacked layout where necessary, bounded match selector.
5. Run existing CI and add focused regression tests; benchmark achieved depth and strength before release.

## Constraints and decisions
Master is baseline; outstanding Rules Engine PR #3 is not merged. Spec Kit and UI UX Pro Max CLIs are not installed and local DNS blocks GitHub; use their documented workflows/templates manually via authenticated repository connector. This is not a CLI-generated scaffold. No new dependencies. UI visual checks and benchmark remain acceptance gates.

## References
- https://github.com/github/spec-kit — Specify, Plan, Tasks, Implement, Converge.
- https://github.com/nextlevelbuilder/ui-ux-pro-max-skill — design-system master plus page override, visual hierarchy, accessibility and pre-delivery checklist.
