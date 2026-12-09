# Plan

1. Confirm baseline strict CI and retain exact evidence. Repair PR #26 inherited Clippy findings separately without weakening gates.
2. Add bounded SQLite TEXT/JSON encoding helpers and checked data-file open; apply to existing catalog, commit and scratch readers/writers.
3. Check known journal and worker paths, reuse byte caps, protect repair source and audit reads. No new persistence protocol.
4. Add 10 regression cases. Review diffs, publish isolated branch, verify strict CI.
5. Next Phase 3.4: completion delivery during pending-history failures. Whole-resource limits, summary semantic validation and real-device tests remain explicit follow-up.
