# CARO LAB Constitution

**Version**: 1.0.0 | **Adopted**: 2026-12-09

## I. Correctness before strength
Every engine move must pass the active rule engine. Preserve documented
rule semantics, including experimental Renju and Swap2; never claim RIF
conformance without independent evidence. Search exhaustion is unknown,
not a proof. Add regression tests for corrected failures.

## II. Offline-first, reproducible data
Rust + Iced and local authoritative journal/history remain the baseline.
Preserve checkpoint compatibility and deterministic batch move sequences
unless an explicit versioned migration is approved. Never silently delete
user data, weaken validation, or add external service requirements.

## III. Bounded resources and responsive UI
Design for the 8 GiB desktop profile. Bound concurrency, memory, waits and
cancellation; keep search and blocking work off the GUI thread. Distinguish
cooperative policy from OS-enforced limits. Report measured data, not
assumed performance. Interactive PvE strength is not reduced by background
batch throttling.

## IV. Evidence and security
Locked Cargo, rustfmt, check, tests, strict Clippy, Cargo Audit and Gitleaks
must pass on the exact acceptance commit on Windows and Linux. Conditional
skips are not passes. Do not invent measurements or local test results.
Do not add dependencies or permissions without a documented need.

## V. Branch discipline and scope
Continue on dev/v14.38-rules-resource without opening a new PR, merging
master, rewriting history or publishing until the owner authorizes it.
Separate formatting repairs from functionality. Keep spec, plan, tasks
and evidence in version control. Implement one roadmap phase at a time;
unverified tasks stay open. Actual target-device acceptance and strength
benchmarks must remain distinct from automated CI.

## Governance
Each feature has a requirement-to-test trace and acceptance checklist.
Changes to these principles require documented rationale and owner review.
Use the Spec Kit specify, plan, tasks, implement and converge process.
