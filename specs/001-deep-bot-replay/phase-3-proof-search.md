# Phase 3.0 — Experimental bounded proof-number search

## Scope
A separate opt-in analysis API for proving an attacker win, not part of the playing engine. Free and Exact only; Blocked and Renju return Unknown. Do not use a selective proof as evidence of a forced loss. No new runtime dependencies, UI or storage changes.

## Design
- Explicit AND/OR tree: attacker OR nodes use minimum proof number and sum of disproof numbers; defender AND nodes use the inverse. Expand the most-proving available frontier. Finite depth 15, default 8192 and absolute 32768 allocated nodes, optional cancellation/deadline.
- At attacker nodes, at most 12 ordered candidates are retained; omitted moves prevent a complete disproof. At defender nodes, enumerate every legal reply, except a sound immediate-win reduction for Free/Exact when the defender must occupy the attacker's sole winning cell. If the defender can win immediately, reject the attack. A resource-limited frontier remains unresolved.
- A proved result carries root move and a worst-case upper bound on plies. Unknown has no recommended move or depth. A numerical disproof of the bounded proposition is not a claim that the attacker must lose the game.
- No integration into expert::choose until independent proof verification, strength ablation and strict source acceptance. VCT remains an experiment with parity against VCF.

## Acceptance
Immediate and three-ply proofs, exhaustive one-reply verification, counter-win, depth/node exhaustion, cancellation, unsupported rules, omitted-move disproof protection. Diagnostic benchmark for Free/Exact; report actual result including Unknown. Expand tests for deeper proofs and independent certificate replay before enabling the solver in gameplay.
