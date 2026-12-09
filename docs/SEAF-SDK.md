# SEAF phase 18 — Universal SDK foundation (0.18.0)

This phase provides a reusable Rust SDK crate, numeric observation API,
immutable multi-application registry, deterministic policy-based selection,
and review-confirmed creation of existing Evolution sessions. It does not
certify production readiness, automatic improvement, or real application
integration. Caro-specific quality/release/remote PR policies remain
Caro-specific; they have not been made universal. No production install,
merge, signing or publication to crates.io.

## 1. SDK structure and extension boundaries

- seaf-core: generic ApplicationAdapter, CandidateGenerator, Evaluator,
  MemoryStore, PolicyEngine, run_experiment; trusted compiled-in plugins.
- seaf-ai-provider: provider interface and explicit router/budget API.
- seaf-coding-agent: existing reviewed Spec Kit-like workflow, session,
  sandbox, ledger, and Linux scheduler APIs.
- seaf-sdk: reexports these reusable APIs plus Registry, Observation, Hub,
  Selection, Ticket, Receipt and the seaf-sdk binary. There is no dynamic
  third-party plugin loading or arbitrary callback execution from JSON.
- seaf-dashboard: remains in the parent Caro workspace; optional UI integration
  is not part of the extracted headless SDK.
- Caro-specific quality, signed release, GitHub PR and managed rollback
  scope still lives in seaf-coding-agent. These are not universal SDK
  acceptance gates for other domains.

The public interfaces use concrete Rust types. The existing core experiment
runner permits domain adapters and independent evaluators; the caller must
supply trustworthy evaluator implementations and holdout separation. See
crates/seaf-core/examples/text_normalizer.rs for a small generic example.

## 2. Registry and observation

The operator configures 1–16 application IDs, each with 1–16 numeric
metric rules. A rule has metric, unit, direction (above/below), threshold,
priority 0..100, a trusted objective and 1–4 source paths permitted by
the existing Snapshot policy. Above means strictly greater than threshold;
below means strictly less. Equal is not a breach. Values are nonnegative
integers up to 10^15; choose units deliberately, e.g. milliseconds,
basis-points (100 = 1%), bytes or count. No free-form model instruction,
file path, command, arbitrary unit conversion or source content is accepted
in an observation. Each registered metric must be supplied exactly once
with matching unit. Select the highest-priority breached rule, then
lexicographic metric ID on ties. No breach means no session ticket.

See crates/seaf-sdk/examples/fixtures/registry.json and the two observation
fixtures. They are synthetic schema demonstrations, NOT actual Caro or
AI Book Translator measurements, validated source paths or commit claims.
Replace rule source paths with real eligible Rust files (1..8192 bytes,
total <=12288 bytes), and replace revision, evidence digest, timestamp,
and numeric values with actual reviewed observations. Source revision and
evidence digest are operator claims, not verified telemetry provenance;
the SDK does not fetch, monitor or independently measure an application.
All strict JSON files are capped at 128 KiB.

    cargo run --locked -p seaf-sdk --example multi_app

## 3. Unified CLI and durable review handoff

    cargo test --locked -p seaf-sdk --all-targets
    cargo run --locked -p seaf-sdk -- --version
    cargo run --locked -p seaf-sdk -- init NEW_HUB registry.json
    cargo run --locked -p seaf-sdk -- observe HUB observation.json
    cargo run --locked -p seaf-sdk -- status HUB
    cargo run --locked -p seaf-sdk -- ticket HUB APP SAMPLE TRUSTED_EXPORT
    cargo run --locked -p seaf-sdk -- session HUB APP SAMPLE TRUSTED_EXPORT REVIEWED_TICKET_SHA

The export must be immutable, trusted, separate from the hub, and satisfy
the existing whole-tree sandbox capture policy (no live .git/target,
symlinks, prohibited credential paths, oversized files, etc.). Review
actual code and sanitize secrets before any later AI transmission.
The ticket binds registry bytes, stored observation, claimed source
revision, evidence claim, policy objective, file observations and whole
export SHA-256. The operator must verify provenance and inspect the
objective and code before explicitly confirming its digest.
Session creation recomputes the ticket and creates exactly one new
initialized session per app/sample; it does not call AI, execute source,
confirm a plan, compile, test, deploy or grant approval. The receipt
contains the actual session path and initial head; use those with
existing Evolution or scheduler commands. A ticket is content-bound,
not an authenticated identity or authorization token.

Use separate source exports and application-specific policies. Directory
layout:

    HUB/
      registry.json
      registry.sha256
      writer.lock
      staging/
      app-caro-lab/
        observations/sample-synthetic-01.json
        runs/run-synthetic-01/
          intent.json
          session/event-00.json
          receipt.json
      app-ai-book-translator/...

The hub uses an advisory OS file lock, exclusive directories and synced
temporary files published with hard links (same local filesystem required).
Observation IDs are unique within each app, max 128 observations/runs per
app. A duplicate ID is not overwritten. The same physical observation
under a different ID is not deduplicated; do not repeatedly tune on the
same evidence. The local registry digest detects ordinary policy changes;
it is not a signature or secure anti-tamper anchor. Anchor it and receipts
externally for independent integrity. Status reports bounded directory
counts, not independent validation of every stored record. An incomplete
staging file blocks reopening; preserve and reconcile it manually.
An incomplete run consumes its ID; never blindly delete or retry. If
registry init fails, preserve and investigate the incomplete directory.
No automatic migration, GC, registry mutation, authenticated observation
source, recovery from hostile local writes, or tenant security boundary.
Windows ACLs and filesystem behavior are operator responsibilities;
directory fsync is Unix-only. Use a trusted private local filesystem
with no concurrent noncooperating changes; all cooperative access uses
the hub lock. Rust 1.89+ required for File::try_lock.

## 4. Integration into other Rust/Iced apps

Keep your application's current Cargo workspace. Add seaf-sdk via a
reviewed local path to the SDK (or pin the reviewed Git commit in a private
dependency; do not use an unpinned branch in production). Use Registry::parse
and Registry::select for policy-only decisions; Hub::observe and
Hub::create_session for durable review handoff. From Iced call bounded
filesystem operations on an appropriate worker task, not during view().
Map results to your application's messages and never let a UI import
grant execution or release rights. Define a trusted domain evaluator using
the generic core traits for metrics specific to your app. Translation
quality requires a separately designed evaluator (completeness, fidelity,
format/code/image preservation and human review), not Caro Elo.

The two fixture apps demonstrate the same API with distinct policies and
state directories. No access to or modification of the user's translator
repository is performed in this phase.

## 5. Standalone workspace preparation

See deploy/seaf-sdk-workspace/README.md. This template includes four
headless crates, excluding Caro Lab and Iced. The source still contains
some Caro-specific optional operations in seaf-coding-agent, which require
further refactoring to become generic. No new repository is created, no
source moved out of Caro, no published SDK, and no claim that a standalone
build was executed here. Regenerate a real standalone Cargo.lock only
with Cargo and verify resolution; do not hand-write registry entries.

## 6. Acceptance
Offline tests cover two synthetic application policies, threshold and
priority selection, observation scope/unit validation, duplicate IDs,
source path restrictions, independent per-app run directories, stale
ticket/export, registry binding and interrupted publication. Existing
workspace dependency versions reused; Cargo.lock adds only the new local
SDK package edge. Exact-head CI and standalone extracted workspace
compilation are required. Real providers, VM sandbox, independent
benchmark, real health/installation, GUI, security review and release
acceptance remain open. No master merge.
