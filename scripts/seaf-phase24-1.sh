#!/usr/bin/env bash
# Dedicated disposable VM only. Every supplied digest requires operator review.
set -euo pipefail
umask 077
export LC_ALL=C
root="$(cd -- "$(dirname -- "$0")" && pwd -P)"
die() { printf '%s\n' "$*" >&2; exit 1; }
[[ $# -ge 3 ]] || die "usage: $0 SOURCE_CHECKOUT OUTPUT isolation ARCHIVE APPROVED_ARCHIVE_SHA | ai-prepare MODEL APPROVED_MODEL_SHA | ai-implement MODEL APPROVED_MODEL_SHA REVIEWED_PLAN_SHA"
checkout="$(realpath "$1")"
out="$(realpath -m "$2")"
stage="$3"
shift 3
[[ "$(uname -s)" == Linux && "$(id -u)" != 0 ]] || die "Dedicated non-root Linux account required"
[[ "$(git -C "$checkout" rev-parse HEAD)" == "17448762ed07d0f99552062cb90d3a7a89cf682b" ]] || die "Wrong frozen source"
[[ -z "$(git -C "$checkout" status --porcelain --untracked-files=all)" ]] || die "Source checkout not clean"
[[ "$out" != "$checkout" && "$out/" != "$checkout/"* ]] || die "Output must be outside checkout"
[[ "$out" != "$(dirname -- "$root")" && "$out/" != "$(dirname -- "$root")/"* ]] || die "Output must be outside harness"
unset OPENAI_API_KEY ANTHROPIC_API_KEY GEMINI_API_KEY GITHUB_TOKEN GH_TOKEN SSH_AUTH_SOCK SEAF_ALLOW_EXTERNAL

model_check() {
  [[ "$1" =~ ^[a-zA-Z0-9_.:/-]{1,128}$ && "$2" =~ ^[0-9a-f]{64}$ ]] || die "Explicit model label and reviewed SHA-256 required"
  curl --noproxy '*' --fail --silent --show-error --max-time 10 --max-filesize 1048576 \
    http://127.0.0.1:11434/api/tags |
    python3 -I -c 'import json,re,sys
name,expected=sys.argv[1:]
data=sys.stdin.buffer.read(1048577)
if len(data)>1048576: raise SystemExit("oversize model listing")
rows=[r for r in json.loads(data)["models"] if r.get("name")==name or r.get("model")==name]
if len(rows)!=1 or rows[0].get("digest","").removeprefix("sha256:")!=expected:
    raise SystemExit("reviewed model identity mismatch")
' "$1" "$2"
}

case "$stage" in
  isolation)
    [[ $# == 2 && "$2" =~ ^[0-9a-f]{64}$ ]] || die "Archive and independently approved SHA-256 required"
    [[ ! -e "$out" ]] || die "Use fresh output directory"
    [[ "$(/usr/bin/podman --remote=false info --format '{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}')" == "true v2" ]] || die "Rootless cgroup v2 required"
    archive="$(realpath "$1")"
    mkdir -m 700 "$out"
    python3 -I "$root/seaf-verify-oci.py" "$archive" --expected-sha256 "$2" > "$out/image-evidence.json"
    image="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["image_id"])' "$out/image-evidence.json")"
    [[ "$image" =~ ^sha256:[0-9a-f]{64}$ ]] || die "Invalid image ID"
    /usr/bin/podman --remote=false load --input "$archive" > "$out/image-load.txt"
    loaded="$(/usr/bin/podman --remote=false image inspect --format '{{.Id}}' "${image#sha256:}")"
    [[ "${loaded#sha256:}" == "${image#sha256:}" ]] || die "Loaded config digest differs"
    bash "$root/seaf-vm-uat.sh" "$checkout" "$out/sandbox" sandbox "$image"
    python3 -I -c 'import json,sys
p=json.load(open(sys.argv[1]))
if not (p["fixture"]=="seaf-sandbox-uat/2" and p["image_id"]==sys.argv[2]
        and p["positive_completed"] is True and p["negative_build_rejected"] is True
        and p["source_unchanged"] is True and p["release_eligible"] is False):
    raise SystemExit("unexpected sandbox acceptance")
print("Fixed-fixture rootless sandbox acceptance verified; no release authority.")
' "$out/sandbox/acceptance.json" "$image"
    ;;
  ai-prepare)
    [[ $# == 2 && ! -e "$out" ]] || die "Model, reviewed digest and fresh output required"
    model_check "$1" "$2"
    bash "$root/seaf-vm-uat.sh" "$checkout" "$out" prepare "$1"
    model_check "$1" "$2"
    python3 -I - "$out" "$1" "$2" <<'PY'
import json,sys,re
from pathlib import Path
out=Path(sys.argv[1])
p=json.loads((out/"live/prepare.json").read_text())
ledger=p["ledger"]
if not (p["status"]["stage"]=="planned" and p["provider_claimed"]=={"kind":"ollama","model":sys.argv[2]}
        and p["release_eligible"] is False and p["tests_executed"] is False
        and ledger["limit"]=={"calls":7,"tokens":240000,"micro_usd":0}
        and ledger["pending"] is None and ledger["frozen"] is False
        and ledger["remaining"]["micro_usd"]==0):
    raise SystemExit("unexpected provider or budget result")
plan=p["result"]["plan_sha256"]
if not re.fullmatch("[0-9a-f]{64}",plan): raise SystemExit("invalid plan digest")
with (out/"model-binding.json").open("x") as f:
    json.dump({"source_commit":"17448762ed07d0f99552062cb90d3a7a89cf682b","model":sys.argv[2],"observed_digest":sys.argv[3],
               "plan_sha256":plan,"ledger_head":ledger["head_sha256"],"release_eligible":False},f)
print("Plan ready for operator review; do not auto-confirm:",plan)
PY
    ;;
  ai-implement)
    [[ $# == 3 && "$3" =~ ^[0-9a-f]{64}$ ]] || die "Model, reviewed model digest, separately reviewed plan digest required"
    model_check "$1" "$2"
    cd "$checkout"
    cargo +1.100.1 run --locked -p seaf-coding-agent --example budget_ledger -- status "$out/ledger" |
      python3 -I -c 'import json,sys
b=json.load(open(sys.argv[1])); l=json.load(sys.stdin)
if not (b["source_commit"]=="17448762ed07d0f99552062cb90d3a7a89cf682b" and b["model"]==sys.argv[2]
        and b["observed_digest"]==sys.argv[3] and b["plan_sha256"]==sys.argv[4]
        and b["ledger_head"]==l["head_sha256"] and l["pending"] is None and l["frozen"] is False
        and l["limit"]=={"calls":7,"tokens":240000,"micro_usd":0}):
    raise SystemExit("model, reviewed plan or persistent ledger changed")
' "$out/model-binding.json" "$1" "$2" "$3"
    bash "$root/seaf-vm-uat.sh" "$checkout" "$out" implement "$1" "$3"
    model_check "$1" "$2"
    python3 -I - "$out" "$1" "$2" <<'PY'
import json,sys
from pathlib import Path
out=Path(sys.argv[1])
p=json.loads((out/"live/implementation.json").read_text())
l=p["ledger"]
if not (p["status"]["stage"]=="proposed" and p["provider_claimed"]=={"kind":"ollama","model":sys.argv[2]}
        and p["exact_reference_match"] is True and p["source_unchanged"] is True
        and p["tests_executed"] is False and p["release_eligible"] is False
        and l["limit"]=={"calls":7,"tokens":240000,"micro_usd":0}
        and l["remaining"]["micro_usd"]==0 and l["pending"] is None and l["frozen"] is False):
    raise SystemExit("live fixture acceptance failed")
with (out/"local-ai-acceptance.json").open("x") as f:
    json.dump({"schema":"seaf-local-ai-uat/1","source_commit":"17448762ed07d0f99552062cb90d3a7a89cf682b",
               "model":sys.argv[2],"observed_digest":sys.argv[3],"ledger":l,
               "exact_reference_match":True,"source_unchanged":True,
               "model_provenance_attested":False,"candidate_executed":False,"release_eligible":False},f)
print("Live synthetic proposal accepted; no generated code executed.")
PY
    ;;
  *) die "Unknown stage";;
esac
