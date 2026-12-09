# CARO LAB Constitution

## I. Rule fidelity
All moves pass caro-core legality and win detection. A heuristic must never certify a forbidden move or a false win. Preserve Free, Blocked, Exact and Renju behavior and Swap2 opening semantics.

## II. Bounded offline execution
No network or AI API at runtime. Search runs outside the Iced UI thread; deadlines, cancellation and node/memory budgets are mandatory for interactive expert search. Never claim a completed depth that was not completed.

## III. Replay integrity
History remains read-only, bounded by the existing index and independent of the live match. Validate move indices, duplicates and rule semantics. Never silently overwrite a stone or mutate history during playback.

## IV. Evidence-first quality
Unit and integration tests, locked builds, Linux and Windows CI, security gates, tactical benchmark and manual UI acceptance precede merge. Report pending tests honestly. Keep previous engine for batch/self-play compatibility.

## V. Design coherence
Use existing Iced design tokens and UI UX Pro Max principles; board-first layout, text plus shape, clear focus and disabled states, no rating or evaluation in replay.

Version: 1.0.0 | Feature branch: feat/001-deep-bot-replay
