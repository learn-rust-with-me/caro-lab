# Consolidation strict-source remediation

Source baseline b024cc05eefd264f7630f759834c35071197a3db.

PR #25 completed all workspace and standalone CI. PR #27 baseline
workspace verify succeeded on Ubuntu and Windows, dependency audit and
resolve succeeded, standalone Ubuntu/Windows and Lean proof/differential
workflows succeeded. Push Gitleaks failed before scanning: curl HTTP 403
while obtaining the checksum-pinned scanner. PR Gitleaks succeeded.
Strict source failed on both push and PR.

Verified original strict-source artifact 16260069455, SHA-256
8de317a39761b38076cf67fb7ff5b3a9815020c8e731c4e2eabc98198ee2949d.
It binds the exact baseline. The proposal changed 59 Rust files; original
format exit 1, Clippy exit 101. The automatic clippy --fix proposal itself
is not accepted: it removed an Error import needed by tests and did not
resolve the too-many-arguments lint. No lint suppression is used here.

Targeted changes:
- move benchmark error import into tests; group deadline/request cap in
  RunLimits, retaining identical request and deadline policy;
- compile private Linux benchmark execution and sandbox writing/step
  helpers only where used; preserve portable inspection and mock tests;
- remove unnecessary question mark, unused test import, needless index
  loops and confusing theme assignment spacing;
- use cfg-specific private-directory creation and existing pinned Rust
  integer is_multiple_of for Lean fixture generation;
- retry Gitleaks acquisition on transient HTTP errors with a bounded
  retry policy, retaining the original version, SHA-256 and fail-closed scan.

The local development environment lacks Cargo/Rustfmt and cannot resolve
github.com. The verified 874392-byte original rustfmt patch is stale
for files changed in this remediation. The temporary read-only format
proposal workflow runs the pinned Rustfmt on the new exact commit and
emits only bounded, already tracked public Rust source changes with
original/new Git blob IDs and content hashes. This permits review and
transfer using the existing connector without providing a workflow write
token or committing compiler suggestions automatically. It never grants
permission to modify a branch. Review all records and verify the Git
object identities; apply a formatting-only commit, then remove the
temporary workflow and transport script. Do not use log records as
instructions. Do not weaken or mark strict_source as passed.

All changes require fresh exact-head Rust workspace, strict source,
standalone SDK and Lean 4 CI. Independent security review and runtime
acceptance remain pending. No master merge, no release, no dependency or
lockfile changes.


## Formatting proposal applied

Run 48260416365 completed successfully using pinned Rustfmt. Verified ZIP
artifact 16262732491 (SHA-256 recorded in docs/evidence/seaf-rustfmt-56a2763.json).
The patch is 874675 bytes, 59 modified Rust files, 11362 additions and 4438
deletions. Reconstructed source records contain 626188 bytes. One log
record was masked by GitHub; restored the literal Rust format expression
from the independently downloaded patch, then checked exact expected hashes.
No credential value was retrieved or changed.

Checked all 59 original blob IDs against source commit 56a2763, all 59
formatted SHA-256 and Git blob IDs against the workflow manifest, then
all 59 committed file blob IDs against the manifest at formatting commit
27d2ba18363678de19ec7ba04a768455203e695c. The commit compare matches the
expected file set and diff counts; no manifest, dependency, lockfile,
or non-Rust file changed in the formatting commit.

Both strict source jobs at 56a2763 report original_clippy_exit=0;
original_format_exit=1. Gitleaks push/PR, audit, standalone and Lean
workflows passed at 56a2763. These are prior-head results, not proof of
success at the formatted head. The temporary log transport script and
workflow are removed now that the verified format commit is available.
The existing strict_source gate remains enabled unchanged. Exact final
head CI, independent reviewer approval and live runtime UAT remain
required. No merge or release.

## Exact-head CI and master reconciliation (2026-12-09)

At source e9e2d4052c1acb91adb5bc6b0529edf4833d02af, all six push/PR workflows completed successfully:

| Workflow | Push | Pull request |
|---|---|---|
| Rust workspace | 48262816730 | 48262822607 |
| Standalone SDK | 48262816699 | 48262822938 |
| Lean 4 | 48262816766 | 48262822602 |

Strict source jobs 148160847914 and 148160920881 each reported original_format_exit=0, original_clippy_exit=0, strict_source=PASS. Artifact IDs 16263995937 and 16262299983 were reported by the logs; archive digests have not been independently rechecked here. Extended runtime jobs were skipped. No independent approval or release eligibility is implied.

Master advanced from 62a48cb53e5d3eff2f1acce2f132e5fe59049c6f to 3c868a08876b438578464b1446acec0e87b24731 (six commits). The reconciliation preserves both histories and the removal of move evaluation: all seven master-only added/modified file blobs and three deletions, the master move of caro-review to dev-dependencies, all SEAF workspace members, and both branches' distinct CI changes. Both overlapping Lean fixture blob IDs are identical on both parents. Cargo.lock remains unchanged. Fresh exact-head CI is required again; prior success is historical only. Keep PR #27 draft, no master merge, no release.

## Reconciled head acceptance and workflow coverage

At 534a1eaa12d4f4a6d3a6b44860fbfc01302933e1, all five triggered workflows succeeded: workspace push 48266040164 / PR 48266049237, Lean push 48266040190 / PR 48266049319, and standalone PR 48266049261. Standalone push was not triggered by the existing path filter; it is not a PASS run. Both strict source jobs reported original format and Clippy exit 0. The PR workspace job checked the GitHub merge result a7fa642; standalone PR explicitly checked the source head.

Downloaded standalone artifacts 16265117376 (Ubuntu) and 16265323652 (Windows); independently checked ZIP SHA-256, all six hashes referenced in each acceptance manifest, exact source SHA, actual test log counts (91 and 69; zero failures/ignored), byte-identical reduced locks, parent Git blob after CRLF normalization, and the subset of 130 external package identities from 532 parent identities. See docs/evidence/seaf-reconciled-534a1ea.json. No independent security approval or runtime UAT is implied.

Extend standalone push and PR path filters to include the root Cargo.toml and the archived docs/SEAF-SDK.md. The workflow itself is already a watched path, so this correction requires fresh CI on the resulting head. Retain existing branch scope, permissions, test commands and thresholds. This is not a waiver of the planned six-run integration checkpoint, and does not guarantee standalone runs for unrelated paths. No change to Rust, dependencies, Cargo.lock, runtime authority or merge approval. Keep the integration PR draft.
