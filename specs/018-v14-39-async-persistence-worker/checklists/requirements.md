# Requirements and acceptance checklist

| Requirement | Test/evidence required |
|---|---|
| FR-001 | capacity one outstanding, Full retains data, no unbounded admission or blocking GUI |
| FR-002 | single worker, spawn failure, lock survives actual worker, join outside update |
| FR-003 | wrong-kind/stale/duplicate ACK, generation, checked ID exhaustion, panic retention |
| FR-004 | saved only on ACK, normal order, clock-only coalescing, structural gate, tombstone, forced close |
| FR-005 | exact immutable history retry, stage/projection recovery, barrier, deferred Bot and clock |
| FR-006 | actual batch writer exclusion, refresh/revision guard, separate path audit |
| FR-007 | explicit fake clock, capped attempts, permanent block and explicit retry |
| FR-008 | closing ACK handling, actual drain, history/session/preferences order, exit/join, no premature close |
| FR-009 | bounded diagnostics, no secrets or payload logging, existing validation |
| FR-010 | deterministic faults/restart, measured latency/memory, applicable exact-head strict CI |

- [x] Baseline f220ff0 run 48267725947 complete, six applicable success, ten skips.
- [x] Scope and ownership map documented against constitution and Phase 3.4.
- [x] Planning commit c213d46 exact-head CI run 48269151512 accepted (six applicable success, ten skips).
- [ ] Functional requirements traced to passing tests and existing regressions retained.
- [ ] No schema, dependency or version change; no move-evaluation UI.
- [ ] Exact source SHA, run/job evidence and conditional skips recorded.
- [ ] Target desktop/8 GiB UAT recorded separately.
- [ ] Phase acceptance and integration gates satisfied.

No runtime checks claimed by this specification.

## 3.5A evidence pending

Transport candidate covers one-flight, nonblocking admission/poll, checked transport ID, matching ACK, error/ambiguous payload retention and one worker with explicit join. Ten tests authored, not yet verified. No runtime wiring, typed structural generation or byte cap, actual lock ownership, global batch exclusion, retry policy or durable queue. T002/T003 remain open until exact candidate CI succeeds.


Run 48271028985 at 699e296 failed strict_source and Ubuntu/Windows Verify due to one Rustfmt hunk (serial_writer.rs:184). Resolve, Audit, Gitleaks and independent original Clippy passed (original_clippy_exit=0). Verify stopped before tests. Apply exact formatting hunk only; new HEAD CI required, T002/T003 remain unverified. No logic or gate changes. Phase 3.5B remains blocked until acceptance.
