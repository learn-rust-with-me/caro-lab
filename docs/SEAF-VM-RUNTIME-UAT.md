# Phase 24 — VM runtime acceptance handoff

Frozen source: 17448762ed07d0f99552062cb90d3a7a89cf682b. Offline process UAT run 48270878549 passed four
synthetic cases. Downloaded ZIP 16266218304 SHA-256
a3dcf9e42bfd7ef719126c5796333c8b649596eef62266b88aec22e7716bab5a
was independently verified, including exact source and four case names.
Hosted runner had Podman installed but rootless/cgroup-v2 probe failed.
No real sandbox or live provider ran.

## Operator provisioning (not performed by this branch)

Use a disposable Ubuntu VM, unprivileged account, no production mounts or
credentials. Install Podman, uidmap, slirp4netns, fuse-overlayfs, curl, git and
the reviewed Rust toolchain 1.100.1. Verify subordinate UID/GID mappings and
systemd user session/cgroup delegation. Install Ollama separately from its
official distribution, bind exclusively to 127.0.0.1:11434, choose an
installed coding model that supports JSON and adequate context (default SEAF
context is 18432 tokens). A CPU-only 16 GiB VM/host may need a smaller model
and careful memory scheduling; no model quality or latency guarantee.
Never expose Ollama publicly. Do not run sandbox with sudo.

Provision a trusted local immutable OCI image separately, according to
docs/SEAF-V0.8.md: exact toolchain, scanner binaries and verified rules,
recent advisory database, offline Cargo cache, empty /work and /input.
No image is supplied or automatically built/pulled by this harness.
Review image provenance and local image ID before using it.

## Execution

Check out the frozen source in a separate clean directory, not this harness
branch. Run the following script from the harness checkout:
 
    bash scripts/seaf-vm-uat.sh /absolute/frozen-checkout /absolute/preflight preflight
    bash scripts/seaf-vm-uat.sh /absolute/frozen-checkout /absolute/sandbox-case sandbox sha256:REVIEWED_IMAGE_ID
    bash scripts/seaf-vm-uat.sh /absolute/frozen-checkout /absolute/local-ai-case prepare INSTALLED_MODEL
    # Independently inspect plan and obtain actual plan_sha256 from prepare.json.
    bash scripts/seaf-vm-uat.sh /absolute/frozen-checkout /absolute/local-ai-case implement INSTALLED_MODEL REVIEWED_PLAN_SHA

Each new case requires fresh private output. No auto retry, cloud fallback,
approval or release. Local AI runs on synthetic source only; separate fixed
sandbox fixture tests do not execute model output. The operator must review
the plan before implementation. The persistent ledger is mandatory at this
source version (older docs omitted it). Seven calls maximum across both
phases, with per-phase token budgets 120000 and total ceiling 240000.
Preserve failed sessions and ledger records; do not reset to bypass policy.
Keep evidence private, report actual outcomes and hashes to issue #29.
 
Remaining: independent review, real image attestation, successful positive
and negative sandbox reports, real local AI proposal evidence, independent
benchmark and live deployment/rollback. No claim of end-to-end autonomous
upgrade or release readiness.
