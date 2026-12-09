# Requirements checklist

- [x] Shutdown close interception and duplicate handling defined.
- [x] Actual blocking worker lifetime, stale messages and exclusive lock covered.
- [x] Persistence failure blocks exit rather than discarding data.
- [x] All interactive bot paths use cooperative cancellation.
- [x] No CPU quota, dependency, schema or search strength changes intended.
- [x] Unbounded OS I/O and forced termination explicitly excluded.
- [ ] Exact-head Windows/Linux CI verified.
- [ ] Real desktop acceptance verified (Phase 8).
