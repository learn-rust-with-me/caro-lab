#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo check --workspace --all-targets
cargo test --workspace --all-targets
cargo test -p caro-selfplay parallel_matches_sequential --release -- --ignored
cargo clippy --workspace --all-targets
mkdir -p data/benchmarks
cargo run -p caro-engine --example benchmark --release > data/benchmarks/engine-v14-26.csv
printf '%s\n' 'Automated gate passed; GUI and recovery acceptance remain manual.'
