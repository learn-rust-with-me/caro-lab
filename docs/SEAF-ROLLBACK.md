# SEAF phase 16 — managed artifact rollback

Status: release-candidate implementation. Linux only for the managed store.
This is a **local artifact-slot registry**, not a production installer,
launcher, service manager or migration engine. It does not start, stop or
replace a running application, unpack an archive, change live configuration
or data, or authorize execution. All changes are inside an explicitly chosen
new private test/store directory. Real deployment/rollback UAT remains open.

## Trusted local state

Use a dedicated disposable Linux VM/account and a private local filesystem
with working file locks, hard links and directory fsync. Rust >=1.89 is
required for File::try_lock (existing CI uses a newer Rust). The operator
trusts the host, filesystem, clock, release authority and separate health
observer; do not allow a candidate or model to write the store. Local
journal hashes are not authenticated state or hardware anti-rollback.
Keep externally anchored heads, backups, and signed evidence outside the
candidate environment. A hostile local writer can replace the entire
journal and key policy. Never reset the store to bypass sequence policy.

Create a trusted policy JSON (strict fields, not a ready-to-use example):
- application: "caro-lab"
- channel: "stable" or "preview"
- target: same scope as SEAF-SIGNED-RELEASE.md
- release_public_key_hex: independently pinned Ed25519 raw public key,
  64 lowercase hex
- health_public_key_hex: a different independently pinned Ed25519 raw
  public key, 64 lowercase hex (also different from the evaluator key)
- initial: exact known-good artifact identity {version, sequence, sha256, bytes}

The initial artifact is an explicit operator trust anchor; it is not
independently authenticated by this command. Use opaque test artifacts for
acceptance. There is no production key generator or signing operation.

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo run --locked -p seaf-coding-agent --example rollback_manager -- init NEW_STORE policy.json KNOWN_GOOD_ARTIFACT
    cargo run --locked -p seaf-coding-agent --example rollback_manager -- status NEW_STORE

Store layout: writer.lock, journal/event-NNN.json, blobs/<sha256>, staging/.
The lock is held while any command has the store open and released by the
OS on process exit. Never delete/replace writer.lock. Stage files are synced
before exclusive hard-link publication; destination directory is synced.
A committed event is the atomic logical slot pointer; stable data is never
overwritten. Artifact copies are bounded and rehashed, marked read-only.
Storage accounting includes orphan/partial files; capacity check before
copy is 2 GiB, with small additional journal overhead. No automatic GC.
At most 129 event records (64 complete trials). Do not use network FS.
An error after publication is an unknown outcome: drop Store, reopen and
inspect the exact journal head, not an automatic retry. Partial unpublished
staging files are not active; preserve them for investigation. Failed init
leaves an incomplete store; do not use it. Crash/power-loss guarantees
depend on filesystem/runtime semantics; unit tests do not prove them.

## Verified trial and operator confirmation

Prepare the exact signed release manifest, detached signature, next artifact,
quality report, acceptance and CI evidence from phase 15. The manager
re-verifies the signature, artifact hashes and all evidence hash bindings.
It does not determine whether those external evidence files establish
acceptable quality or actual CI; independent review remains mandatory.
The ticket binds the stored stable identity, high-water identity, journal
head, verified release report digest, manifest digest and trial window.
It is confirmation for a managed test slot only, not installation permission.

    cargo run --locked -p seaf-coding-agent --example rollback_manager -- ticket STORE manifest.json release-signature.hex NEXT_ARTIFACT quality.json acceptance.json ci.json 600
    cargo run --locked -p seaf-coding-agent --example rollback_manager -- begin STORE manifest.json release-signature.hex NEXT_ARTIFACT quality.json acceptance.json ci.json 600 REVIEWED_TICKET_SHA

The window is 30..86400 seconds. The artifact is stored by digest and trial
state published only after checks. Window begins at the start of begin
(conservative: staging time consumes window). Use the printed head and
artifact SHA-256 for health observation. The stable artifact remains intact.

    cargo run --locked -p seaf-coding-agent --example rollback_manager -- resolve STORE

Resolve first reconciles and verifies the selected artifact; returns a path
and identity for an external trusted supervisor to inspect. It does not
execute the file; path has no execution authorization. Read-only status
shows the journal and pending trial, not a verified live process. Every
external selection must revalidate the file and journal head before use.

## Health, automatic rollback and sequence floor

A separate trusted health observer actually runs the relevant smoke and
runtime checks in an isolated environment. Its report is strict JSON:
schema = "seaf-trial-health/1", trial_head_sha256 = current trial event
head, artifact_sha256 = current trial bytes, healthy = boolean,
observed_at = Unix seconds. Exact raw UTF-8 report <=4096 bytes is signed
with Ed25519 over ASCII("SEAF-TRIAL-HEALTH-v1") || 0x00 || raw report bytes.
Provide the detached 128-lowercase-hex signature. The store checks signature,
head, hash and timestamp (trial start <= observed_at <= receipt < deadline).
The signature attests the health observer's assertion; it does not prove
a live application ran or independently reproduce the checks.

    cargo run --locked -p seaf-coding-agent --example rollback_manager -- health STORE health.json health-signature.hex

A valid healthy result commits the candidate as the managed stable slot.
A valid unhealthy result rolls back to the old stable slot. Invalid health
evidence is rejected and does not commit. At the next reconcile/resolve/
health command, a timed-out trial, clock earlier than its start, or missing/
corrupt trial artifact is rolled back automatically if the stable hash
verifies. If stable is corrupt, fail closed; do not select either slot.
Abort is an explicit operator rollback bound to the trial head:

    cargo run --locked -p seaf-coding-agent --example rollback_manager -- reconcile STORE
    cargo run --locked -p seaf-coding-agent --example rollback_manager -- abort STORE TRIAL_HEAD_SHA

No daemon or unattended monitor is started. An external supervisor must
invoke reconcile/resolve periodically; no rollback occurs merely because
wall time elapsed without a call. This is a pre-commit trial rollback;
automatic reversion after a successful stable commit is not implemented.
The clock is trusted wall time, not a secure cross-reboot monotonic clock.

After any begun trial, even if it fails, retain high_water = latest attempted
artifact identity, including its sequence/version/hash. A later signed
manifest must refer to the actual restored stable artifact as previous and
use next.sequence = high_water.sequence + 1, with a version strictly greater
than high_water.version and previously unseen bytes. Example: stable 1.0.0
sequence 7; failed 1.0.1 sequence 8; next must use sequence 9 and a version
greater than 1.0.1, still binding previous to 1.0.0 sequence 7. The standalone
phase-15 verifier retains its consecutive-from-installed rule; only the
managed store uses its replayed high-water identity. The signed manifest
schema and signature domain are unchanged. This blocks replay relative to
the trusted store, not tampering with local storage or key replacement.

## Acceptance and open gates

Offline regression tests use synthetic bytes and deterministic test keys
only: healthy commit, negative health, timeout, clock regression, missing
trial/stable bytes, interrupted staging, journal tampering, stale ticket,
wrong health identity/signature, exclusive lock, explicit abort and
version/sequence/content replay. Test keys are never real trust roots.
No new dependency or Cargo.lock change. Exact-head CI required.
Actual crash/power-cut testing, signed real release, health-supervisor
integration, runtime isolation, independent benchmark, persistent application
data/schema migration, real install/restart and post-commit rollback,
Windows support and production release remain open. No merge or release.
