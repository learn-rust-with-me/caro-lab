# SEAF stabilization — security review and remediation

Status: scoped maintainer/static review of the implementation at
2d034c0b9a40fd6dee6b27bc69f24be8025ec861, with additional regression tests
and hardening on this branch. The reviewer is the development assistant;
this is NOT independent third-party approval, a penetration test or a
production release decision. Exact-head CI for the hardening is pending.

## Verified baseline evidence

PR #23 push 48251548106 and PR 48251558853 passed.
PR #24 standalone push 48252631458 and PR 48252641792 passed.
All dependency-audit, Gitleaks, resolve and Ubuntu/Windows verify jobs
of parent runs 48252631434 and 48252641462 completed successfully at
review time. Strict source and extended runtime acceptance were skipped
by branch conditions. This is baseline CI, not strict or runtime UAT.

Downloaded and independently checked the two push-run artifact ZIPs
against GitHub metadata SHA-256, then checked each hash named in
acceptance.json and exact source commit. Ubuntu: artifact 16259117408,
85 passed / 0 failed / 0 ignored. Windows: artifact 16258838587,
64 passed / 0 failed / 0 ignored. Platform-dependent tests explain why
counts are not identical; these are observed cargo test summaries.
Both reduced locks are byte-identical, SHA-256
9bbc9627fd4787e236b73839e4bae4c7b059d538c553ad5a5ef51c178f7cdd43.
Each has 4 local and 130 external packages, versus 532 external in the
parent workspace. All retained external identities (name, version,
source, checksum) match the parent lock. Parent file bytes differ on
Windows due to CRLF only: normalizing CRLF to LF produces exactly the
same bytes, and Git blob SHA-1 f3749fa096f19e6773cccbb1b59952fd8511487e
matches the parent lock blob at the reviewed commit. The standalone
lock is an actual Cargo-generated output, not a hand-authored lock.
The archive acceptance is unsigned runner evidence, not an independent
attestation; it is not proof of runtime isolation or actual AI results.

## Findings and fixes

| ID | Priority | Finding | Remediation |
|---|---|---|---|
| SR-01 | P1 | Source Snapshot direct capture did not reject hard links on Unix or an aliased root symlink. | Reject multi-link regular files before and after open, reject a symlink root. Keep trusted immutable filesystem requirement. Regression exercises hard link and root alias. |
| SR-02 | P1 | Sensitive names were denied in source file/directory components, but the crate component only denied the seaf prefix. | Apply the same denylist to crate names. This remains lexical scope, not semantic authorization. |
| SR-03 | P1 | Bidirectional format controls could pass source/proposal text validation and mislead human review. | Reject explicit bidi format controls in Snapshot text and decoded proposal fields; ordinary Vietnamese text remains accepted. |
| SR-04 | P1 | Evolution synced event file contents but did not sync directory entries before provider/sandbox side effects; replay could ignore event names outside its normal range. | Sync parent at create and event directory on Unix. Reject malformed/out-of-range event names and bound directory enumeration. Never overwrite uncertain records. Windows directory fsync and actual power-cut testing remain open. |
| SR-05 | P1 | Caro-specific signed quality evidence accepted a generic application ID. | Require caro-lab binding in quality verification, benchmark and Git binding. Add negative test for translator application even with matching signed evidence. |
| SR-06 | P2 | PR manager said no automatic retry but left reqwest default retry policy. | Explicitly disable client retries, preserving no proxy/redirect and durable intent semantics. Live HTTP integration test remains open. |
| SR-07 | P1 | Need end-to-end rejection evidence for model-requested cross-app/framework/path escape edits. | Add three negative mock cases in the actual SDK/session/ledger integration test. Assert no proposal, no handoff, no sandbox, both exports unchanged, and unused calls refunded. Existing typed patch gate is retained. |

Priorities describe remediation urgency within the trusted-host threat
model; no CVE or exploitability claim is made. New tests are committed,
not marked passed until exact-head CI succeeds.

## Cross-phase security inventory and outstanding evidence

