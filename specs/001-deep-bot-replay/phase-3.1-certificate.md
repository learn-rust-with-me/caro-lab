# Phase 3.1 — Independent certificate verification

## Requirement
A positive PNS result must be independently replayable from the original board. The verifier must not access the search tree, heuristic score, cache or proof-number calculation. Only Free/Exact are supported.

## Strategy format and checks
An Attack records a legal attacker placement. None for defenses means that exact placement wins. Some contains explicit legal defender replies and recursive attacker continuations. Enumerate every legal defender move independently, reject immediate defender wins, reject duplicate or illegal explicit replies, and directly verify an immediate legal attacker win for every omitted reply. Nonterminal root and depth limit required. Return the worst-case number of plies; no legal defender move without a win is not a proof.

## Resource model
Depth <=15. Verifier defaults to 1M logical checks and hard cap 2M; shared caller deadline and cancellation. Verification counts are separate from PNS allocated nodes. Any malformed, unproved or interrupted certificate returns Unknown; no move is returned. Match the verifier's bound and root move with the PNS claim before publication.

## Acceptance
Independent manual and search-generated 3/5-ply certificates, omitted reply corruption, duplicate/illegal moves, defender counter-win, resource exhaustion and unsupported rules. Existing playing engine unchanged; PNS still experimental. Verify strict source and regressions before considering a controlled opt-in integration; no guaranteed strength claim.
