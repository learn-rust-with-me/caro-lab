# SEAF v0.6.0 — Autonomous Coding Agent (proposal-only)

This phase adds seaf-coding-agent, a bounded six-stage AI workflow orchestrated
by a deterministic supervisor and read-only observer. The existing provider
router now accepts six task roles with fixed trusted system guidance. The
Caro engine, production configuration and evaluation/approval gates remain
unchanged. No code execution, Git operation, test execution, source mutation,
auto-merge, deployment, or self-modification API is exposed.

## Pipeline
1. Observer: capture explicit UTF-8 Rust files and SHA-256 evidence.
2. Analyst: identify concrete weaknesses and hypotheses.
3. Research: compare alternatives from supplied context only; no web/tools.
4. Planner: bounded change and acceptance criteria.
5. Developer: structured exact substring replacement proposal.
6. Testing: proposed tests and expected outcomes, not executed results.
7. Reviewer: reviewable or revise; neither grants approval.
8. Supervisor: fixed stages, routing, budget, path/patch validation, fail-closed report.

A provider sees only the explicitly selected source files, objective and relevant
prior role data. Source and AI outputs are untrusted context; role instructions
come from fixed system guidance. Prompt injection is still possible; the host
does not execute returned commands. The report contains full original/replacement
text, so treat it as source-sensitive. There is no Git apply output or patch
application API. The SHA-256 digest and exact base text support later review;
the provided Git revision is a claim, not binary or Git attestation.

## Offline commands
```sh
cargo test --locked -p seaf-coding-agent --all-targets
cargo test --locked -p seaf-ai-provider --all-targets
cargo run --locked -p seaf-coding-agent --example coding_agent -- demo
```
The deterministic fixture simulates an overflow correction and role results.
It is not real AI output and does not compile or execute the candidate.

## Real local proposal
Use a clean, trusted checkout. Choose 1–4 explicit small Rust files (8 KiB each,
12 KiB total). Inspect content for secrets and ensure the local server does not
forward data elsewhere. No API key is needed for local inference.
Bash example (choose your installed model and actual existing small source path):
```sh
export SEAF_AGENT_PROVIDER=ollama
export SEAF_AGENT_MODEL=your-installed-model
export SEAF_AGENT_TOKEN_BUDGET=120000
cargo run --locked -p seaf-coding-agent --example coding_agent -- propose . $(git rev-parse HEAD) "Improve correctness of this selected module" crates/caro-core/src/swap2.rs
```
The example path may exceed the size cap on some revisions; choose an existing
smaller module if so. Optional SEAF_AGENT_PORT, SEAF_AGENT_INPUT_ALLOWANCE
(default 16384), SEAF_AGENT_MAX_OUTPUT (default 2048). Only six provider calls
per run, no automatic retry, no fallback. A provider's context/model limits may
be lower than requested; failure stops the pipeline. Only caller-supplied
sources and budget; no automatic memory or source discovery.

For cloud/MCP, additionally opt in with SEAF_ALLOW_EXTERNAL=1, provide the
credentials/rates/budget from SEAF-V0.5.md. Never send proprietary or secret
source without authorization. The same provider is used for every role in
the CLI; library callers can configure separate routes. A reviewer is an
advisory model role, not an independent security authority.

## Report
JSON on stdout contains observations, stage results, per-call usage, patch
preview, remaining budget, stopped stage/error and status:
- ready_for_human_review: all six calls and structural validations completed.
- needs_revision: reviewer asks for changes; exit 2.
- blocked: a stage or structural/budget check failed; exit 1.
A partial report can include unapproved patch data. No report means no result.
Input/config errors exit nonzero; do not treat them as acceptance.
If desired, explicitly redirect stdout to a NEW operator-chosen evidence file
outside the source tree. The agent does not create or overwrite output files.

## Source boundary and next steps
The allowlist is limited to lowercase portable Rust source paths under src/
and crates/<name>/src/, excludes seaf crates and common policy/credential/build
components, rejects traversal, symlinks and canonical escapes. It is not a
semantic secret scanner, hardlink detector or race-safe filesystem sandbox.
A trusted, non-concurrently-mutated checkout is required. A valid replacement
has one unique exact anchor per file; stale, duplicate or ambiguous edits and
unknown fields fail closed. Patches are never executed. Before future execution,
require isolated workspace, explicit review, current base verification,
independent tests, no secrets, resource limits, and protected Git policy.
v0.7 will add Spec Kit automation; v0.8 will add a real execution sandbox.

The in-memory provider ledger is not a durable billing cap. Live AI services,
model quality, actual patch compilation and end-to-end production integration
remain unverified. Existing dependency versions are reused; locked CI must
confirm the added local package graph.
