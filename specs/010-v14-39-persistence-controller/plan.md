# Plan: Persistence Controller

1. Inspect exact branch, previous CI and state access. Apply only the
   five Rustfmt differences from failed run 48249439384 separately.
2. Define private PersistenceController state and Store boundary.
   DiskStore delegates directly to existing APIs. Tests inject a store
   that records attempted writes and can fail specific operations.
3. Move startup restore and completed record construction verbatim;
   route pending-history guards through a read-only accessor.
4. Extract autosave policies and normal/final adapters. Preserve the
   old normal update order and shutdown's forced history/session/prefs
   order; keep shutdown's existing ticket drain and project lock.
5. Add deterministic tests for retention, backoff, immediate structural
   save, five-second clock checkpoint, tombstone and partial shutdown
   flush retry. Retain existing history/session/preferences tests.
6. Run strict CI. Keep async persistence design separate until task
   coordination, serialized ownership and shutdown acknowledgements
   can be specified. Reconcile final V14.38 acceptance fixes later.
