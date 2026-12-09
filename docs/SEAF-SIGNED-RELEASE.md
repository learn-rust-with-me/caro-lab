# SEAF phase 15 — isolated match runner and signed release verification

## Status and trust boundaries
Release-candidate source, not a production release. No new dependency or
Cargo.lock change in phase 15. Actual Podman, AI, remote PR API, independent
CPU/RSS/regression measurements, signing ceremony and install/rollback UAT
remain separate acceptance requirements. No automatic signing, publishing,
installation, production change, Git push or merge.

## Independent benchmark runner
Use a disposable trusted Linux VM, local rootless Podman/cgroup v2,
seccomp and an operator-reviewed local OCI runtime image by immutable
sha256 image ID. The image must include /bin/sh, id, grep, awk, cp, chmod,
and the runtime libraries required by BOTH reviewed ELF worker binaries;
no credentials, implicit mounts, hooks or external services. Use ordinary
private files/directories with no concurrent mutation. The kernel/runtime,
image, evaluator and host configuration remain trusted. Build both workers
using the identical reviewed quality_player shim, isolated build recipe
and pinned toolchain. Independently establish source-to-binary provenance
and environment/suite commitments before running. The runner checks binary
bytes, not compilation provenance. Never run the worker on the host.

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo build --locked --release -p caro-engine --example quality_player

Export the exact binding from the trusted Git Manager / quality_gate binding
command. The evaluation operator must pin the suite digest, both ELF hashes,
and image out of band, and keep the held-out positions private until the
candidate is fixed. Then:

    cargo run --locked -p seaf-coding-agent --example benchmark_runner -- SUITE SUITE_SHA BINDING BASELINE_ELF BASELINE_SHA CANDIDATE_ELF CANDIDATE_SHA IMAGE_ID NEW_OUTPUT 1024 30 21600 60000

All uppercase values are placeholders. The last four values are memory MiB,
seconds per worker request, overall match deadline seconds, maximum requests.
Each request creates a fresh rootless container, one CPU, 64 PID limit,
read-only root and selected worker bind, no network/capabilities/host env,
bounded writable tmpfs. Host preflight and container checks reject missing
resource constraints. Same deterministic seed per suite/pair/ply; paired
colors, alternating order of color assignments. The referee chooses which
worker to query and validates terminal Free-rule histories independently.
Time budgets include container startup; cleanup can add up to 30 seconds
plus bounded output waits. This single-request design can be slow (up to
56,576 requests for 128 full-board pairs) and must be measured on the VM.
It is not a hardened VM security boundary.

manifest.json records input hashes and limits. pairs.jsonl records complete
pairs; active.json identifies only the current container on interrupted
execution. matches.json plus COMPLETE are written only after all requested
pairs finish. No resumed/partial scores. On failure inspect the exact active
container, preserve records and reconcile manually. Never rerun in the same
directory. No detailed worker logs, only bounded JSON response. The output
contains match evidence and a recomputed score, not signed full quality
evidence or permission to release. Independently run preregistered regression
and performance workloads; use actual observed CPU time, wall time and peak
RSS, not Podman client process usage or fabricated values. The independent
evaluator assembles the pairs and other observed evidence into the strict
phase 13 schema, reviews it and signs externally. The runner neither reads
the evaluator key nor produces false attestation. No benchmark has been
executed by this implementation alone.

## Signed release verifier
A separate release authority, not the AI, evaluates real quality, acceptance
and exact-head CI, builds and independently reviews the candidate artifact,
and signs the raw manifest. Release and evaluator keys must have different
fingerprints; the evaluator-key identity in the release manifest is an
authority assertion, not independently checked here. Store private keys
outside the repo/runtime. Pin the release public key through a trusted
out-of-band channel. The verifier is offline and consumes only explicitly
selected files. No archive extraction, executable invocation or filesystem
mutation. The artifact may be an executable or opaque package, max 512 MiB.
Signature is Ed25519 over ASCII("SEAF-RELEASE-MANIFEST-v1") || 0x00 || exact
raw bytes of manifest.json. signature.hex contains 128 lowercase hex chars;
public key is 64 lowercase hex chars. No signer/key generator is provided.

State fields: schema = "seaf-installation-state/1", application = "caro-lab",
channel = "stable" or "preview", target = linux-x86_64/linux-aarch64/
windows-x86_64/windows-aarch64, installed = artifact identity.
An artifact identity has version (canonical numeric major.minor.patch),
sequence (u64), sha256 (64 lowercase hex) and bytes (positive u64 <=512 MiB).
The installed state must be independently established from the real
installation; the verifier compares an explicitly supplied existing artifact
file, not the entire installation directory. First install, prerelease
version strings, key rotation/revocation, cross-channel migration and rollback
are intentionally not supported by this phase.

Manifest fields (strict JSON, no unknown fields):
schema = "seaf-release-manifest/1"; application, channel, target as above;
previous and next = artifact identities; source_commit, ci_commit,
reviewed_candidate_commit = same exact 40 lowercase hex Git SHA;
quality_report_sha256, acceptance_evidence_sha256, ci_evidence_sha256 =
SHA-256 of exact evidence files; evaluator_public_key_sha256 =
SHA-256 of raw evaluator public key. Next sequence must be previous + 1
and numeric version strictly greater. Previous identity must exactly match
the trusted state. The next artifact hash must differ. This prevents replay,
downgrade and skipped sequence RELATIVE TO THE SUPPLIED TRUSTED STATE ONLY.
No authenticated monotonic state, anti-rollback hardware, trusted clock,
server freshness, signed repository metadata, transparency log or updater
yet. An attacker who replaces the local state or trusted key can defeat it.
Never regenerate an older state to bypass policy.

    cargo run --locked -p seaf-coding-agent --example release_verify -- state.json manifest.json signature.hex PINNED_RELEASE_KEY_HEX INSTALLED_ARTIFACT NEXT_ARTIFACT quality-report.json acceptance-evidence.json ci-evidence.json

The three evidence files must match the signed hashes, but the verifier
does not authenticate, replay or decide whether their semantic results
are acceptable; that remains the independent authority's responsibility.
All metadata files capped at 2 MiB. Reject bad signatures, tampered artifacts,
changed evidence, stale state, platform/channel mismatch and version gaps.
A successful report is verified_for_operator_review_only with
installation_authorized=false, installation_state_authenticated=false,
evidence_independently_reproduced=false and production_changed=false.
No local state advancement or release installation occurs. A future updater
must implement durable trusted state, independent gates and crash-safe
install/rollback before any deployment. Do not treat a verified signature
alone as sufficient approval to install.

## Acceptance
Offline synthetic tests cover paired seeds, illegal/malformed responses,
request budgets, isolation arguments, release signature and artifact hashes,
wrong platform/commit, stale state, noncanonical version and key separation.
Existing dependencies reused; no new Cargo.lock edge. Real benchmark,
independent evidence and release/rollback acceptance remain open.
