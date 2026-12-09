# Plan: Engine Memory Budget

## Design
Introduce transposition.rs in caro-engine. A packed BoardKey stores 450
bits in eight u64 words and rejects any invalid cell. Entry retains all
logical evaluation fields. Store Slot { key, Option<Entry> } in a Vec
reserved once with try_reserve_exact. At most 50% occupancy via a
power-of-two slot count >= twice entry limit. Probe with exact u64 key;
verify packed board and side before use. No deletion, resize, eviction,
or changing search bounds. Keep full-table freeze semantics.
Count actual reserved slot bytes, verify against 8 MiB before initializing.
Disable on Expert allocation failure; legacy returns None.
The entry cap may be min(32768, visit budget), because one visit can
insert at most one entry. Preserve the cap behavior for all normal calls.

## Integrations
- Legacy Search and Expert share this table, with unchanged bound handling
  and existing root-local lifetime. ExpertResult adds allocation metrics.
- Keep proof solver unchanged: current depth, candidate and node bounds.
- Extend expert_benchmark CSV with three table columns.
- No new crates, permissions or persisted state.

## Testing
Run cargo test --locked -p caro-engine; use a bounded reference HashMap
test with forced probe collisions and identical insertion policy.
Run strict workspace fmt/check/test/clippy and security gates on the branch.
Test actual memory/latency and win-rate separately on the 8 GiB device.
Phase 4 previously failed only Rustfmt; its exact correction is separate.
No gate is waived by continued source implementation.
