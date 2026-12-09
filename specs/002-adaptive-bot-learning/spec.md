# Feature Specification: Adaptive Expert Bot

**Branch**: feat/002-adaptive-bot-learning
**Status**: Draft; pending verification
**Input**: Bot should autonomously become stronger over time.

## User stories and acceptance scenarios

### US1 (P1): Train and upgrade an expert bot
As a player I can run a learning cycle from the offline self-play dashboard, or enable automatic learning following a successfully completed offline batch. A cycle proposes a bounded mutation of the incumbent attack/defense weights, runs actual games and saves the new champion only if the independent comparison passes. A rejected or interrupted candidate never replaces the champion.

### US2 (P1): Play against the improved bot
When I play Very Hard, the application uses the learned champion for the selected rule and first-move restriction. Missing, invalid or incompatible state falls back to the built-in balanced profile. Lower difficulties, Swap2, existing recorded games and deterministic self-play checkpoints are unaffected.

### US3 (P2): Control and inspect learning
I can enable/disable automatic learning (persisted), start a cycle without a batch, stop the worker, and see generation, attempt, weights and latest outcome. Training runs offline without a network credential.

## Functional requirements
- FR-001: Independently store rule/no-center-specific champion and attempt metadata, using bounded parameters and a versioned two-slot recovery format.
- FR-002: Generate one deterministic candidate per attempt (bounded mutation); run paired games with same opening and swapped candidate colors, using level 3 for both.
- FR-003: Screen with 4 pairs, then test with 8 independently seeded holdout pairs. Require at least 60% points in each stage and holdout wins in both colors. Draw = 0.5 points. Reject invalid/unfinished games, cancellation, memory pressure or deadline. No guaranteed improvement against humans is claimed.
- FR-004: Retain the incumbent after rejection or abort; do not touch training data/history or rewrite application code.
- FR-005: Provide opt-in automatic learning after completed offline batches, and standalone learning in the same dashboard; do not start automatically on application launch.
- FR-006: Respect process data lock, one worker for learning, existing engine node budget, 30-minute cycle deadline and Stop control.
- FR-007: Use champion in Very Hard PvE for supported ordinary alternating rules, not Swap2; retain existing fixed plans for reproducible legacy self-play.

## Success criteria
SC-001: Deterministic unit tests cover mutation bounds, points, both-color gate, distinct stage seeds, corrupt slot fallback and cancellation; actual-engine acceptance is separately recorded.
SC-002: No unverified or partial candidate can become champion; state survives restart and recovery.
SC-003: Existing test suite and security gates pass on Linux and Windows before merge. UI smoke and actual strength evidence remain required.

## Scope boundaries
This is evolutionary parameter optimization, not a neural network, MCTS or guaranteed unbeatable bot. No online learning from human games in this increment. A higher measured score is an estimate, not proof of universal strength.
