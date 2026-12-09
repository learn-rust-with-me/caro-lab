# Plan
Add seaf-core as a dependency-free workspace member. Add it only as a dev-dependency
of caro-engine so examples can exercise it without changing the production dependency
graph. Move paired scoring into the library; retain Caro's policy wrapper. Replace
the example's local loop with a bridge implementing the five traits. Preserve
the legacy manifest, journal, and report formats; retain separate audit replay.
Use the same stable selection helper in the writer and audit. Add deterministic
text-normalization example and tests for bounded trials, no holdout for neutral
training, tie order, errors, duplicate cases and non-game adapter.

The lockfile change is a local-package-only graph edit, not a regenerated
registry resolution; verify with cargo metadata --locked in CI. CI remains
baseline rather than strict-source acceptance. No authenticated independent
evaluator or security sandbox yet; all adapter implementations are trusted.
