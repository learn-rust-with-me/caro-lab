# Feature Specification: V14.38 Phase 5 — Engine Memory Budget

Feature: 003-v14-38-engine-memory-budget
Branch: dev/v14.38-rules-resource
Status: source implementation authorized; CI and real-device acceptance pending.

Owner continuation: do not implement hard CPU quota or additional CPU
limits. Keep the existing cooperative yielding and RAM-based admission.
Continue on the existing branch, with PR #3 closed and master unchanged.

## User stories
- US1: Bound transposition-table allocation during background or interactive
  searches on the 8 GiB profile, without reducing the current entry limit.
- US2: Preserve complete collision verification and the existing deterministic
  search result when allocation succeeds, including same-key replacement
  and the existing freeze-on-full policy.
- US3: Handle table allocation failure explicitly. Batch/legacy search must
  not silently compute a different deterministic dataset; return no move
  and let the existing caller preserve checkpoints. Expert may search without
  a cache and report unavailable table storage.
- US4: Expose actual reserved table bytes and stored entries in the expert
  benchmark, not an estimated whole-process RSS.

## Functional requirements
- FR-001: Replace the two per-search growing HashMaps with a shared bounded
  table of at most 32768 distinct keys, with at most 8 MiB of allocated slot
  payload per table on supported targets. No growth after construction.
  Allow smaller tables when the maximum visit count is lower than the entry cap.
- FR-002: Use an injective two-bit encoding for valid 15x15 board states
  (empty, black, white), retain exact u64 key, side, depth, bound, score
  and best move. Reject invalid board encodings from the cache. Hash and
  slot collisions must not produce a false board match.
- FR-003: Use bounded open addressing without evictions. Preserve all
  previous get/insert semantics, including no replacement once full.
  Allocation uses fallible reservation. A disabled table owns no slots.
- FR-004: Report allocated slot bytes from actual Vec capacity and
  size_of, entry count and whether the main Expert table was allocated.
  Two headless workers have at most 16 MiB combined table-slot payload;
  this excludes allocator metadata and all other engine/process allocations.
- FR-005: Do not change rules, node/depth/time limits, proof-search policy,
  move ordering, opening book, stored schema, checkpoint version or dependencies.
  VCF/VCT has existing finite recursion/node bounds; it has no unbounded
  persistent cache. Full search workspace accounting is deferred.
- FR-006: Add deterministic codec, collision, replacement, saturation,
  budget and reference-map equivalence tests. Keep legacy/Expert regression tests.
- FR-007: Strict locked Windows/Linux CI and security checks; actual RSS,
  latency, strength and throughput measurements remain Phase 8 acceptance.

## Acceptance
SC-001: Exact board round-trip equivalence for all legal cell values and
  distinct boards; incorrect side/board/hash miss.
SC-002: Identical logical retention to prior bounded HashMap under identical
  insertions, including collisions, same-key updates and saturation.
SC-003: Actual allocated slot payload <= 8 MiB per search, no capacity growth.
SC-004: Legacy fails cleanly rather than changing dataset on allocation
  failure; Expert degrades to bounded uncached search, not illegal moves.
SC-005: Benchmark reports table memory without restoring live move ratings.
SC-006: Phase 3/4/5 code and previous Expert fixes pass strict CI.

## Out of scope
OS RAM or CPU quota, exact whole-process allocation accounting, persistent
cache across moves, eviction-policy strength tuning, engine version bump,
proof-number storage, memory-pressure recovery (Phase 6), shutdown (Phase 7).
