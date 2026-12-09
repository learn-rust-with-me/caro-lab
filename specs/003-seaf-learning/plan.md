# Plan

Keep the existing evidence schema and engine API. Add a controller under registry, canonical board-state identity for reservations, a registry lock, and a cooperative guard using the existing Caro self-play memory thresholds. Use deterministic fixed seed schedule; skip only reserved seeds or overlaps, count skips against round budget. Record a worst-case game charge before starting each experiment. Use existing audited outcomes to stop on patience; never adapt candidates from holdout results. Stop after first candidate holdout exposure at level 3. A candidate awaiting review still requires explicit registry approve.

Verify budget limits, no-play budget exhaustion, session reservation, lock exclusivity, expired deadline, board equivalence, uncertain level-three exposure and existing registry replay tests. Existing CI remains required on both Windows and Linux. No genuine strength result claimed.
