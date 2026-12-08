#!/usr/bin/env bash
# Baseline mode reports formatting debt; strict mode refuses it.
set -euo pipefail
cd "$(dirname "$0")/.."
baseline=0; bootstrap=0; extended=0
while (($#)); do
  case "$1" in
    --baseline) baseline=1;;
    --bootstrap) bootstrap=1;;
    --extended) extended=1;;
    *) echo "Usage: $0 [--baseline] [--bootstrap] [--extended]" >&2; exit 2;;
  esac
  shift
done
if (( bootstrap && !baseline )); then echo 'Use --bootstrap only with --baseline; strict mode requires an existing lockfile.' >&2; exit 2; fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
report="${CARO_GATE_REPORT_DIR:-reports/quality-gate/$(date -u +%Y%m%dT%H%M%SZ)-$$}"
mkdir -p "$report"
if [[ -e "$report/steps.tsv" ]]; then echo "Report already exists: $report" >&2; exit 2; fi
printf 'step\tstatus\texit_code\n' > "$report/steps.tsv"
status=FAILED
finish() { local rc=$?; printf 'mode=%s\nstatus=%s\nexit_code=%s\nextended=%s\n' "$([[ $baseline == 1 ]] && echo baseline || echo strict)" "$status" "$rc" "$extended" > "$report/result.txt"; printf 'Quality gate: %s. Evidence: %s\n' "$status" "$report"; }
trap finish EXIT
step() {
  local name=$1 policy=$2 rc=0; shift 2
  printf '\n=== %s ===\n' "$name"
  "$@" > "$report/$name.log" 2>&1 || rc=$?
  if ((rc==0)); then printf '%s\tPASS\t0\n' "$name" >> "$report/steps.tsv"
  elif [[ "$policy" == advisory ]]; then printf '%s\tWARN\t%s\n' "$name" "$rc" >> "$report/steps.tsv"; echo "Advisory failure: $name (see log)" >&2
  else printf '%s\tFAIL\t%s\n' "$name" "$rc" >> "$report/steps.tsv"; tail -n 50 "$report/$name.log" >&2; return "$rc"; fi
}
csv_step() {
  local name=$1 rc=0; shift
  "$@" > "$report/$name.csv" 2> "$report/$name.log" || rc=$?
  if ((rc==0)) && [[ ! -s "$report/$name.csv" ]]; then rc=1; fi
  if ((rc==0)); then printf '%s\tPASS\t0\n' "$name" >> "$report/steps.tsv"
  else printf '%s\tFAIL\t%s\n' "$name" "$rc" >> "$report/steps.tsv"; tail -n 50 "$report/$name.log" >&2; return "$rc"; fi
}
if ! command -v cargo >/dev/null || ! command -v rustc >/dev/null; then status=BLOCKED; printf 'toolchain\tBLOCKED\t2\n' >> "$report/steps.tsv"; echo 'Install Rust with rustup first.' >&2; exit 2; fi
step cargo-version required cargo --version
step rustc-version required rustc -vV
step rustfmt-version required cargo fmt --version
step clippy-version required cargo clippy --version
if [[ ! -f Cargo.lock ]]; then
  if ((bootstrap)); then step lockfile required cargo generate-lockfile
  else status=BLOCKED; printf 'lockfile\tBLOCKED\t2\n' >> "$report/steps.tsv"; echo 'Missing Cargo.lock. Run --baseline --bootstrap once, review and commit Cargo.lock.' >&2; exit 2; fi
fi
if [[ ! -s Cargo.lock ]]; then status=BLOCKED; printf 'lockfile\tBLOCKED\t2\n' >> "$report/steps.tsv"; exit 2; fi
cp Cargo.lock "$report/Cargo.lock"
step metadata required cargo metadata --locked --no-deps --format-version 1
if ((baseline)); then step format advisory cargo fmt --all -- --check
else step format required cargo fmt --all -- --check; fi
step check required cargo check --locked --workspace --all-targets
step test required cargo test --locked --workspace --all-targets
if ((baseline)); then step clippy required cargo clippy --locked --workspace --all-targets
else step clippy required cargo clippy --locked --workspace --all-targets -- -D warnings; fi
if ((extended)); then
  step synthetic-storage-stress required cargo test --locked -p caro-selfplay --release synthetic_storage_1000 -- --ignored --nocapture
  step parallel-regression required cargo test --locked -p caro-selfplay --release parallel_matches_sequential -- --ignored
  csv_step engine-benchmark cargo run --locked --quiet -p caro-engine --example benchmark --release
  csv_step selfplay-benchmark cargo run --locked --quiet -p caro-selfplay --example benchmark --release -- 2
else
  printf 'synthetic-storage-stress\tSKIPPED\t-\nparallel-regression\tSKIPPED\t-\nengine-benchmark\tSKIPPED\t-\nselfplay-benchmark\tSKIPPED\t-\n' >> "$report/steps.tsv"
fi
if ((baseline)); then status=BASELINE_ONLY; else status=AUTOMATED_PASS; fi
