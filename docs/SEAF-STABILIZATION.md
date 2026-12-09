# SEAF 1.0 stabilization — acceptance plan

The 18 implementation phases are present in the stacked development branches.
This is a stabilization gate, not a production release or permission to merge.
No new external package versions. The SDK adds a dev dependency on the
already locked Tokio version for cross-crate regression tests.

## Integrated offline regression

    cargo test --locked -p seaf-sdk --test integration_lifecycle

Two synthetic apps (Caro Lab and AI Book Translator), separate exports and
sessions, use the actual Registry/Hub, Evolution state machine, persistent
Budget Ledger, typed Spec workflow, and Sandbox inspection APIs. A test-local
mock provider verifies the exact per-app source and objective on each of the
seven calls. A confirmed plan yields only a proposal; no generated code is
written or executed. Assertions check source bytes and whole-tree digests,
cross-app isolation of state and source context, budget consumption/refund,
wrong plan digest and wrong sandbox configuration, prohibited premature
handoff, and budget exhaustion. A second test simulates unknown provider
usage and requires the shared ledger to block the other app. These are
synthetic tests, not live model, isolation, or performance evidence.

## Standalone CI

The workflow SEAF standalone SDK evidence checks out the exact PR head or
push commit with read-only permissions and no retained checkout credential.
It uses the same pinned Rust toolchain as parent CI. It runs on Ubuntu and
Windows without Caro/Iced native UI dependencies. Run manually from a
reviewed checkout, with Python 3.11+ and the pinned Rust toolchain:

    bash scripts/seaf-standalone-check.sh /absolute/new-output-directory

Set EXPECTED_SHA to a reviewed full commit SHA to require that identity.
Use a new private local output outside the repository. In Bash, unset
EXPECTED_SHA is allowed for manual runs. The script archives exactly four
headless crates and the extraction template, seeds a separate Cargo.lock
from the actual parent lock, runs Cargo metadata to reconcile it, verifies
every external package identity (name, version, source and checksum) is
a subset of the parent lock, and requires exactly the four local workspace
members. It then executes locked check/test for the entire extracted
workspace and the multi-app demo. No fallback to unlocked builds.
A dependency change fails before compilation; this is not a separate
vulnerability audit. Parent Cargo Audit and Gitleaks remain required. The
test runner has standard registry access; the workflow is not an offline
sandbox for arbitrary untrusted repositories.

The evidence directory includes Cargo.lock.parent, Cargo.lock, exact
workspace metadata, lock-verification.json, check/test logs, demo output
and acceptance.json only if all gates succeeded. Commit identity and
SHA-256 bind key evidence files. GitHub artifact retention 14 days.
An absent or partial acceptance.json is not PASS. Review the artifact's
source identity, digest and lock diff before using the actual reduced lock
in a separate SDK repository. This workflow does not create a repository,
publish a package, move source, or grant release authority.

## Release gate inventory

| Gate | Required evidence | Current status before new CI |
|---|---|---|
| Stacked baseline | PR #22 exact-head push and PR CI | PASS |
| SDK baseline | PR #23 push and PR CI | Pending |
| Integration | New exact-head cross-crate test and parent CI | Pending |
| Standalone | Both platform workflow results and reduced lock | Pending |
| Independent security review | Review all 18 phases, trust boundaries and dependencies | Pending |
| Live AI | Separate observed Ollama/llama.cpp and optional consented cloud UAT | Pending |
| Rootless sandbox | Trusted local image, actual positive/negative fixture and isolation reports | Pending |
| Git/PR | Verified local commit and live restricted installation-token draft PR | Pending |
| Caro quality | Real independently measured paired matches, regression and resource evidence | Pending |
| Signed release | Trusted signing ceremony, artifact/manifest and independent evidence | Pending |
| Update/recovery | Power-loss, health supervisor, live app/data migration and rollback | Pending |
| SDK adapters | Actual Caro and translator telemetry and domain-specific evaluation | Pending |
| Desktop UI | Interactive Iced QA, accessible operation and correct evidence labels | Pending |

No gate is waived because CI passes. The new workflow exercises repository
code on hosted runners, not candidate artifacts from external AI output.
Runtime fixtures remain in a separate disposable VM with trusted inputs.
Release authority remains human-controlled and external to these modules.
Do not merge the stacked PRs or publish v1.0.0 without explicit authorization
and the required evidence. Do not claim performance or bot strength gains
until the actual independent measurements exist.
