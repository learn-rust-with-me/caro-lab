# SEAF v0.9.0 — Iced Management Dashboard

Native Rust + Iced 0.13 evidence console in a separate workspace binary,
seaf-dashboard. Existing Caro app remains unchanged. The dashboard imports
real reports; it never starts the AI, registry, sandbox, Git or release process.

## Run
    cargo test --locked -p seaf-dashboard --all-targets
    cargo run --locked -p seaf-dashboard --bin seaf-dashboard

Enter an explicit local JSON path and Import JSON. Multiple snapshots can
be loaded; duplicate raw SHA-256 files are deduplicated. Clear imports drops
the in-memory catalog; files are not deleted. No credentials, network, file
writes, subprocesses or hidden directory scanning. Import at most 12 reports,
8 MiB each and 16 MiB aggregate raw bytes. Parsing uses bounded local reads
on a blocking worker; use trusted ordinary local directories (not a race-safe
filesystem sandbox). Large registry export may exceed the cap; select a single
experiment report instead. Imported data remains source-sensitive.

## Supported evidence
- v0.1–v0.4 experiment report.json, registry list JSON export, v0.3 session report.json.
- v0.6 coding_agent JSON stdout.
- v0.7 plan JSON and implementation JSON stdout.
- v0.8 sandbox report.json.
Use UTF-8 JSON; no JSONL, log streams, mixed stdout or arbitrary files.
For CLI stdout reports use a new output file; shell redirection can overwrite.
Example (from root):
    cargo run --locked --release -p caro-engine --example seaf -- registry list seaf-registry > registry-view.json
    cargo run --locked -p seaf-coding-agent --example coding_agent -- demo > coding-view.json

## Screens
Overview, Experiments (filter/paginate), Evolution history, Specification
(requirement/task trace), Code review (before/after), AI agents & usage,
Sandbox (reported resource configuration and completed steps), Security
(aggregate scan status), Review queue (advisory), Settings (theme and limits).
Plans use the existing typed PlanBundle parser; implementation previews verify
content hashes, flags and scope shape. Plan digest matching is content matching
only. Imported registry/sandbox reports are not re-audited or signed by the
dashboard. Even a reported success is not independent acceptance. No live
monitor, provider credential/config editor, multi-application discovery or
approval control. No persistence of UI state or API calls. Separate executable
keeps the production UI and engine unchanged.

## Ubuntu sandbox UAT
v0.8 still needs an actual trusted runtime test. A new dedicated acceptance
example uses an offline deterministic fixture and the same v0.8 sandbox API.
Run only on a disposable nonprivileged Linux VM/account with rootless Podman,
cgroup v2, seccomp and a reviewed local image satisfying SEAF-V0.8.md:

    cargo test --locked -p seaf-coding-agent --all-targets
    podman info --format '{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}'
    cargo run --locked -p seaf-coding-agent --example sandbox_acceptance -- IMAGE_ID NEW_UAT_DIRECTORY 1024

Replace IMAGE_ID with a reviewed local sha256 image ID; choose a new directory.
The fixture has no third-party dependencies. The runner validates all six
positive baseline/candidate steps, including independent fixture tests for
no-new-privileges, effective capabilities, seccomp, read-only mounts, loopback
only and no common credentials. It then checks a deliberately invalid Rust
method is rejected at candidate build, and the original fixture stays intact.
Outputs positive/report.json and negative/report.json can be imported into
the dashboard; acceptance.json is written last on success. No host network
probe, privilege change, production execution or automatic approval.
The negative case needs the scanner to accept the fixture first. Scanner/image
policy compatibility and actual runtime isolation remain unverified until this
command succeeds on a real Linux host. The fixture does not certify isolation
against a malicious image/kernel, or correctness/strength of Caro.

## Verification
Unit tests cover import bounds, duplicate detection, invalid flags, fabricated
completed sandbox without steps, patch hashes, bidi neutralization, UI state
and deterministic UAT fixture staging. Exact-head locked Windows/Linux CI
required. CI does not launch a graphical window or real Podman. Existing
dependency versions are reused; Cargo.lock only adds one local package entry.
UI visual/accessibility QA and Ubuntu UAT are separate acceptance gates.
