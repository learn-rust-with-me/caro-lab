# Feature Specification: V14.38 Phase 7 — Graceful Shutdown & Search Cancellation

Feature: 005-v14-38-graceful-shutdown
Branch: dev/v14.38-rules-resource
Status: source implementation pending exact-head CI.
Owner continuation: no CPU quota, no new PR, no master merge.

## User stories
- US1: Closing the GUI window during any match, batch, review or history
  refresh requests a safe stop; the application stays open while work drains.
- US2: Stop, undo and new match cancel stale bot searches in all difficulty
  levels and watched self-play. A cancelled result never becomes a move.
- US3: On exit, persist pending completed history, latest session/clock
  and preferences under the existing exclusive project lock. A write
  failure keeps the window open and retries; no automatic force-exit.
- US4: Display shutdown progress and the reason for a blocked exit.

## Requirements
- FR-001: Intercept Iced 0.13 window close requests with automatic close
  disabled. Close explicitly only after successful drain and final saves.
  Repeated close requests are idempotent.
- FR-002: On first close, freeze game clock and normal message processing;
  cancel current bot, batch (including memory recovery) and review.
  Disable automatic next watched game. Ignore late game/UI completions.
- FR-003: Track all five async job types (bot including watch delay,
  batch, deep review, history snapshot, cloud coach) via RAII work tickets.
  Ticket lifetime for spawn_blocking must be inside actual blocking
  closure, not merely the async join handle. Pending futures release
  tickets if dropped; running blocking work remains counted.
- FR-004: Keep the window and project lock until all tickets released.
  Retry pending history, session and preference persistence if needed.
  On failure, retry at most once per five seconds without losing data.
  No hard forced deadline, process kill or early lock release.
- FR-005: Route watched and basic/advanced/Swap2 bot searches through
  existing controlled API as well as Expert. Stop/epoch changes signal
  cancellation, reject stale completion. Legacy API returns no move on
  cancellation (not merely a fallback). Deadline-only fallback retained.
- FR-006: Do not change search limits, legal moves, deterministic batch
  choices when uncancelled, schema, dependencies or checkpoint version.
- FR-007: Add deterministic tests for work tickets, repeated close,
  pending/stale work, retry gate, cancellation and close message isolation.
  Run locked strict CI on Windows/Linux. Real desktop close-during-work
  tests and latency measurements remain Phase 8 acceptance.

## Out of scope
OS forced kill/power loss recovery beyond existing checkpoints, guaranteed
bounded exit under a stuck OS disk call, hard CPU/RAM quotas, network coach
protocol changes, release/merge. Cloud coach retains its existing 30-second
HTTP timeout; history scan is drained rather than forcibly interrupted.
