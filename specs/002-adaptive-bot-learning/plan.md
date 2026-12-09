# Implementation Plan: Adaptive Expert Bot

**Spec**: spec.md | **Baseline**: cf6b80969503a7549d32642b32ed496b258a8c7b

## Technical context
Rust workspace and Iced 0.13; existing caro-engine Profile, choose_controlled, Rule and opening Plan. No new dependencies or lockfile changes. Use caro-selfplay for training and persistence, root application for integration. Keep existing journal and dataset contracts untouched.

## Constitution check
Legal moves validated by engine/core, no source self-modification, existing data lock; bounded one-worker evaluation; independent holdout; explicit opt-in; tests and pending evidence documented.

## Design
- `caro_selfplay::learning`: weight/state types, candidate mutation, pairing, evaluator, gating, bounded two-slot read/write, recovery and unit tests.
- `src/selfplay.rs`: execute learning after completed batch or explicitly, with cancellation and progress.
- `src/main.rs`, `src/preferences.rs`, `src/arena_view.rs`: persist opt-in, trigger tasks, show champion and training status, apply champion to level 3 PvE only.
- `data/settings/adaptive/`: separate rule/no-center folders; not tracked. Save new generation only when validation succeeds. Persist rejected attempts for subsequent mutation diversity. Two-slot write retains the previous valid state after a torn write.
- Screen and holdout stages use disjoint deterministic seed domains. Both sides use identical level and tie-break seed policy. Opening book is experimental. Rule/no-center-specific evaluation avoids mixed populations.

## Verification
Unit tests for gating, data recovery, mutation and cancellation; workspace CI; manual start/stop, opt-in, restart, and real release-mode paired games. Do not merge without evidence. Existing baseline CI may report formatting/lint advisory; strict gate required before acceptance.
