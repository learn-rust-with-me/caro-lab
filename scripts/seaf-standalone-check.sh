#!/usr/bin/env bash
# Extract a reviewed HEAD into a new directory; validate the reduced lock
# before compiling. No deployment, credentials, or model calls.
set -euo pipefail
if [[ $# -ne 1 ]]; then echo "usage: bash scripts/seaf-standalone-check.sh NEW_OUTPUT" >&2; exit 2; fi
repo="$(git rev-parse --show-toplevel)"
commit="$(git -C "$repo" rev-parse HEAD)"
if [[ -n "${EXPECTED_SHA:-}" ]]; then
  test "$commit" = "$EXPECTED_SHA"
fi
# Exclusive new output; keep extraction/test evidence even on failure.
mkdir -- "$1"
out="$(cd -- "$1" && pwd -P)"
case "$out/" in "$repo/"*) echo "output must be outside the repository" >&2; exit 2;; esac
mkdir "$out/workspace" "$out/evidence"
git -C "$repo" archive --format=tar "$commit" Cargo.lock \
  crates/seaf-core crates/seaf-ai-provider crates/seaf-coding-agent \
  crates/seaf-sdk deploy/seaf-sdk-workspace docs/SEAF-SDK.md > "$out/source.tar"
tar -xf "$out/source.tar" -C "$out/workspace"
cd "$out/workspace"
cp deploy/seaf-sdk-workspace/Cargo.toml Cargo.toml
cp Cargo.lock "$out/evidence/Cargo.lock.parent"
# Resolve before compiling anything. Retain the parent lock as the seed;
# do NOT generate-lockfile from scratch or bypass locked test/build.
cargo +1.100.1 --version | tee "$out/evidence/cargo-version.txt"
rustc +1.100.1 --version | tee "$out/evidence/rustc-version.txt"
cargo +1.100.1 metadata --format-version 1 > "$out/evidence/workspace-metadata.json"
python deploy/seaf-sdk-workspace/verify-lock.py \
  "$out/evidence/Cargo.lock.parent" Cargo.lock \
  "$out/evidence/workspace-metadata.json" "$out/evidence/lock-verification.json" "$commit"
cp Cargo.lock "$out/evidence/Cargo.lock"
cargo +1.100.1 metadata --locked --format-version 1 --no-deps > "$out/evidence/locked-metadata.json"
cargo +1.100.1 check --locked --workspace --all-targets 2>&1 | tee "$out/evidence/check.log"
cargo +1.100.1 test --locked --workspace --all-targets 2>&1 | tee "$out/evidence/test.log"
cargo +1.100.1 run --locked --quiet -p seaf-sdk --example multi_app | tee "$out/evidence/multi-app.jsonl"
cmp Cargo.lock "$out/evidence/Cargo.lock"
# Only success reaches this record. Do not treat partial evidence as a pass.
python - "$out/evidence" "$commit" <<'PY'
import hashlib, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
files = ("Cargo.lock", "Cargo.lock.parent", "lock-verification.json", "check.log", "test.log", "multi-app.jsonl")
result = {
    "schema": "seaf-standalone-ci/1",
    "source_commit": sys.argv[2],
    "status": "passed",
    "sha256": {name: hashlib.sha256((root / name).read_bytes()).hexdigest() for name in files},
    "production_changed": False,
    "release_eligible": False,
    "runtime_uat_executed": False,
}
with (root / "acceptance.json").open("x", encoding="utf-8") as f:
    json.dump(result, f, indent=2, sort_keys=True)
    f.write("\n")
print(json.dumps(result, indent=2))
PY
