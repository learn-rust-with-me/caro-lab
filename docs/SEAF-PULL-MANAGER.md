# Phase 14 — controlled GitHub draft PR manager

Linux only; fixed repository learn-rust-with-me/caro-lab. Supply an externally issued short-lived GitHub App installation token in SEAF_GITHUB_INSTALLATION_TOKEN. Grant only Contents read, Pull requests write, Checks read and metadata access to this repository. No App private key or token minting in SEAF. The operator separately pushes the reviewed experimental commit; the runtime never pushes or changes refs. Base must be main or master and must still point at the reviewed parent. GitHub refs are checked before mutation; branch movement races cannot be eliminated by the PR API, so post-create identity is checked and discrepancies require manual investigation.

Run cargo test --locked -p seaf-coding-agent --all-targets.
Use the pull_manager example with ticket SESSION EXPORT BARE_REPO SLUG COMMIT BASE SUITE SUITE_SHA EVIDENCE SIGNATURE KEY. It revalidates the local Git handoff and signed quality evidence against the independently pinned suite and key. Review ticket digest and target. Then use create with the same arguments plus TICKET_SHA NEW_OUTPUT. Explicit consent to publish commit and hash metadata is required; raw source, prompts, private holdout data and credentials are not included in PR text. Intent is persisted before POST. No automatic retry after failure; inspect existing open PR and intent/observed records manually. Never delete the journal to blindly retry. Use status PR SHA to query listed checks on exact head. This is not branch protection verification or a required-check decision. No merge, approval, release, auto-repair, remote push, or live token test included. Existing reqwest dependency version reused; local lock edge needs locked CI.

Independent benchmark controller, trusted image, real benchmark, signed evaluator outputs and actual GitHub App acceptance remain open. No production release.

## Durability remediation before independent review

At b9092ef the PR manager synced intent file bytes and the evidence directory,
but not the parent directory containing the newly created evidence directory.
It also did not sync directory entries after writing observed.json or
receipt.json. After an unexpected power loss, evidence names could be lost
even when file contents had been synced. Persist the parent directory before
recording intent and sync the containing directory after each exclusive
record. A sync error before POST prevents mutation; an error after POST still
means the result may be unknown and requires manual reconciliation. Preserve
existing exclusive creation, remote identity checks and no-retry policy.

The new Linux regression checks that intent, observed and receipt records
cannot be overwritten and retain their original contents. It does not simulate
power failure, filesystem write-cache behavior or live GitHub API calls.
Use a trusted local filesystem, and run actual crash/recovery UAT separately.
This is development-side hardening, not independent review approval.
