# Requirements checklist

- [x] Owner decision: no hard CPU quota; no new CPU admission threshold.
- [x] Explicit units, thresholds, recovery streak and sampling interval.
- [x] Configured/hardware cap and unknown-memory fallback defined.
- [x] In-flight work drains and bounded ordered results are preserved.
- [x] Existing pressure guard, checkpoint and engine contracts protected.
- [x] Telemetry semantics and deterministic acceptance tests defined.
- [ ] Exact-head CI verified.
- [ ] Target-device measurements verified (Phase 8).
