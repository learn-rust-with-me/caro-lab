# Plan

Add seaf-sdk crate with existing dependencies only. Validate registered metric rules and all observation fields, enforce bounded state and exclusive append-only publication under OS lock. Use Snapshot policy and whole-tree digest to bind ticket; create existing Session only after review. Pin local registry digest and detect incomplete staging. Add CLI, tests, two synthetic policies and separate workspace template with actual Cargo lock reconciliation instructions. Document app-specific legacy constraints and remaining runtime gates.
