# Implementation Plan: Memory Pressure Recovery

- Add resources/recovery.rs: typed guard marker, finite wait state machine,
  coherent mutex-backed RecoverySnapshot and retry orchestration.
- Replace the current guard's string-only error with the typed marker;
  retain OutOfMemory kind and existing thresholds.
- Add run_batch_recovering(root, count, rule, nc, cancel, progress, options)
  as opt-in wrapper around run_batch_with_workers. Preserve its lock
  contract and reject mismatched fresh/resume requests before any retry.
  Every attempt drops all local state (Pool drop stops and joins workers);
  retry only after returned pressure error and healthy samples.
- Keep the low-level API and CLI unchanged. GUI batch uses wrapper,
  reports localized recovery state and accurate pending-journal message.
- Inject sample/sleep/attempt functions in private tests; add real journal
  fixture replay using existing crash-test helpers and temporary directory.
- Verify formatting, check, tests, Clippy and security on exact head.
  Phase 5 failed one formatting difference; repair separately.
  Record open CI acceptance tasks; do not assert a measured RAM decrease.
