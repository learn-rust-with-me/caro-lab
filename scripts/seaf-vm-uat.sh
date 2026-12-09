#!/usr/bin/env bash
# Operator-run on disposable Linux VM. No automatic install, image pull or AI approval.
set -euo pipefail
umask 077
export LC_ALL=C
source_sha=17448762ed07d0f99552062cb90d3a7a89cf682b
die() { printf '%s\n' "$*" >&2; exit 1; }
[[ $# -ge 3 ]] || die "usage: $0 SOURCE_CHECKOUT NEW_OUTPUT preflight|sandbox|prepare|implement [IMAGE_ID|MODEL] [PLAN_SHA]"
checkout="$(realpath "$1")"
out="$(realpath -m "$2")"
stage="$3"
shift 3
[[ "$(uname -s)" == Linux && "$(id -u)" != 0 ]] || die "Non-root Linux account required"
[[ "$(git -C "$checkout" rev-parse HEAD)" == "$source_sha" ]] || die "Wrong source SHA"
[[ -z "$(git -C "$checkout" status --porcelain --untracked-files=all)" ]] || die "Source checkout not clean"
[[ "$out" != "$checkout" && "$out/" != "$checkout/"* ]] || die "Output must be outside checkout"
cd "$checkout"
# Do not pass cloud credentials or external-consent configuration to examples.
unset OPENAI_API_KEY ANTHROPIC_API_KEY GEMINI_API_KEY GITHUB_TOKEN GH_TOKEN SSH_AUTH_SOCK SEAF_ALLOW_EXTERNAL
unset SEAF_AGENT_INPUT_ALLOWANCE SEAF_AGENT_MAX_OUTPUT SEAF_AGENT_PORT
cargo +1.100.1 --version >/dev/null
case "$stage" in
  preflight)
    [[ $# == 0 ]] || die "Unexpected arguments"
    [[ ! -e "$out" ]] || die "Use fresh output"
    mkdir -m 700 "$out"
    /usr/bin/podman --remote=false info --format '{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}' > "$out/podman.txt"
    [[ "$(cat "$out/podman.txt")" == "true v2" ]] || die "Rootless cgroup v2 required"
    curl --noproxy '*' --fail --silent --show-error --max-time 10 http://127.0.0.1:11434/api/version > "$out/ollama-version.json"
    printf '%s\n' "$source_sha" > "$out/source-sha.txt"
    printf '%s\n' "Preflight only; image and model still require operator review."
    ;;
  sandbox)
    [[ $# == 1 && "$1" =~ ^sha256:[0-9a-f]{64}$ ]] || die "Reviewed immutable image ID required"
    [[ "$(/usr/bin/podman --remote=false info --format '{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}')" == "true v2" ]] || die "Rootless cgroup v2 required"
    /usr/bin/podman --remote=false image exists "${1#sha256:}" || die "Reviewed image missing"
    [[ ! -e "$out" ]] || die "Use fresh output"
    cargo +1.100.1 run --locked -p seaf-coding-agent --example sandbox_acceptance -- "$1" "$out" 1024
    ;;
  prepare|implement)
    [[ $# == 1 || ( "$stage" == implement && $# == 2 ) ]] || die "Model and, for implement, reviewed plan SHA required"
    [[ "$1" =~ ^[a-zA-Z0-9_.:/-]{1,128}$ ]] || die "Invalid model label"
    export SEAF_AGENT_PROVIDER=ollama SEAF_AGENT_MODEL="$1" SEAF_AGENT_PORT=11434
    export SEAF_AGENT_TOKEN_BUDGET=120000
    export SEAF_BUDGET_LEDGER="$out/ledger"
    if [[ "$stage" == prepare ]]; then
      [[ $# == 1 && ! -e "$out" ]] || die "Use fresh output"
      mkdir -m 700 "$out"
      cargo +1.100.1 run --locked -p seaf-coding-agent --example budget_ledger -- init "$SEAF_BUDGET_LEDGER" 7 240000 0
      cargo +1.100.1 run --locked -p seaf-coding-agent --example live_provider_acceptance -- prepare "$out/live"
      cargo +1.100.1 run --locked -p seaf-coding-agent --example evolution -- show "$out/live/session" plan
    else
      [[ $# == 2 && "$2" =~ ^[0-9a-f]{64}$ ]] || die "Explicit reviewed plan digest required"
      cargo +1.100.1 run --locked -p seaf-coding-agent --example live_provider_acceptance -- implement "$out/live" "$2"
      cargo +1.100.1 run --locked -p seaf-coding-agent --example evolution -- show "$out/live/session" implementation
    fi
    ;;
  *) die "Unknown stage";;
esac
