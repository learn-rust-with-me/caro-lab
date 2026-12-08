# CARO LAB Studio design system

Manual adaptation of UI UX Pro Max public workflow; CLI unavailable (DNS).

- Desktop competitive game, dark analytical dashboard.
- Background #0C121C, surface #141E2D, border #2C3C50, text #E8EFF7, muted #9BAEC4, accent #2DD4BF, opponent #FB7185.
- Navigation: Arena, Self-play, History, Analytics.
- Square 36px board cells; X/O centered; retain coordinates and tactical markers.
- 8/12/14/20px spacing, 10px panels, explicit textual state.
- No fake progress indicators; headless runner shows actual status.
- Desktop target 1440x900; small-window layout not yet validated.
- Preserve engine, opening book, paired matches, daily JSONL files.

## V8 layout
- Wide: settings and move log side by side; compact: stacked right rail.
- Board cells scale with available window dimensions (18–55 logical px).
- Toolbar fixed height 42 logical px; selected and disabled controls differentiated.
- Manual QA required at 1440x900, 1280x800 and 1024x768, including replay and self-play.
