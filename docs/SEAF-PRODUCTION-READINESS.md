# SEAF production readiness — P0 acceptance

This is a release-candidate validation branch, not a production release.
Baseline v0.9 corrected commit f63c3f8 and RC.1 e4d09d2 passed push and PR CI
(runs 48230408901, 48230416894, 48230875555, 48230885450).
Baseline CI does not prove real sandbox isolation, live model quality, strict
lint conformance, GUI usability, stronger Caro play, or release eligibility.

## 1. Offline source regression (Windows and Linux)

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo test --locked -p seaf-ai-provider --all-targets
    cargo test --locked -p seaf-dashboard --all-targets

The sandbox_acceptance unit test prepares/reopens both fixed sessions and
verifies distinct candidate hashes without executing a container. The live
provider example is compiled, but does not call a service during CI.

## 2. Real sandbox UAT (P0, operator action)

Use a dedicated disposable Ubuntu VM with no production credentials,
rootless Podman/cgroup v2 and the reviewed locally installed image specified
in SEAF-V0.8.md. This branch does not provision or attest that image.
Check the pinned image ID, offline cache, scanner versions, advisory database
freshness, policies and host runtime before use.

    podman info --format '{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}'
    cargo run --locked -p seaf-coding-agent --example sandbox_acceptance -- IMAGE_ID seaf-uat-02 1024

This version runs both cases through the durable v1.0 Session API:
prepare, confirm known fixture plan, implement, reopen journal, verify exact
patch, reject modified sandbox ticket, execute actual v0.8 scan/build/test,
reopen journal and validate result. Positive includes a fixed boundary test:
known baseline overflows at maximum under the test profile; known candidate
saturates. Negative uses a deliberately nonexistent Rust method and must fail
at candidate build (Cargo exit 101) after successful scan. The runtime error
output remains discarded by v0.8, so exit 101 alone is not compiler diagnosis.
No handoff for a failed session. Positive handoff remains release-ineligible.
The original export is rechecked in full.

Output: positive/sandbox/report.json, negative/sandbox/report.json,
positive/status.json, negative/status.json, journal records, and acceptance.json
written last only after all assertions pass. Import report/status JSON into
SEAF Studio. Preserve the exact image ID and evidence. Do not edit or delete
journal files to retry. Partial directories mean incomplete/failed UAT.
The old v0.9 direct fixture layout has changed to session subdirectories.

## 3. Real provider UAT (P0, operator action)

Only synthetic source is sent. Use an installed local Ollama or llama.cpp
model that supports structured JSON, or explicitly opt into a billable
external provider with the existing consent, credentials, and rates.
Example Bash configuration (replace model with your installed one):

    export SEAF_AGENT_PROVIDER=ollama
    export SEAF_AGENT_MODEL=your-installed-model
    export SEAF_AGENT_TOKEN_BUDGET=120000

    cargo run --locked -p seaf-coding-agent --example live_provider_acceptance -- prepare seaf-live-01
    cargo run --locked -p seaf-coding-agent --example evolution -- show seaf-live-01/session plan

Review the actual plan. Use its printed SHA-256, not a model-supplied approval:

    cargo run --locked -p seaf-coding-agent --example live_provider_acceptance -- implement seaf-live-01 REVIEWED_PLAN_SHA
    cargo run --locked -p seaf-coding-agent --example evolution -- show seaf-live-01/session implementation

The second step validates the synthetic source and scope before any call.
It only reports success if the provider returns the exact known reference
patch, reviewable verdict and unchanged baseline. Other potentially correct
solutions require manual review (exit 2); malformed outputs block the
session. A successful call establishes a narrow wire/proposal test, not
model identity, quality across tasks or compiled correctness. Neither
command executes generated code. Separate in-memory budgets per phase,
no automatic retry or fallback. Do not use production source or API keys
in command lines. prepare.json and implementation.json retain stage/status
and claimed provider/model; the session contains plan, patch and budget
records. Keep evidence local and private.

## 4. GUI acceptance (P1, operator action)

Start `cargo run --locked -p seaf-dashboard --release`. Test at 1000x650,
1320x860 and 150% scaling in both themes. Import an actual status, plan,
implementation and sandbox report. Verify keyboard traversal, focus,
scroll, filtering, long source, duplicate import, invalid JSON and clear.
Confirm all imports remain unverified and no execute/approve/release control
is present. Record OS, display scaling, exact commit and observations;
attach screenshots only after checking for sensitive source.
No visual/accessibility claim until this is done.

## 5. Remaining release gates

- exact-head CI on this validation branch
- real sandbox and provider UAT; independent runtime/security review
- actual GUI acceptance
- independent Caro held-out quality and performance benchmark (not fixture score)
- protected Git Manager, persistent cross-session budget policy
- signed release packaging, install/rollback verification and explicit approval

Do not merge or publish solely because baseline CI passes. No production
release, signed artifact, automatic promotion or rollback is created here.
