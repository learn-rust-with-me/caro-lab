"""Offline CLI acceptance; reviewed code only, no candidate execution.
Synthetic artifacts and ephemeral test keys are never published.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

SOURCE = "17448762ed07d0f99552062cb90d3a7a89cf682b"


def require(value, message):
    if not value:
        raise RuntimeError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def write_json(path, value):
    with path.open("x", encoding="utf-8") as out:
        json.dump(value, out, sort_keys=True, separators=(",", ":"))


def main():
    require(len(sys.argv) == 5, "workspace, private root, report and source required")
    workspace, root, report = (Path(p).resolve() for p in sys.argv[1:4])
    require(sys.argv[4] == SOURCE, "unexpected source identity")
    os.umask(0o077)
    root.mkdir(mode=0o700)
    home = root / "home"
    home.mkdir()
    env = {"PATH": "/usr/bin:/bin", "HOME": str(home), "LANG": "C", "LC_ALL": "C"}
    cases = []

    def run(args, success=True, parse=True):
        proc = subprocess.run(
            [str(a) for a in args], cwd=root, env=env,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60,
            check=False,
        )
        if (proc.returncode == 0) != success:
            # CLI inputs here are exclusively synthetic and contain no real secrets.
            raise RuntimeError(f"unexpected exit {proc.returncode}: {Path(args[0]).name} "
                               f"{args[1]}: {proc.stderr[:2000].decode(errors='replace')}")
        if not success:
            require(proc.returncode > 0, "negative case terminated by signal")
            return None
        if parse:
            return json.loads(proc.stdout)
        return proc.stdout

    target = workspace / "target/debug"
    evolution = target / "examples/evolution"
    rollback = target / "examples/rollback_manager"
    sdk = target / "seaf-sdk"

    # Process restart/replay, proposal-only gate, stale head and explicit rejection.
    eroot = root / "evolution"
    first = run([evolution, "demo", eroot])
    session = eroot / "session"
    export = eroot / "export"
    reopened = run([evolution, "status", session])
    require(first == reopened and reopened["stage"] == "proposed", "proposal replay")
    require(not reopened["release_eligible"] and not reopened["production_changed"],
            "proposal must not grant authority")
    before = {str(p.relative_to(export)): sha(p.read_bytes())
              for p in export.rglob("*") if p.is_file()}
    run([evolution, "show", session, "plan"])
    run([evolution, "show", session, "implementation"])
    run([evolution, "handoff", session, reopened["head_sha256"], "offline-uat"], success=False)
    run([evolution, "reject", session, "0" * 64, "stale-head"], success=False)
    require(run([evolution, "status", session]) == reopened, "rejected calls changed journal")
    run([evolution, "reject", session, reopened["head_sha256"], "offline-uat-rejection"])
    rejected = run([evolution, "status", session])
    require(rejected["stage"] == "rejected" and not rejected["release_eligible"],
            "rejection not durable")
    require(before == {str(p.relative_to(export)): sha(p.read_bytes())
                       for p in export.rglob("*") if p.is_file()}, "export changed")
    cases.append("evolution_process_reopen_reject_and_unchanged_export")

    # SDK independently reopens the hub on each CLI invocation.
    fixture = workspace / "crates/seaf-sdk/examples/fixtures"
    hub = root / "hub"
    run([sdk, "init", hub, fixture / "registry.json"])
    for file, app, metric in [
        ("caro-observation.json", "caro-lab", "missed-threats"),
        ("translator-observation.json", "ai-book-translator", "untranslated-segments"),
    ]:
        result = run([sdk, "observe", hub, fixture / file])
        require(result["application"] == app and result["selection"]["metric"] == metric,
                "wrong application selection")
        require(not result["ai_called"] and not result["session_created"] and
                not result["release_eligible"], "observation granted authority")
        run([sdk, "observe", hub, fixture / file], success=False)
    status = run([sdk, "status", hub])
    require({a["id"]: (a["observations"], a["session_attempts"])
             for a in status["applications"]} ==
            {"caro-lab": (1, 0), "ai-book-translator": (1, 0)},
            "duplicate or cross-app observation")
    require(not status["automatic_implementation"] and not status["release_eligible"],
            "unexpected SDK authority")
    cases.append("sdk_process_reopen_per_app_and_duplicate_rejection")

    # Ephemeral, test-only Ed25519 keypairs. Neither private keys nor opaque
    # synthetic artifact bytes are included in the uploaded report.
    keys = {}
    for name in ("release", "health", "evaluator"):
        path = root / f"{name}-test-key.pem"
        run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", path], parse=False)
        der = run(["openssl", "pkey", "-in", path, "-pubout", "-outform", "DER"],
                  parse=False)
        require(len(der) == 44 and der[:12].hex() == "302a300506032b6570032100",
                "unexpected Ed25519 public-key encoding")
        keys[name] = (path, der[12:])

    def sign(name, prefix, path, suffix):
        msg = root / f"{suffix}.message"
        sig = root / f"{suffix}.hex"
        msg.write_bytes(prefix + b"\0" + path.read_bytes())
        raw = run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey",
                   keys[name][0], "-in", msg], parse=False)
        require(len(raw) == 64, "unexpected signature size")
        sig.write_text(raw.hex(), encoding="ascii")
        return sig

    def identity(path, version, sequence):
        data = path.read_bytes()
        return {"version": version, "sequence": sequence, "sha256": sha(data),
                "bytes": len(data)}

    initial = root / "initial-opaque"
    initial.write_bytes(b"synthetic stable bytes; never execute")
    stable = identity(initial, "1.0.0", 7)
    scope = {"application": "caro-lab", "channel": "preview", "target": "linux-x86_64"}
    policy = root / "policy.json"
    write_json(policy, {**scope, "release_public_key_hex": keys["release"][1].hex(),
                        "health_public_key_hex": keys["health"][1].hex(), "initial": stable})
    store = root / "store"
    started = run([rollback, "init", store, policy, initial])
    require(started["stable"] == stable and started["stage"] == "stable",
            "initial stable identity")
    require(run([rollback, "status", store]) == started, "initial replay")
    evidence = []
    for name in ("quality", "acceptance", "ci"):
        p = root / f"{name}.json"
        write_json(p, {"synthetic": True, "release_eligible": False, "kind": name})
        evidence.append(p)

    def trial(previous, sequence, healthy):
        tag = str(sequence)
        candidate = root / f"opaque-{tag}"
        candidate.write_bytes(f"synthetic candidate {tag}; never execute".encode())
        next_id = identity(candidate, f"1.0.{sequence - 7}", sequence)
        manifest = root / f"manifest-{tag}.json"
        write_json(manifest, {**scope, "schema": "seaf-release-manifest/1",
            "previous": previous, "next": next_id, "source_commit": SOURCE,
            "ci_commit": SOURCE, "reviewed_candidate_commit": SOURCE,
            "quality_report_sha256": sha(evidence[0].read_bytes()),
            "acceptance_evidence_sha256": sha(evidence[1].read_bytes()),
            "ci_evidence_sha256": sha(evidence[2].read_bytes()),
            "evaluator_public_key_sha256": sha(keys["evaluator"][1])})
        sig = sign("release", b"SEAF-RELEASE-MANIFEST-v1", manifest, f"release-{tag}")
        args = [store, manifest, sig, candidate, *evidence, "600"]
        ticket = run([rollback, "ticket", *args])
        run([rollback, "begin", *args, "0" * 64], success=False)
        active = run([rollback, "begin", *args, ticket["ticket_sha256"]])
        require(active["stage"] == "trial" and active["stable"] == previous and
                active["high_water"] == next_id, "incorrect trial state")
        require(run([rollback, "status", store]) == active, "trial replay")
        selected = run([rollback, "resolve", store])
        require(selected["trial"] and selected["artifact"] == next_id and
                not selected["execution_authorized"] and
                sha(Path(selected["path"]).read_bytes()) == next_id["sha256"],
                "trial selection identity or authority")
        health = root / f"health-{tag}.json"
        write_json(health, {"schema": "seaf-trial-health/1",
            "trial_head_sha256": active["head_sha256"],
            "artifact_sha256": next_id["sha256"], "healthy": healthy,
            "observed_at": int(time.time())})
        bad = root / f"bad-{tag}.hex"
        bad.write_text("0" * 128, encoding="ascii")
        run([rollback, "health", store, health, bad], success=False)
        require(run([rollback, "status", store]) == active, "bad signature mutated store")
        good = sign("health", b"SEAF-TRIAL-HEALTH-v1", health, f"health-{tag}")
        final = run([rollback, "health", store, health, good])
        wanted = next_id if healthy else previous
        require(final["stable"] == wanted and final["high_water"] == next_id and
                final["stage"] == "stable" and final["trial"] is None and
                not final["installation_authorized"], "health transition or replay floor")
        require(run([rollback, "status", store]) == final, "health result replay")
        selected = run([rollback, "resolve", store])
        require(not selected["trial"] and selected["artifact"] == wanted and
                not selected["execution_authorized"] and
                sha(Path(selected["path"]).read_bytes()) == wanted["sha256"],
                "stable selection")
        run([rollback, "ticket", *args], success=False)
        return wanted

    stable = trial(stable, 8, False)
    cases.append("signed_unhealthy_trial_rollback_reopen_and_replay_rejection")
    stable = trial(stable, 9, True)
    require(stable["sequence"] == 9, "healthy promotion")
    cases.append("signed_healthy_trial_promotion_and_stale_signature_rejection")

    # Record the absence or presence of prerequisites; do not pull/run images.
    podman = Path("/usr/bin/podman")
    preflight = {"podman_installed": podman.is_file(), "rootless_cgroup_v2": None,
                 "reviewed_image_provided": False}
    if podman.is_file():
        try:
            proc = subprocess.run([str(podman), "info", "--format",
                "{{.Host.Security.Rootless}} {{.Host.CgroupVersion}}"],
                cwd=root, env=env, capture_output=True, timeout=20, check=False)
            preflight["rootless_cgroup_v2"] = (
                proc.returncode == 0 and proc.stdout.decode().strip() == "true v2")
        except (OSError, subprocess.TimeoutExpired, UnicodeDecodeError):
            preflight["rootless_cgroup_v2"] = False
    result = {"schema": "seaf-offline-runtime-uat/1", "source_commit": SOURCE,
              "status": "passed", "synthetic": True, "cases": cases,
              "podman_preflight": preflight, "live_provider_uat": False,
              "sandbox_uat": False, "real_power_loss_uat": False,
              "real_app_deployment_uat": False, "independent_review_complete": False,
              "production_changed": False, "release_eligible": False}
    write_json(report, result)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
