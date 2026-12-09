# SEAF v1.0.0-rc.1 — controlled evolution integration

Status: release candidate source, **not a production release**. No automatic
Git writes, merge, release, update installation or rollback execution.

## Integration

The new evolution module in seaf-coding-agent connects existing v0.5 AI
provider routing/budget, v0.6 source/patch validation, v0.7 typed plans and
v0.8 isolated sandbox. It records each step in an exclusive append-only,
SHA-256-linked local journal. v0.9 imports the exported plan, implementation
sandbox report and v1.0 session status (application, stage and journal timeline); the UI does not drive execution. Caro's separate
Champion/Challenger registry remains an independently replayable experiment
track; no automatic algorithm-to-code feedback or production promotion.

A session represents one application and one immutable export. Multiple apps
can use separate directories and application IDs, not a discovery service
or multi-app scheduler. Agent memory is the local session history; no
retrieval model, semantic learning or cross-run persistent financial ledger.

## Safe offline integration demo

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo test --locked -p seaf-dashboard --all-targets
    cargo run --locked -p seaf-coding-agent --example evolution -- demo seaf-demo-01
    cargo run --locked -p seaf-coding-agent --example evolution -- status seaf-demo-01/session
    cargo run --locked -p seaf-coding-agent --example evolution -- show seaf-demo-01/session plan
    cargo run --locked -p seaf-coding-agent --example evolution -- show seaf-demo-01/session implementation

Built-in deterministic fixture only; stops at proposed, never invokes Podman
or a real AI. No automatic confirmation in operator workflow. The synthetic
revision is not a real Git commit. Export individual JSON artifacts to new
operator-chosen UTF-8 files if desired (shell redirection can overwrite).
Import these into SEAF Studio with its existing Import JSON control. Export
status as JSON to see the application and journal timeline in Evolution History.

## Real operator workflow

Use a reviewed immutable Git export with Cargo.toml and Cargo.lock, not a live
checkout, from a trusted revision. Keep session/output directories outside
the export, private and on a trusted filesystem. Configure explicit AI
provider, model, token allowance, and for external routes consent/price/budget
as in SEAF-V0.6.md. Use 1–4 existing allowed small Rust source files, after
checking for secrets. Each invocation allocates a separate bounded ledger.
Review all source and output yourself; model output is not authorization.

    cargo run --locked -p seaf-coding-agent --example evolution -- init run-01 trusted-export caro-lab REVIEWED_SOURCE_SHA "Your objective" crates/caro-core/src/EXISTING_SMALL_FILE.rs
    cargo run --locked -p seaf-coding-agent --example evolution -- prepare run-01 trusted-export
    cargo run --locked -p seaf-coding-agent --example evolution -- show run-01 plan
    cargo run --locked -p seaf-coding-agent --example evolution -- implement run-01 trusted-export REVIEWED_PLAN_SHA
    cargo run --locked -p seaf-coding-agent --example evolution -- show run-01 implementation

Replace placeholders. The prepare command returns the plan digest; review
the actual plan before confirming it. Every phase rechecks the whole export
digest or the sandbox's equivalent validated digest. A clarification,
revision request or error terminates the session; start a new session after
operator review. Never overwrite old evidence.

Before any real sandbox use, run sandbox_acceptance in a dedicated disposable
Ubuntu VM with a trusted rootless Podman image as in SEAF-V0.9.md. Actual
runtime and scanner acceptance are still required.

    cargo run --locked -p seaf-coding-agent --example evolution -- ticket run-01 trusted-export IMAGE_ID caro-core 2 4096 600

Review the patch and ticket, including baseline/candidate hashes, plan and
implementation digests, pinned local image, package, resource limits and
journal head. On that same trusted Linux runtime, with identical settings:

    cargo run --locked -p seaf-coding-agent --example evolution -- sandbox run-01 trusted-export REVIEWED_TICKET_SHA IMAGE_ID caro-core 2 4096 600
    cargo run --locked -p seaf-coding-agent --example evolution -- show run-01 sandbox
    cargo run --locked -p seaf-coding-agent --example evolution -- status run-01

The ticket has no side effects; execution requires a fresh matching digest.
There is no host fallback. The actual sandbox is v0.8 and inherits all of its
limitations, resource constraints, image requirements and trust assumptions.
On Windows do not run sandbox; use a dedicated Linux VM with its own
consistent export digest (executable-mode hashes can differ across OSes).

After completed scan/build/test commands, and only then, an operator may
create a review handoff using the current journal head from status:

    cargo run --locked -p seaf-coding-agent --example evolution -- handoff run-01 REVIEWED_HEAD_SHA reviewer-label

Handoff binds plan, implementation, sandbox evidence, baseline and candidate
hashes, and the claimed rollback revision. It explicitly remains ineligible
for release; it is not an authenticated approval or installable package.
To reject a stable session before handoff:

    cargo run --locked -p seaf-coding-agent --example evolution -- reject run-01 REVIEWED_HEAD_SHA "Reason for rejection"

## Recovery and safety

Fixed event files (at most ten, 512 KiB each) use create_new, sync_all and
hash links. Intent is written before provider/sandbox work; an interrupted
intent is non-resumable. A concurrent process cannot reserve the same phase
twice. Missing/malformed events, wrong transitions and digest mismatch block
opening or execution. Do not delete or edit records to retry. Hash links
detect corruption or inconsistent changes but do not authenticate an
operator or prevent a privileged local writer from rewriting the entire chain.
The most recent event hash needs an external anchor for tamper detection;
directory fsync, adversarial race safety and authenticated storage are not
provided. Preserve partial records, investigate exact container intents per
v0.8, and start a new session only after resolving unknown charges or cleanup.

The baseline remains unchanged; rollback reference is metadata, not an
automatic restore. Git branching/commits/PRs and deployment remain outside
the runtime and require independent protected workflows. No signed release
or installer produced. No ability for AI to edit the SEAF policy.

## Release gates

- Exact-head locked Windows/Linux CI, security gates and regression tests.
- Real rootless Ubuntu sandbox acceptance with reviewed image and isolation tests.
- Actual Iced window/accessibility QA on Windows/Linux.
- Live provider proposal trial with explicit consent and budget.
- Independent held-out functional and performance evaluation, including real
  level-three Caro benchmark before claiming a stronger bot.
- Independent code review, protected Git workflow, signed update manifest,
  install/rollback test and release approval.

All external gates remain open unless supported by independently verified
evidence. A successful fixture or source CI is not a release authorization.
