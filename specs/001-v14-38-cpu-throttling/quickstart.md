# Validation quickstart

Feature directory: specs/001-v14-38-cpu-throttling

This repository contains manually authored Spec Kit-compatible artifacts,
not an installed Specify CLI integration. Follow the official guide:
https://github.github.com/spec-kit/quickstart.html
When a Spec Kit integration is installed, select this feature directory
with SPECIFY_FEATURE_DIRECTORY. Keep machine-local feature.json untracked.

From the repository root, on the existing development branch:
    cargo fmt --all -- --check
    cargo test --locked -p caro-selfplay
    cargo test --locked --workspace
    cargo clippy --locked --workspace --all-targets -- -D warnings

Check the batch dashboard during one/two-worker fresh searches, low-load
recovery, cancellation, and resume. Test with temporary data only.
No live user data, dependency changes, or release side effects.
