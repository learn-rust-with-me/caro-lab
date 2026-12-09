# Requirements quality checklist

- [x] Scope is limited to V14.38 Phase 3; later resource phases remain separate.
- [x] Requirements identify CPU units, thresholds, hysteresis and wait bounds.
- [x] Cancellation, missing samples, cached moves and parallel batches covered.
- [x] Telemetry units and aggregation semantics stated.
- [x] Engine strength, deterministic data and checkpoint compatibility protected.
- [x] Each requirement has a test, inspection or later measurement task.
- [x] Quality gates and owner no-PR/no-merge instruction explicit.
- [ ] Implementation verified by strict exact-head CI.
- [ ] Actual 8 GiB target-device performance acceptance (Phase 8).

The checked items review specification quality only, not executable results.
