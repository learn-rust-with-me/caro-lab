# Phase 6B.3 — Engine mapping

## Baseline and scope
Phase 6B.2 ebda76c passed exact Lean and Rust CI and was promoted. See
PHASE-6B2.md for evidence. The integration baseline and master engine
contain choose/choose_controlled, ranked, incremental scores and
minimax/alpha-beta. The actual Expert VCF/VCT Solver is on the divergent
dev/v14.38-rules-resource at 48b9ff42e318bdd798fd3a905d77e12db02d533d
(crates/caro-engine/src/expert/proof.rs). No unrelated merge or import of
its engine changes is performed.

## Phase 6B.3.1 — Candidate bridge (accepted)
The new certification module is opt-in; choose and choose_controlled
implementations remain byte-for-byte unchanged. The API accepts a
specific candidate and replay history under a fixed rule, attacker and
opening restriction. It uses real core legality/win and baseline ranked
attack ordering, and enumerates every legal defender action. It attempts
odd exact-length horizons up to nine plies, with a shared cap of 250000
state entries and maximum attack width 24, cancellation/deadline
checks. Board copies avoid modifying engine state. Hints are only
ordering aids. Successful child attack menus are unioned at each layer;
all legal defender states must still be independently checked. A witness
is not a proof verdict; Unknown is never loss. This selective,
exact-length builder is incomplete, and node caps are not time bounds.

Lean verifyEngineMove binds the root to exactly the supplied candidate;
verify_engine_move_sound concludes that the move is legal at a replayed
ongoing attacker turn and the resulting position has a bounded winning
strategy. The continuation cannot replace the chosen root. The theorem
is relative to the model, not a refinement proof of Rust search.

Fixtures call actual choose at level 1 on legal immediate, open-four
VCF and crossing-threes VCT roots, build witness without hardcoded
attack menus, and export continuations for independent Lean evaluation.
Negative controls cover horizon, occupied root, malformed history,
Renju forbidden root and defender counterwin. Four Rust tests and 17
generated guards are required (21073 cumulative). Existing checks and
axiom allowlist remain unchanged. No new dependency, data write,
default bot or master change. Exact candidate CI required.

## Phase 6B.3.2 — Expert mapping (accepted separately)
Integrate actual Expert search outputs on compatible V14.38 source
without importing unrelated production changes into integration/lean4.
The existing solver returns a root move, not a complete certificate.
Build/retain a candidate-bound witness or instrument its proof
recursion, check all legal replies independently, and distinguish
heuristic proven_win from Lean-accepted evidence. Capture exact source,
rule, history, solver limits and cancellation status. A failed or
exhausted witness never proves the engine move loses.

Phase 7A builds on the accepted legacy engine candidate separately from the isolated Expert candidate. See PHASE-7.md for exact limits and acceptance requirements.

## Acceptance record — 6B.3.1
Exact commit df67aa6af08502b04ee0bca9a5e62daed0e8b604: Lean run
48270420942 and Rust run 48270422142 completed successfully. Kernel,
916 audited declarations, all 21073 generated guards, four mapping
unit tests, Linux/Windows, dependency audit and Gitleaks passed.
Artifact 16266989539, 164516 bytes, reported digest
sha256:eaf2a743af3fb3736c3ea45060f2fe51814bada972f0f650117f397ffd6c1727.
Metadata verified; archive bytes not independently downloaded/hashed.
Fast-forward promotion from ebda76c to df67aa6 verified after both
mapping candidates passed. No force update or master merge. Conditional
UAT/release jobs skipped; not counted as passes. See
[Expert acceptance](PHASE-6B3-EXPERT.md) for the isolated candidate.
