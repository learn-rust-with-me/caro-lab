# V14.27 hotfix 2
- PvE move-rating display filters by human color (X or O); PvP displays both. Internal evaluation still calculates both sides for the position bar/chart. The last human rating remains after the bot replies. Swap2 first five plies are excluded conservatively because authorship is not recorded separately.
- Canvas uses vector geometry for all ten rating icons, rather than Unicode glyphs. The journal continues using embedded SVGs. Recommendation arrows only appear when the rated move is the last actual move and the destination is empty.
- Position score and human move quality are displayed separately. The terminal result replaces the numeric sentinel when a winner exists and evaluation is current.
- Preserves previous E0507 fix, dependencies, checkpoint schema and 8 GB RAM profile.
- Added ownership tests; Rust compiler unavailable in packaging environment, so compile and runtime are not verified.
