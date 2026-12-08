# V14.19 release candidate

- Replaces wave barriers with bounded look-ahead scheduling across persistent workers. One outstanding job per worker; pending plus in-flight games limited to twice worker count. Current committing game is additional. Results committed in match-index order, with unchanged seed and journal schema. A partially committed match resumes sequentially. Uncommitted games are recalculated after cancellation. No hard process RAM limit; scheduling still pauses when the bounded reorder buffer fills or coordinator is writing.
- Existing ignored sequential-equivalence test now covers five games across two workers; added empty-range test. Existing cancellation test retained.
- History replay syncs an already present identical record before removing pending journal, protecting against retry after a previous sync error. Full cross-file atomicity remains absent.
- No Rust toolchain available; no compile, execution, performance or GUI verification. Remaining: official Renju/Swap2 conformance, per-worker checkpoint, hard resource caps/metrics, SQLite, UI framework, application refactor, security audit and final acceptance.
