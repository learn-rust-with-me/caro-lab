#!/usr/bin/env bash
# Read-only CI workflow: diagnose original checkout, then generate a reviewable
# patch in the disposable worktree. Never push changes or hide original failure.
set -euo pipefail
cd "$(dirname "$0")/.."
report=reports/source-quality
mkdir -p "$report"
test -f Cargo.lock
base=$(git rev-parse HEAD)
printf '%s\n' "$base" > "$report/base-commit.txt"
fmt_rc=0
lint_rc=0
cargo fmt --all -- --check > "$report/original-format.log" 2>&1 || fmt_rc=$?
cargo clippy --locked --workspace --all-targets -- -D warnings > "$report/original-clippy.log" 2>&1 || lint_rc=$?
printf 'original_format_exit=%s\noriginal_clippy_exit=%s\n' "$fmt_rc" "$lint_rc" > "$report/result.txt"
cat "$report/result.txt"
if ((fmt_rc==0 && lint_rc==0)); then
    echo 'strict_source=PASS' | tee -a "$report/result.txt"
    exit 0
fi
# Run only compiler-generated suggestions; remaining warnings need review.
# Keep original failure even if the uncommitted proposal passes.
cargo fmt --all > "$report/proposal-format.log" 2>&1
git diff --binary -- '*.rs' > "$report/rustfmt.patch"
fix_rc=0
cargo clippy --fix --locked --workspace --all-targets --allow-dirty > "$report/proposal-clippy-fix.log" 2>&1 || fix_rc=$?
cargo fmt --all >> "$report/proposal-format.log" 2>&1
git diff --check > "$report/proposal-diff-check.log" 2>&1 || {
    echo 'proposal_diff_check=FAIL' | tee -a "$report/result.txt"
    exit 1
}
# No config, dependencies, workflow or non-Rust edits are included.
if git diff --name-only | grep -Ev '\.rs$' > "$report/unexpected-files.txt"; then
    echo 'proposal_unexpected_files=FAIL' | tee -a "$report/result.txt"
    exit 1
fi
git diff --binary -- '*.rs' > "$report/rustfmt-clippy-proposal.patch"
git diff --stat -- '*.rs' > "$report/proposal-stat.txt"
proposal_rc=0
cargo clippy --locked --workspace --all-targets -- -D warnings > "$report/proposal-strict-clippy.log" 2>&1 || proposal_rc=$?
printf 'proposal_clippy_fix_exit=%s\nproposal_strict_clippy_exit=%s\nstrict_source=FAIL_ORIGINAL\n' "$fix_rc" "$proposal_rc" | tee -a "$report/result.txt"
cat "$report/proposal-stat.txt"
exit 1
