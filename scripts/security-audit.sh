#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo audit --version >/dev/null || { echo 'Install cargo-audit explicitly: cargo install cargo-audit --locked' >&2; exit 1; }
test -f Cargo.lock || cargo generate-lockfile
cargo audit
