# SEAF consolidation and integration acceptance

Status: DRAFT / review only. No production merge or release is authorized.
This phase consolidates the existing stacked PRs without discarding master's
independent Lean 4 work. It is not a claim of full system verification.

## Reconciled ancestry

- Common ancestor: cf6b80969503a7549d32642b32ed496b258a8c7b
- Master snapshot: 62a48cb53e5d3eff2f1acce2f132e5fe59049c6f
- SEAF security-hardening head: 432e26f0df64d67517b30952a6dbc3b5bab622ab
- Integration merge commit: 3a2848270823b064fc3a182bbe8d6933b0c8f3e3

GitHub compare reported 34 SEAF-only commits, 7 master-only commits, 161
SEAF changed paths and 20 master added paths, without overlap. The
integration merge commit has both parents and reuses the exact master
file blobs for the 20 Lean 4/Rust fixture additions. Comparison against
SEAF shows only these 20 additions, no modification or deletion; comparison
against master shows 161 SEAF changes (158 additions, 3 manifest/lock
modifications). No Rust dependency change was made by consolidation.
Check the actual modes and full diff during independent review. Do not
assume this proves semantic compatibility or disjoint future changes.

The new branch is feat/seaf-consolidation, with a single draft PR targeting
master. Preserve stacked PRs #5, #7, #9–#25 until the combined PR is approved,
merged and verified. Do not individually merge the old stack or force push.
If master moves, reconcile again and repeat all required checks.

## Verified standalone evidence on the security baseline

Both standalone workflows (push 48254532977 and PR 48254542893) passed.
Downloaded both push artifacts 16261005342 and 16260567059. ZIP SHA-256
matched the GitHub metadata; every acceptance.json referenced hash and exact
source commit matched. Cargo test summaries: Ubuntu 91 passed / 0 failed /
0 ignored, Windows 69 passed / 0 failed / 0 ignored. Both reduced lockfiles
are byte-identical. Standalone lock SHA-256:
9bbc9627fd4787e236b73839e4bae4c7b059d538c553ad5a5ef51c178f7cdd43.
130 external identities are an exact subset of 532 parent external
identities. The parent Git blob matches after CRLF normalization.
See docs/evidence/seaf-standalone-432e26f.json. Unsigned hosted CI evidence,
not an independent attestation, actual application strength or runtime UAT.
At preparation time PR #25 workspace push/PR CI were still running.
The integration branch must produce its own fresh evidence.

## Merge acceptance matrix (no gate may be waived by the agent)

| Gate | Evidence required | Initial state |
|---|---|---|
| Ancestry | Both reviewed branch heads are ancestors, no dropped changes | Verified at merge commit |
| Workspace | Resolve, audit, Gitleaks, locked check/test/Clippy on Ubuntu/Windows | Pending new CI |
| Strict source | cargo fmt --all -- --check and cargo clippy --locked --workspace --all-targets -- -D warnings | Pending |
| Headless SDK | Extract exact head, verify reduced lock identities, locked checks/tests on both OS | Pending new CI |
| Lean 4 | Kernel proof checking, axiom allowlist, all modules imported, Rust differential and negative control | Pending new CI |
| Independent review | Exact integration head and current master diff; approval by a separate reviewer | Pending |
| Runtime acceptance | Real AI, rootless sandbox, independent benchmark, health/rollback and desktop tests | Pending |
| Master merge | Explicit operator approval and branch protection; exact tested head and base | Not authorized |
| Post-merge | Fresh master CI and preserved ancestry | Not started |

The existing strict_source job is explicitly enabled on this consolidation
branch (push and draft PR to master) using scripts/source-quality-proposal.sh.
It retains a failing original fmt/Clippy result even if disposable compiler
fix proposals succeed. Only artifacts are uploaded, no automatic writes to
GitHub. Review such a proposal before applying it, then test the actual new
head. Baseline mode alone can report formatting debt as advisory; it must
not be mistaken for strict acceptance. The existing extended stress/UAT
jobs remain separately gated and have not been executed here. Lean checks
verify Caro model properties and selected differential fixtures; they do
not prove the entire SEAF runtime or security policy.

## Independent review handoff

Use docs/SEAF-INDEPENDENT-REVIEW-PROMPT.md with a reviewer who did not
develop this candidate. Record exact head/base, findings, evidence and
approval or rejection. Do not treat the development assistant's previous
static review as independent. Resolve all blocking findings before asking
for merge authorization. Branch protection and required check policy must
be checked by the repository operator; no settings changed in this phase.

## Next steps

1. Finish all new CI; review and fix failures without changing thresholds
   or skipping tests. Verify final source and artifact digests.
2. Run independent security review and applicable VM runtime acceptance
   as documented in SEAF-STABILIZATION.md and SEAF-SECURITY-REVIEW.md.
3. Request explicit operator approval for a merge commit preserving both
   histories. Do not merge or auto-merge in the preparation phase.
4. After verified integration, use the exact reviewed head and actual
   standalone Cargo.lock to prepare the separate SEAF repository with
   its own CI and domain adapters. No repository creation or SDK
   publication has been authorized or performed.
