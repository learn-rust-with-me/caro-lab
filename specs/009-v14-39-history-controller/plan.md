# Plan: History Controller

1. Verify presentation extraction baseline run 48246940793 and record
   five applicable successful jobs; historical V14.38 jobs are skipped.
2. Create src/history_controller.rs with private state and public(super)
   read-only getters. Keep current initial defaults.
3. Extract history methods from Game into an inherent impl in that module.
   Isolate pure page installation; preserve refresh ticket lifetime and
   all existing synchronization/guard conditions. Keep replay/analysis
   cleanup in the Game adapter.
4. Route main/app_view/arena_view reads through catalog accessors. Keep
   existing history_view persistence adapter and all database operations
   untouched. The UI layout is unchanged.
5. Relocate three existing tests and add four independent tests. Review
   exact diff and run the existing branch strict quality gates.
6. Only after CI, continue persistence/task coordination. Async paging,
   stable replay identities and GUI UAT are separate slices.

Source-specific V14.38 evidence: branch advanced to 36ec72d (tactical
candidate analysis) while V14.39 was prepared. Do not automatically
merge it; review and reconcile final accepted changes later.
