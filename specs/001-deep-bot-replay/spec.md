# Feature specification: Expert bot and match replay

**Branch:** feat/001-deep-bot-replay | **Status:** implementation planned

## User scenarios

### US1 (P1) — A challenging human vs bot match
Given level 3, when the bot must move, it searches iteratively up to 15 ply (one stone per ply, root included). It prioritizes forced wins and mandatory defenses, including broken fours and multiple legal winning continuations. Search may finish earlier on a proven terminal result, deadline, cancellation or node budget. It returns the last completed iteration or a legal tactical fallback; never fabricate depth. Level 1/2 and batch/self-play retain their existing behavior.

Acceptance: own immediate win takes precedence; block a single opponent winning cell when legal; never produce an illegal Renju move, even when the opponent's threat cannot be blocked; detect open-four forks and broken fours; preserve board across search; no unbounded search or UI blocking.

### US2 (P1) — Replay in History
When entering History, the latest indexed match on the selected page appears at its final valid position by default. Board is the main surface; a compact selector and recent moves are secondary. Navigate start, previous, next, end and seek by ply; control boundaries disable correctly. History is read-only and independent of the live game. Preserve page navigation and empty/loading/error handling. No move-rating badges, arrows or evaluation in this replay.

Acceptance: exactly n valid recorded stones at ply n, last stone highlighted, replay navigation never changes current match; newest record selected by default, invalid records fail safely, both themes and 1024x768/1280x800/1440x900 reviewed.

## Functional requirements
- FR-001: interactive expert max depth 15, target 10–15 where budget permits, mandatory legal wins/blocks before pruning.
- FR-002: identify broken four, open four and fork candidates; verify actual winning continuations under the active rule.
- FR-003: bound nodes, memory, time; retain completed search fallback and expose diagnostics.
- FR-004: retain original self-play algorithm and storage schema.
- FR-005: default History board to final position of newest match; step, seek, start and end with explicit ply count.
- FR-006: validate record prefixes and reject malformed/duplicate/out-of-range moves; isolate replay from live state.
- FR-007: preserve catalog pagination, loading and empty state; no replay rating.

## Success criteria
- SC-001: tactical regression suite passes for all supported rules, including forced defense and gap threats.
- SC-002: record actual completed depths and timing on representative early/mid/late positions; no universal 15-ply claim. Target at least 10 ply on forcing positions within configured budget; benchmark evidence required before strength acceptance.
- SC-003: expert wins more than baseline in paired opening/color tournament with fixed budget (target >=60% score over >=100 games, report draws and seeds). Not a guarantee of invincibility.
- SC-004: replay tests pass; UI UAT on Windows/Linux, light/dark and three window sizes; no live-board mutation or out-of-range navigation.
