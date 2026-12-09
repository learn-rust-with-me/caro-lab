# Phase 6B.3.2 — Actual Expert VCF/VCT output mapping

Status: source candidate, isolated branch. Expert engine baseline
48b9ff42e318bdd798fd3a905d77e12db02d533d (Rust workspace run
48254293743 passed). Formal-only files and candidate bridge copied
from df67aa6af08502b04ee0bca9a5e62daed0e8b604, which remains a separate
candidate until its exact CI passes. The Expert branch was not merged
into integration/lean4. Existing Expert and legacy search implementations
are unchanged; no dependency changes. Different caro-core blobs require
the complete previous differential suite again.

The opt-in search_expert_with_witness API replays the full history under
a fixed rule, calls the actual search_expert implementation, then
constructs a separate candidate-bound witness for the returned move.
Engine limits and witness limits are separate; both use the same
optional cancellation/deadline. ExpertResult.proven_win is diagnostic
and never promoted to a verified win by itself. A zero witness budget
must return Unknown even if the Expert solver reports a positive proof.
An invalid history must not call the engine. No default behavior change.

The fixture executes real immediate, VCF and VCT Expert outputs from
legal Free prefixes. For the VCF and VCT cases, require proven_win and
positive proof_nodes so an ordinary heuristic fallback is not accepted
as solver output. Require the reconstructed 1/3/5-ply witness to match
exactly the returned candidate, and pass it to the existing Lean
root-binding verifier. Retain solver limits, proof_nodes, result flag
and witness nodes as comments in generated fixture; CI provides exact
commit provenance. Negative controls cover root/horizon/history,
Renju forbidden move and defender counterwin; cancellation and
zero witness budget are separate Rust tests.

Four Rust tests, seventeen new generated guards, cumulative expected
21090. All previous proof and differential checks retained. This is
finite positive evidence for selected actual solver outputs, not a
proof that every Expert flag or production search is sound. The
builder reconstructs the strategy; it does not prove equivalence of
the solver's internal threat reductions. No TT formal equivalence,
Swap2, runtime Lean integration, or master merge. Review both isolated
candidates and branch alignment before promotion.
