# Phase 6B.3.2 — Actual Expert VCF/VCT output mapping

Status: accepted on isolated branch, not merged into integration/lean4. Expert engine baseline
48b9ff42e318bdd798fd3a905d77e12db02d533d (Rust workspace run
48254293743 passed). Formal-only files and candidate bridge copied
from df67aa6af08502b04ee0bca9a5e62daed0e8b604, which passed exact CI and was promoted to integration/lean4. The Expert branch was not merged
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

## Acceptance record — 6B.3.2
Exact commit df2b68c5118e311b2d1ac9681babfee8e3f761e6: Lean run
48270901522 and Rust run 48270900635 succeeded. Kernel, 916 audited
declarations, all 21090 generated guards including 17 Expert guards,
four Expert unit tests, Linux/Windows, dependency audit and Gitleaks
passed. Artifact 16267092329, 165323 bytes, reported digest
sha256:ae0ec0fe8f8b31878196c21ce2cf4e7e78f3212e19631bf6ee78a0050bd09a53.
Metadata verified, not independently downloaded/hashed. Conditional
UAT, V14.38 stress/benchmark/hosted acceptance and release jobs skipped;
not counted as passes. Shared source df67aa6 promoted to integration/lean4.
Expert-specific adapter and packed TT remain on compatible Expert branch;
this acceptance document is compatible with both branches. No cross-branch
engine merge or master merge. Phase 7B will target its packed TT.
