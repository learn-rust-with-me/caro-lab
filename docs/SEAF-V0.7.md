# SEAF v0.7.0 — native Spec Kit-style workflow

This is a Rust implementation inspired by Specification-Driven Development, not
an installation or invocation of GitHub Specify CLI. Existing v0.6 commands
remain unchanged. No AI-generated code is applied, compiled, executed or merged.

## Two phases

1. Constitution: fixed host policy; model cannot modify it.
2. Specify: requirements R1..R16 with observable acceptance criteria.
3. Clarify: unresolved questions stop preparation (exit 2); operator revises the
   objective and starts a new preparation.
4. Plan: bounded design with explicit observed Rust target paths.
5. Tasks: T1..T4, one per target, exact requirement coverage, prior-only dependencies.
6. Analyze: deterministic structural validation rejects missing references,
   duplicate IDs, unplanned paths and cycles.
7. Operator reviews the plan and confirms its canonical SHA-256.
8. Implement: existing v0.6 exact-edit validator; patch paths must equal planned
   target paths. Re-capture source and compare all observed hashes before any AI call.
9. Verify: one proposed test and expected result per requirement, then advisory
   review verdict. No tests were executed, no approval granted.

A confirmed digest binds content, not reviewer identity or authorization.
The constitution is a scope policy and prompt, not a semantic code-security
proof. Model output can be misleading. No independent test sandbox yet.

## Offline demo (Bash or PowerShell)

Run from a clean repository checkout. Choose a NEW output file/directory;
shell redirection can overwrite existing files. The digest is printed on stderr.

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo test --locked -p seaf-ai-provider --all-targets
    cargo run --locked -p seaf-coding-agent --example spec_kit -- demo-plan > seaf-plan.json

Inspect seaf-plan.json and copy the printed digest manually:

    cargo run --locked -p seaf-coding-agent --example spec_kit -- export seaf-plan.json REVIEWED_SHA256 seaf-spec-docs
    cargo run --locked -p seaf-coding-agent --example spec_kit -- demo-implement seaf-plan.json REVIEWED_SHA256

Export generates constitution.md, spec.md, plan.md, tasks.md, analysis.md,
plan.json and COMPLETE in a new directory. The marker is written last; no
overwrite or resume. Rendered Markdown is review material, not commands.

## Real AI

Use provider/model/token budget and optional external consent/price settings
from SEAF-V0.6.md. Use explicitly chosen nonsecret small files.

    cargo run --locked -p seaf-coding-agent --example spec_kit -- prepare . $(git rev-parse HEAD) "Your objective" crates/caro-core/src/EXISTING_SMALL_FILE.rs > seaf-plan.json
    cargo run --locked -p seaf-coding-agent --example spec_kit -- implement . seaf-plan.json REVIEWED_SHA256

Replace placeholders. Preparation uses at most four AI calls; implementation
uses at most three, each with the existing provider budget guard. Each CLI
invocation has its own ledger; cross-process billing enforcement is not provided.
Revision is an operator claim, not verified by Git. Digest uses canonical compact
typed JSON, not raw pretty-printed file bytes. Snapshot recheck covers selected
files only. Semantic requirement quality, actual tests, independent review, live
provider behavior and OS sandboxing are not verified. Never execute generated
patches before independent security and build/test gates.

CI: exact head required. No dependency or Cargo.lock changes.
