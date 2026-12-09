# SEAF v0.3.0 — bounded continuous self-learning

## Goal
Automatically schedule several controlled profile experiments against the current experimental Champion, stop using prior verified failure memory, and prevent validation-set recycling across registered runs.

## Acceptance
- Fixed seed schedule with at most 16 attempted rounds, 4096 worst-case games, 86400 seconds, and explicit patience.
- Every started round reserves its conservative game cost before play. No new round starts above budget.
- A generation's verified no-training-improvement count at the selected level persists across sessions and triggers patience.
- Registered runs reject overlapping four-ply board states under all eight board symmetries and same-color permutations, even if earlier runs were incomplete. Malformed reservations block new runs.
- Level three permits at most one known or uncertain holdout exposure per generation through v0.3 registered commands; completed no-training-improvement experiments can continue. Do not reuse a failed holdout to tune candidates.
- Session plan, append-only events and final stop report; explicit review of candidates. No automatic profile installation.
- Single cooperative registry lock; existing v0.2 registry data readable. No lockfile or production engine changes.
- Cooperative time and memory pressure check before/after search, same normal search level for both profiles. Partial game not scored.

## Limits
No hard CPU/RAM quota, OS-level termination or crash resume, no cryptographic attestation, no separate evaluator, no independent externally controlled dataset. Existing historical approvals are not retroactively revalidated for overlap. Legacy standalone CLI remains unregistered and is not covered by this protocol.
