# Plan: Presentation extraction

Move the contiguous view methods as an inherent Game implementation in
a child module. Root accesses pub(super) view as before; private
view_sized remains local to the presentation module. Replace board_view
wildcard import with explicit symbols. Keep existing view body text and
clock/coordinate helpers. Compare extracted source against original
with only visibility normalized. Add strict branch checks without
triggering V14.38 long-running acceptance jobs. No engine/storage logic
changes and no new dependency. Future slices may introduce view models
and split controllers after this slice passes CI.
