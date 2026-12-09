# Feature Specification: V14.39 Phase 2.3 — Persistence Controller

Branch: dev/v14.39-architecture-ui
Baseline: e27f69a55089cbefbaca11498c775fb6758a0099
Status: implementation pending strict CI.

## Requirements

- FR-001: Move the pending completed-history record, saved preferences,
  saved session and their retry/checkpoint timestamps to a private
  PersistenceController. Keep live preferences, game state and batch
  checkpoints where they already belong.
- FR-002: Extract startup restoration, record construction/commit,
  pending-history retry, normal autosave and final shutdown flush from
  main.rs. Preserve the exact completed-match JSON schema and fields,
  canonical duplicate lookup, existing persistence paths and two-slot
  formats.
- FR-003: Preserve normal ordering: history retry before ordinary
  update; failed pending history blocks ordinary updates and autosave.
  Normal autosave attempts preferences before session. Structural
  session changes (including removal/tombstone) save immediately;
  clock-only updates wait five seconds. Settings failure backs off
  five seconds; session structural failure remains immediately eligible.
- FR-004: Final shutdown retains the existing drain and lock contract,
  bypasses autosave timers and flushes in history -> session -> settings
  order. Successful writes advance saved state; failure retains data
  and prevents close. Subsequent flush retries only outstanding writes.
- FR-005: Add a private Store boundary with a production adapter using
  existing storage/session/preferences APIs, and a fake for deterministic
  unit tests. No new disk layout, dependency, async writer, queue or
  transaction protocol. I/O remains synchronous in this refactor.
- FR-006: Preserve history refresh guards and startup restore/worker
  behavior. Do not merge V14.38, alter engine or ratings, add CPU quota,
  change version, open PR or publish. Strict locked Windows/Linux CI,
  audit and Gitleaks required for exact new HEAD.

Acceptance: state and write policy centralized; deterministic fault
injection proves pending record retention, retry cadence, clock versus
structural save, tombstone and final flush ordering; existing tests and
exact-head strict CI pass. Desktop write latency and recovery on actual
hardware are later acceptance; no claimed speedup.
