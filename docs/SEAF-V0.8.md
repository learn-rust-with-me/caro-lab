# SEAF v0.8.0 — Sandbox & Security Engine

This phase adds a Linux-only, operator-confirmed Podman executor to
seaf-coding-agent. The v0.7 proposal commands remain proposal-only. The
sandbox is a separate host command: never invoke it based on model output.
No production application writes, Git commit/merge, self-modification,
deployment, or automatic acceptance. No dependency or lockfile changes.

## Trust boundary

Use a disposable Linux VM or dedicated nonprivileged Ubuntu account with
no secrets or production mounts. Requires local rootless Podman at
/usr/bin/podman, cgroup v2, working user namespaces, seccomp and resource
delegation. Trust the OS, Podman/runtime, host container configuration/hooks,
image, scanner rules and operator. Do not use a remote engine, privileged
container, Docker socket, host workspace or fallback to host execution.
Containers share the kernel and are not a perfect security boundary.
Use an immutable, reviewed Git export (not a live checkout); avoid concurrent
changes or hostile filesystem races, special mounts and hidden secrets.
Path/size/link checks are not semantic secret detection or race-safe traversal.
Tracked data in the export is readable by candidate code.

## Prepare trusted image (outside SEAF, before any candidate execution)

Operator must provision and inspect a local OCI image, then select its
immutable local image ID (sha256:64 lowercase hex), not a mutable tag.
The image must have /bin/sh, standard Linux utilities (cp, mkdir, id, grep,
awk), empty /work and /input directories, Rust/Cargo toolchain matching the
trusted baseline, required native build dependencies, cargo-audit, cargo-deny,
and Gitleaks in PATH. Image contract:

- /opt/seaf/bin: optional trusted compiler/scanner binaries on PATH.
- /opt/seaf/rustup: preinstalled toolchain if using rustup.
- /opt/seaf/cargo-home: readable pre-fetched cache/config for the exact
  baseline Cargo.lock, without credentials or tokens. Prepare with
  cargo fetch --locked on the trusted source before entering the sandbox.
- /opt/seaf/advisory-db: recent trusted RustSec advisory DB snapshot.
- /opt/seaf/deny.toml: independently reviewed cargo-deny configuration
  with its advisory DB paths configured to local available data.
- /opt/seaf/gitleaks.toml and /opt/seaf/gitleaksignore: trusted scanner rules
  and exclusions (use an empty ignore file unless explicitly reviewed).

Provisioning is deliberately not automated from an AI-controlled tree.
No image is pulled or built by the runner. No bundled verified image yet.
An absent tool/cache, stale advisory DB, failing rules, or insufficient
memory causes failure, not a relaxed policy. Scanner DB freshness and
coverage are operator responsibilities; audit skips online yanked checks.
The image should not contain credentials, extra implicit mounts or hooks.

## Inspect and run

Export a reviewed baseline Git commit to a new private directory on the VM,
for example with git archive from a trusted repository and extraction into
an empty directory. Never extract an untrusted archive on the host. The
baseline must include Cargo.toml and Cargo.lock, not .git or target.
Use a v0.7 plan JSON and implementation JSON for the same source revision.
Prepare the proposal separately; inspect it and its test plan manually.

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo run --locked -p seaf-coding-agent --example sandbox -- inspect trusted-export plan.json implementation.json

Inspect returns canonical tree, candidate, plan and implementation SHA-256.
It validates the proposal against every selected source observation and
planned patch path. It rejects a revise verdict, false binding, or any
claim of prior execution/approval. Full replacement preview hashes, size
and contiguous changed-span limits are checked again. Digest confirmation
binds content, not identity or proof of a Git revision. Review the full export
and plan/patch before confirmation. Inspect/run must be on Linux for
consistent executable-mode hashing.

    cargo run --locked -p seaf-coding-agent --example sandbox -- run trusted-export plan.json implementation.json NEW_OUTPUT BASE_SHA PLAN_SHA IMPL_SHA IMAGE_ID caro-engine 2 4096 600

Replace all placeholders with reviewed values. Package is an explicit host
selection, not an AI command. CPU 1–4, RAM 512–8192 MiB, fixed PID limit 128
in CLI, wall time 30–3600 seconds PER container. Up to six sequential
containers plus startup/cleanup overhead. Tmpfs cache and build outputs count
toward memory; large Rust workspaces may exceed available memory. Start with
a small crate; do not use privileged mode or raise limits automatically.

## Runtime

The runner captures a bounded tree (20k entries, 128 MiB total, 16 MiB/file),
rejects symlinks and Linux hardlinks, stages baseline/candidate as separate
private directories, verifies their digests, then checks local rootless
Podman and cgroup v2. Each scan/build/test step gets a fresh container with
a single read-only source bind, read-only root, no network, no capabilities,
no-new-privileges, private namespaces, no host env/proxies, no image volumes,
no health checks, and bounded tmpfs. Fixed script checks UID, seccomp,
capabilities, mount flags, network interfaces and effective cgroup limits
before running tools. It copies sources and trusted cache into tmpfs only.
Build/test use cargo --locked --offline and an operator-selected package;
no test filters or model-provided shell commands. Scanner phase uses cargo
audit, cargo deny, and Gitleaks with trusted image policy. Baseline must
pass all three phases before candidate starts; any error stops.

Each step is time-limited by Podman/conmon, with a host watchdog and
best-effort exact-name removal. The report records exit code, watchdog
timeout, cleanup confirmation and elapsed time. Candidate output is discarded
rather than relayed or stored unbounded; no detailed logs in this release.
Container-runtime timeout may appear as nonzero exit code rather than
watchdog timeout. Resource checks rely on working cgroup enforcement.
If host process crashes, review intent records and remove only that exact
recorded container name after verifying ownership/state; do not use global
prune. No automatic resume. Output dirs are never overwritten or mounted
writable. Preserve or remove evidence manually after review.

## Evidence and acceptance

manifest.json binds the hashes, image ID, limits and container prefix.
Each step writes intent and result records; report.json is last. Missing or
invalid final report is incomplete. Baseline/candidate staging stays local
and source-sensitive. A completed status means only fixed commands exited 0
and cleanup succeeded. Generated tests or build scripts can misrepresent
success. Independent held-out tests, code review, benchmark and signed
release policy are still mandatory. No "stronger bot" or release claim.
Production source is untouched; no automatic approval.

Tests cover structural binding, safe export paths, digest mismatch, and
fixed isolation arguments without requiring Podman. Actual image/runtime
integration, adversarial isolation tests and full quality-gate acceptance
must be executed in a dedicated VM before production use. Baseline CI
does not exercise the container sandbox. Windows returns unsupported for
run; inspect and unit tests can compile on Windows.
