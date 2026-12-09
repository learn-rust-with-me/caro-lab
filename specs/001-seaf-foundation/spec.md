# SEAF v0.1.0 — Controlled self-improvement

## Problem
Caro Lab already produces diverse self-play data but does not independently select better engine profiles. The first SEAF vertical slice automates candidate generation, evaluation and review proposals without modifying the live engine.

## User stories
- As an operator, I can start an offline reproducible improvement experiment from a bounded baseline profile and seed.
- As an evaluator, I can compare both colors on the same openings under the same search level and deterministic tie-breaking.
- As a reviewer, I can distinguish training selection from an untouched holdout evaluation, inspect every game and reject incomplete or unsafe evidence.
- As a maintainer, I can run the experiment without an API key or extra dependencies, and the live game stays unchanged.

## Acceptance criteria
- Four bounded neighboring variants, excluding out-of-range candidates; deterministic ordering.
- Each training opening is shared across candidates; one selected variant alone uses the separate holdout pool. No identical ordered openings under rotations/reflections across the split.
- Illegal moves or missing moves fail the experiment; no promotion from partial results.
- Held-out review requires level 3, at least 32 completed pairs, score at least 55%, paired sign-tail screen at most 0.05, and basic tactical checks. Passing permits human review only.
- Evidence in a new directory: manifest, completed pair journal, final report. Existing files are never overwritten.
- No production writes, subprocess execution, network requests, credentials, merge, deployment or automatic policy changes.

## Non-goals
Full autonomous coding agent, LLM integration, new search algorithm, GUI, cross-rules calibration, cryptographic evidence signing, automatic deployment, permanent model promotion, crash resume and proof of Elo improvement are later phases.
