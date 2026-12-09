# Phase 24.1 — fixture OCI candidate and real runtime UAT

Frozen runtime source: 17448762ed07d0f99552062cb90d3a7a89cf682b. This is a validation-only branch.
No change to PR #27, no merge/release, no production credentials.

## OCI packaging

The hosted pipeline resolves the official Rust 1.100.1 Bookworm image to
an immutable registry digest and captures the RustSec advisory revision.
These are candidate input identities, not independent approval. It builds
only the zero-dependency synthetic fixture image, installs cargo-audit
0.23.0 and cargo-deny 0.19.9 using locked crate sources, checks Gitleaks
8.30.1 against the existing workspace checksum, verifies both advisory DB
revisions and runs the same scanner/build/test command family offline.
Cargo cache is deliberately empty for this dependency-free fixture.
Do not use this image for the full Caro workspace; its dependencies and
native libraries require a separate reviewed image/cache and policy.
The candidate recipe captures identities, but is not a claim of
bit-for-bit reproducible builds or independent supply-chain attestation.

The resulting OCI archive is checked without extracting it: manifest,
config, every referenced compressed layer digest, archive digest, scope,
platform and runtime configuration. This does not prove layer contents
are safe or verify independent signature, SBOM, OS vulnerability scan or
rootless runtime. Review actual image, source inputs, advisory freshness,
scanner and base image provenance before approving its archive digest.
No automatic image promotion, registry publication or production run.
Hosted runner rootless preflight is a separate job and may fail; do not
use privileged mode or disable kernel security to make it pass.

## Operator VM (non-root, no secrets or production mounts)

Use the exact frozen source checkout and this harness checkout separately.
Install the reviewed Rust toolchain, Podman and Ollama according to Phase 24.
Use actual independently approved archive SHA-256 and an installed model
digest recorded out of band. The archive must be staged in a private,
immutable location while checking/loading. All outputs use fresh private
directories. Do not download or install models or images automatically.

    bash scripts/seaf-phase24-1.sh /absolute/frozen /absolute/isolation isolation /absolute/fixture.oci.tar APPROVED_ARCHIVE_SHA256

This checks the local Podman rootless/cgroup v2 prerequisite, verifies the
archive, imports it, checks the exact OCI config ID in local storage and
runs the frozen sandbox_acceptance example. That example runs both positive
and negative fixed fixtures, with the existing no-network, no-capability,
read-only input/root, seccomp, CPU/RAM/PID and cleanup checks. No generated
model code is executed. Preserve partial outputs if any step fails.

    bash scripts/seaf-phase24-1.sh /absolute/frozen /absolute/ai-case ai-prepare INSTALLED_MODEL APPROVED_MODEL_SHA256
    # Independently inspect the plan; use the actual reviewed plan SHA-256.
    bash scripts/seaf-phase24-1.sh /absolute/frozen /absolute/ai-case ai-implement INSTALLED_MODEL APPROVED_MODEL_SHA256 REVIEWED_PLAN_SHA256

Use the exact installed name as returned by the loopback Ollama tags API.
The wrapper verifies the observed model digest before and after each phase,
records it with the plan SHA and persistent ledger head, and checks the
same ledger on reopening. No automatic plan approval, retry, cloud fallback,
or budget reset. Seven calls / 240000 tokens / zero micro-USD ceiling, with
120000 reserved per phase. Observed model tags do not prove model provenance
or prevent a trusted local service changing weights during a call. Run in
a dedicated account with no concurrent model or state mutation. A failed
or uncertain request remains a failure; preserve the ledger. Successful
Local AI acceptance is a synthetic proposal check, not model code execution,
Caro strength or actual application deployment.

Record image archive SHA, loaded config ID, sandbox acceptance reports,
local AI acceptance and ledger evidence separately in issue #29. Keep
independent review and all remaining production gates open.
