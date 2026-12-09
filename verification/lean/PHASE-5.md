# Phase 5 — Fail-hard alpha-beta pruning

## Accepted Phase 4 baseline

Exact source `e61fab44d0bc4300bf8c18371806ca963e8dfc2d`: [Lean run 48257645696](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48257645696)
and [workspace run 48257645586](https://github.com/learn-rust-with-me/caro-lab/actions/runs/48257645586)
passed. Axiom audit covered 487 declarations under CaroVerify; 12748 generated
guards, four minimax Rust tests, two negative controls, Windows/Linux,
resolution, Cargo Audit and Gitleaks succeeded. Branch-specific extended
gates were skipped. Artifact 16262330133, GitHub-reported archive SHA-256
`03c0a2eda581aa3787a5c3d9c2d6c51bd81ac7084916bf8b9acf760ba2cf4489`.
The archive was not independently downloaded in this review.

## Contract and theorem scope

For every finite binary SearchTree t with exact Int leaves, and every
ordered window a <= b, the reference fail-hard alphaBeta returns
clip(a,b,treeValue(t)). When the exact value lies in the closed window,
the return value is exact. For strictly ordered windows a < b, a return
of a establishes treeValue(t) <= a (upper bound), and a return of b
establishes b <= treeValue(t) (lower bound). An interior value is exact.
At a = b the result is that endpoint, not a two-sided classification.
Reversed windows are outside the Lean value contract; the Rust reference
rejects them. Integer endpoints need no arithmetic increments.

The model returns a leaf-visit count with the value. Prove leaf visits
are at least one and at most the complete tree's leaf count; both cutoff
branches skip the right subtree. For strict windows, prove max/min
cutoff soundness. Reversing child order preserves the clipped value,
not necessarily visit count. These are logical statements about a
binary reference tree, not a claim about runtime cycles or production
fail-soft, negamax, PVS, Aspiration Windows, transposition-table bounds,
timeouts, variable branching, or the Rust implementation. No
dependencies or runtime engine changes.

## Executable checks

Independent sanity check of the proposed algorithm (JavaScript, not
Lean or Rust): 6055 trees of depth at most two, five leaf scores -2..2,
all 28 ordered integer endpoint pairs from -3..3. All 169540
value/range/bound/count cases passed, including 127750 with a strict
reduction in leaf visits. This enumeration includes equal windows and
does not establish a runtime speedup.

Rust reference example lean_alphabeta_fixtures generates four seeds,
128 trees per seed, eight windows per tree (4096 tree/window pairs),
two Lean guards per pair (value and visits): 8192 new generated guards,
20940 cumulative expected. Five Rust tests cover exact extrema/equal
windows, max/min cutoffs, an internal full-window cutoff, generated
metamorphic comparisons, and rejection of reversed windows. Integer
extremes and ties require no overflowing arithmetic. The explicit
full-tree min/max evaluator is an independent executable oracle.

```sh
cargo test --locked -p caro-engine --example lean_alphabeta_fixtures
cargo run --locked --quiet -p caro-engine --example lean_alphabeta_fixtures -- 17 > /tmp/CaroAlphaBeta-17.lean
cd verification/lean
lake update
lake build
lake env lean /tmp/CaroAlphaBeta-17.lean
```

CI retains the existing kernel and axiom allowlist, verifies exact case
counts and adds a positive/negative alpha-beta guard pair. A negative
control must fail with the expected guard error, not merely a missing
import. Phase 5 is source-complete pending exact-commit Lean and Rust CI.
Next: threat certificate verification, and subsequently TT/PVS/aspiration
contracts; no production-equivalence claim until the implementation
mapping is reviewed or extracted. No merge or release.

## Phase 5 CI repair

Exact candidate 3ca247c passed the Rust workspace baseline in run
48260180527 (Windows/Linux, resolve, Cargo Audit, Gitleaks; extended
gates skipped). Lean run 48260180504, job 148151789283 failed at
AlphaBeta.lean:28 in clip_high: split had already reduced the target
to b = b using hv; the following rewrite found no if expression.
Replace only that redundant rewrite with rfl. No change to any theorem
statement, executable definition, test count, axiom policy or toolchain.
The repaired commit requires new exact-commit Lean and workspace evidence.
Phase 6 is deferred until Phase 5 is accepted.

## Exact Phase 5 acceptance

On aa0a72e8708017ef7fe8cd8c30cb47fb2927d7a7, Lean run 48261800977
and Rust workspace run 48261801219 both completed successfully.
Kernel and axiom audit accepted 588 declarations; 20940 generated
guards passed (8192 new AlphaBeta guards), all five alpha-beta and
four minimax reference tests passed, and all negative controls
rejected the deliberately false checks. Windows/Linux, resolution,
Cargo Audit and Gitleaks passed; extended branch gates were skipped.
Downloaded artifact 16263148144: independently recomputed SHA-256
266883e9f3f3b0168310d79ba0ff6469c3e73975b959a215efeaa0b454f66e84
matched GitHub metadata and upload log. ZIP integrity and exact guard
counts were checked; FalseAlphaBeta.log contains the expected false
expression diagnostic. Phase 5 reference model accepted, not production
engine equivalence, desktop UAT or release approval.
