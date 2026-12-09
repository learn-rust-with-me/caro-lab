# SEAF v0.2.0 — Persistent Memory & Experiment Registry

## Objective
Persist experiments, unsuccessful candidates, and a review-only lineage of experimental bot profiles across process restarts.

## Acceptance criteria
- Initialize a new revision-scoped registry at the default 100/100 profile.
- Each seed is reserved by exclusive directory creation before play; incomplete runs consume their seed.
- Run from the current experimental champion; reserve generation, revision, and budgets.
- List every experiment with verified, incomplete or invalid status and reconstructed training/holdout results.
- Verify manifest, expected deterministic paired records, legal move replay, winner, score, selection and report. Reject truncated, extra, missing or inconsistent records.
- Only a verified current-generation level-three gate pass may create the next experimental generation via explicit approval. Reject stale experiments and existing generation records. Future runs start from the latest approved profile.
- No production profile writes, automatic merge, network, tokens, or source changes. The reviewer is an operator label, not authenticated identity.
- Preserve v0.1 standalone CLI and Cargo.lock.