| Phase | Reviewed boundary / design control | Remaining gate |
|---|---|---|
| 01 Foundation | Fixed paired policies; review-only decision | Actual level-3 benchmark |
| 02 Memory | Exclusive registry records and replay audit | Authenticated external journal anchor; hostile writer review |
| 03 Learning | Bounded attempts, seed/holdout separation | Independently verify training/holdout provenance |
| 04 Adapter | Trusted compiled-in traits, bounded experiment | Untrusted plugins must be isolated, not loaded in host |
| 05 Provider | Explicit cloud consent, fixed endpoint, strict JSON, usage budget | Live provider behavior, secret review, local proxy trust |
| 06 Agent | Explicit source paths, exact edit validation | Human semantic code review; lexical scope cannot prove safety |
| 07 Spec | Confirm exact plan digest, immutable constitution | Prompt injection can still influence suggestions; adversarial UAT |
| 08 Sandbox | Rootless local Podman, bounded resources and network disabled | Real reviewed image, kernel/runtime acceptance, external VM boundary |
| 09 Dashboard | Read-only bounded imports, untrusted evidence labels | Real desktop QA; not a signature or authorization verifier |
| 10 Orchestrator | One-shot transitions, exclusive intents, hash chain | Trusted directory/power-cut tests and external head authentication |
| 11 Readiness | Positive/negative fixture commands and UAT plans | Actual Podman/live-provider acceptance |
| 12 Budget/Git | Durable reservation, exact reviewed tree, experimental ref only | Host operator trust; no hard provider billing cap; local-to-remote UAT |
| 13 Quality | Independent replay and signed evaluator input | Evaluator key provenance, held-out independence, real measured evidence |
| 14 PR | Fixed repo, draft only, explicit ticket, exact-head status | Live restricted App token; branch races; required-check policy is external |
| 15 Release | Signed artifact identity and hash bindings | Independent semantic evidence review and trusted signing ceremony |
| 16 Rollback | Stable/trial bytes, high-water, separate health key | Actual live restart/data migration, post-commit rollback, power-loss UAT |
| 17 Scheduler | Fixed queue, shared ledger, STOP, bounded tick | In-flight call cannot be revoked; hard service limits and external watchdog |
| 18 SDK | Typed numeric observation, per-app store, explicit review ticket | Real domain adapters and authenticated telemetry; not tenant isolation |

This inventory is a scoped review of architecture and selected gate code,
not a statement that every line of every earlier module was independently
audited. Local hash chains and ticket digests are integrity/intent
bindings, not signatures or authenticated human approval. A trusted Rust
caller can bypass high-level SDK policy or replace a mutable budget;
all host/library consumers remain in the trust boundary. Never grant
arbitrary candidate code access to host library APIs, journals or keys.
Local model service is trusted, not a security isolation mechanism.
Source paths and prompt instructions are not semantic malware detection.
No runtime executes arbitrary imported repositories on the host.

## Independent reviewer handoff (required before release)

Review exact new head SHA and the diff from 2d034c0; check the entire
inherited chain where relevant. Report findings with path, line, threat
model, reproduction or proof, severity, fix and regression test.
Pay particular attention to:
- hostile source/model output and secret leakage; permission boundaries;
- cross-app scope, stale ticket, forged/replayed evidence and trusted keys;
- journal crash windows, path aliases, filesystem races and Windows ACLs;
- sandbox OCI image/config/toolchain trust, isolation, process cleanup;
- Git config/refs, remote token permissions, no retries and branch races;
- CI provenance and approval separation; no invented runtime test results.

Use a separate reviewer/operator and disposable environment. Do not execute
candidate code outside isolation or modify gate thresholds to get PASS.
The reviewer must not approve their own generated candidate. Unknown
or untested high-impact findings block production. Retain review evidence,
exact commit, CI runs, and the signed independent acceptance results.

## Standalone repository preparation

Use the four-crate workspace template and verified reduced lock from
the baseline artifact above. Verify its SHA-256 before use; retain the
source commit and original archive. The new security branch changes no
dependencies or Cargo.lock. Still run the standalone workflow again at
the NEW exact head and use its actual generated lock and evidence before
creating/publishing a separate repository. No external repository created
or production branch merged by this phase.
