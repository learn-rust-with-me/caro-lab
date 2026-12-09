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
