# Feature Specification: V14.39 Phase 2 — Presentation extraction

Branch: dev/v14.39-architecture-ui
Status: initial refactoring slice; CI pending.

FR-001 Move Game::view and view_sized to src/app_view.rs. Keep body
content identical apart from view entry visibility (pub(super)).
FR-002 Keep exact messages, responsive breakpoints, widget properties,
history replay, explicit analysis and shutdown presentation.
FR-003 Replace parent-wide Iced imports with explicit presentation and
board imports. Keep startup/state/update/persistence in main.rs.
FR-004 Preserve existing APIs, rule/search behavior, storage schema,
Cargo.lock and all dependencies. No new automatic move ratings.
FR-005 Enable strict locked Windows/Linux resolve/check/test/Clippy/
Rustfmt on this branch. Leave V14.38 extended/package workflow conditions
unchanged. Verify exact source before accepting this slice.

Acceptance: no view body changes, no additional dependencies, prior tests
retained and both strict platform jobs plus audit/secret scan pass.
Desktop rendering equivalence remains manual UAT; not established by
a mechanical source move or hosted tests alone.
