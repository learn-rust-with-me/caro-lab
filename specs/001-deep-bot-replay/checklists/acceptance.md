# Acceptance checklist

- [ ] All expert returned moves satisfy caro-core legality.
- [ ] Immediate own win, single forced defense, broken four, double threat, blocked/exact and Renju fixtures pass.
- [ ] Deadline, cancellation, node limit and last completed depth validated.
- [ ] Completed depth measured, not inferred from max depth.
- [ ] Same seed and opening paired comparison with legacy engine; report score and time, no guarantee.
- [ ] Latest match final state, no stale selection after paging, empty/loading/error.
- [ ] Step/seek boundaries, corrupt move handling, read-only board and unchanged live match.
- [ ] Light/dark, 1024x768, 1280x800, 1440x900, keyboard focus and disabled state.
- [ ] Locked Linux/Windows CI and security gates pass on exact commit.
- [ ] No merge without approval.
