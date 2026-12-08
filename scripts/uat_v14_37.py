#!/usr/bin/env python3
"""V14.37 UAT. Only disposable data; never accepts live data paths."""
import argparse
import contextlib
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest

import release_package

ROOT = Path(__file__).resolve().parents[1]
GIB = 1024 ** 3
POS = [0, 30, 1, 32, 2, 34, 3, 36, 4]
LEGACY_SOURCE = "c22f343e20d9cf00b8d7d15e2d99e1be85595706"
PROFILES = {(100, 1), (100, 2), (1000, 2)}
MANUAL_CASES = [
    "Windows GUI launches and closes normally",
    "PvP: X/O, turn order, undo, legal terminal result",
    "PvE: first/second player and all three difficulties",
    "Rules: free, blocked ends, exact five, no-center opening",
    "Bot versus bot: watch, pause/resume, headless batch",
    "History: saved result, pagination, restart and session recovery",
    "Settings: theme/language, resize, DPI 100/125/150 percent, keyboard",
    "Copied legacy data: upgrade, verify, preserve original, rollback copy",
]
CROSS = ("missing_moves", "extra_moves", "mismatched_moves",
         "missing_history", "missing_matches", "mismatched_history")
RECOVERY = ("invalid_journal", "journal_mismatch", "pending_projection",
            "active_prefix_moves", "unresolved_moves", "store_errors", "pending_commits")


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def digest(path):
    return release_package.digest(path)


def dump(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False) + "\n",
                    encoding="utf-8")


def read_json(path):
    require(path.stat().st_size <= 4 * 1024 * 1024, "Unexpectedly large JSON report")
    return json.loads(path.read_text(encoding="utf-8-sig"))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, stderr=subprocess.STDOUT)


def source_identity():
    sha = git("rev-parse", "HEAD").decode().strip()
    require(re.fullmatch(r"[0-9a-f]{40}", sha), "Invalid source SHA")
    require(git("status", "--porcelain", "--untracked-files=no") == b"",
            "Use a clean tracked checkout for UAT")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        require(sha == os.environ.get("GITHUB_SHA"), "CI source SHA mismatch")
    lock = (ROOT / "Cargo.lock").read_bytes()
    canonical = git("show", "HEAD:Cargo.lock")
    require(lock.replace(b"\r\n", b"\n") == canonical.replace(b"\r\n", b"\n"),
            "Cargo.lock differs from committed lock")
    return {"source_commit": sha, "cargo_lock_sha256": hashlib.sha256(canonical).hexdigest()}


def physical_memory():
    if os.name == "nt":
        from ctypes import wintypes
        class Memory(ctypes.Structure):
            _fields_ = [("length", wintypes.DWORD), ("load", wintypes.DWORD)] + [
                (name, ctypes.c_ulonglong) for name in
                ("total", "available", "page_total", "page_available",
                 "virtual_total", "virtual_available", "extended_available")
            ]
        state = Memory()
        state.length = ctypes.sizeof(state)
        query = ctypes.WinDLL("kernel32", use_last_error=True).GlobalMemoryStatusEx
        query.argtypes = [ctypes.POINTER(Memory)]
        query.restype = wintypes.BOOL
        return int(state.total) if query(ctypes.byref(state)) else None
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) * 1024
    except OSError:
        pass
    return None


def host_info():
    total = physical_memory()
    return {"os": platform.system(), "architecture": platform.machine(),
            "logical_cpus": os.cpu_count(), "os_visible_physical_memory_bytes": total,
            "hosted_ci": os.environ.get("GITHUB_ACTIONS") == "true",
            "nominal_8g_profile": total is not None and 7 * GIB <= total <= 8.5 * GIB}


def regular_tree(root, skip_lock=False):
    """Hash files and directory structure, without following links."""
    result = {}
    for p in sorted(root.rglob("*"), key=lambda p: p.relative_to(root).as_posix()):
        rel = p.relative_to(root).as_posix()
        if skip_lock and rel == ".caro.lock":
            continue
        require(not p.is_symlink() and not (hasattr(p, "is_junction") and p.is_junction()),
                "Links/junctions not supported in UAT")
        if p.is_dir():
            result[rel] = {"kind": "directory"}
        elif p.is_file():
            result[rel] = {"kind": "file", "bytes": p.stat().st_size, "sha256": digest(p)}
        else:
            raise ValueError("Unsupported fixture entry: " + rel)
    return result


def evidence_manifest(directory):
    files = sorted((p for p in directory.rglob("*")
                   if p.is_file() and p != directory / "SHA256SUMS.txt"),
                   key=lambda p: p.relative_to(directory).as_posix())
    return "".join(f"{digest(p)}  {p.relative_to(directory).as_posix()}\n" for p in files)


def finish(directory, report):
    dump(directory / "summary.json", report)
    (directory / "SHA256SUMS.txt").write_bytes(evidence_manifest(directory).encode("utf-8"))


class Case:
    def __init__(self, output, kind):
        self.root = output.absolute()
        self.root.mkdir(parents=True, exist_ok=False)
        self.work = self.root / "work"
        self.evidence = self.root / "evidence"
        self.work.mkdir()
        self.evidence.mkdir()
        self.report = {"schema_version": 1, "kind": kind, "status": "failed",
                       "host": host_info(), "steps": [],
                       "run_id": os.environ.get("GITHUB_RUN_ID"),
                       "run_attempt": os.environ.get("GITHUB_RUN_ATTEMPT")}

    def check(self, name, ok, detail=None):
        self.report["steps"].append({"step": name, "pass": bool(ok), "detail": detail})
        require(ok, "UAT check failed: " + name)

    def command(self, name, argv, timeout=120, expected=0, env=None):
        stdout = self.evidence / (name + ".stdout.log")
        stderr = self.evidence / (name + ".stderr.log")
        started = time.monotonic()
        try:
            with stdout.open("wb") as out, stderr.open("wb") as err:
                result = subprocess.run([str(x) for x in argv], cwd=ROOT, env=env,
                                        stdout=out, stderr=err, timeout=timeout, check=False)
            ok = result.returncode == expected if expected is not None else result.returncode != 0
            self.check(name, ok, {"exit_code": result.returncode,
                                  "elapsed_seconds": round(time.monotonic() - started, 3)})
        except subprocess.TimeoutExpired:
            self.report["steps"].append({"step": name, "pass": False, "detail": "timeout"})
            raise
        return stdout

    def build(self, package, examples):
        target = ROOT / "target" / "uat-v14-37"
        argv = ["cargo", "build", "--locked", "--release", "--target-dir", target, "-p", package]
        for example in examples:
            argv += ["--example", example]
        self.command("rustc-version", ["rustc", "--version"])
        self.command("cargo-version", ["cargo", "--version"])
        env = os.environ.copy()
        env["CARGO_BUILD_JOBS"] = "2"
        self.command("locked-build", argv, timeout=1800, env=env)
        suffix = ".exe" if os.name == "nt" else ""
        tools = {name: target / "release/examples" / (name + suffix) for name in examples}
        self.report["tools_sha256"] = {name: digest(path) for name, path in tools.items()}
        self.check("source-and-lock-unchanged", source_identity() ==
                   {k: self.report[k] for k in ("source_commit", "cargo_lock_sha256")})
        return tools


def game(match_id, mode, date="2026-12-09"):
    # Synthetic rows conform to V14.36 save/watch schema, not user history.
    return {"schema_version": 1, "match_id": match_id, "date": date, "mode": mode,
            "rule": "Free", "no_center": False, "winner": 1, "reason": "board",
            "moves": POS, "level": 3, "private_field": "synthetic-do-not-export"}


def append_row(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8", newline="\n") as out:
        out.write(json.dumps(value, separators=(",", ":")) + "\n")


def seed_legacy(root):
    root.mkdir()
    watch = game("legacy-watch", "BotvBot")
    append_row(root / "history/2026-12-09.jsonl", watch)
    append_row(root / "history/2026-12-09.jsonl", game("legacy-human", "PvP"))
    append_row(root / "selfplay/2026-12-09/matches.jsonl", watch)
    for i, pos in enumerate(POS):
        date = "2026-12-08" if i < 4 else "2026-12-09"
        append_row(root / "selfplay" / date / "moves.jsonl",
                   {"match_id": "legacy-watch", "mode": "watch", "ply": i + 1,
                    "side": i % 2 + 1, "pos": pos, "source": "search"})
    dump(root / "history-pending.json", game("legacy-pending", "PvE", "2026-12-10"))
    (root / "settings").mkdir()
    dump(root / "settings/slot1.json", {"version": 1, "generation": 1,
         "preferences": {"light": False, "english": False, "heat": False,
                         "settings_open": True, "chart_window": 16, "workers": 1,
                         "watch_delay": 250}})


def audit_counts(report, histories, matches=None, moves=None):
    require(report.get("schema_version") == 1 and report["status"] == "consistent"
            and report["training_ready"] is True, "Audit schema or status not consistent")
    require(report["history"]["valid"] == histories, "Wrong history count")
    if matches is not None:
        require(report["matches"]["valid"] == matches, "Wrong match count")
    if moves is not None:
        require(report["moves"]["valid"] == moves, "Wrong move count")
    # RowCounts::json() exposes `duplicate` (singular) in schema v1.
    # Never default a missing counter to zero or accept a plural alias.
    for category in ("history", "matches", "moves"):
        row = report[category]
        require(all(type(row.get(k)) is int and row[k] >= 0
                    for k in ("valid", "invalid", "duplicate")),
                "Missing or invalid audit counters: " + category)
        require(row["invalid"] == 0 and row["duplicate"] == 0,
                "Invalid or duplicate physical rows: " + category)
    require(all(report["cross_validation"][k] == 0 for k in CROSS), "Cross-validation errors")
    rec = report["recovery"]
    require(rec["store_present"] is True and rec["active_batch"] is False
            and rec["legacy_pending"] is False and all(rec[k] == 0 for k in RECOVERY),
            "Missing commit store, pending or invalid recovery state")


def sqlite_status(root):
    db = root / "checkpoints/history-commits.sqlite"
    require(db.is_file(), "Missing migrated SQLite store")
    with contextlib.closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as conn:
        require(conn.execute("PRAGMA integrity_check").fetchone() == ("ok",), "SQLite corruption")
        version = conn.execute("PRAGMA user_version").fetchone()[0]
        rows = conn.execute("SELECT id,day,projected,conflict FROM history_commits ORDER BY id").fetchall()
    return {"schema": version, "rows": rows}


def migration(case):
    tools = case.build("caro-storage", ["backup", "history_store", "dataset_audit", "dataset_export"])
    w = case.work
    original, backup, migrated, rollback = (w / n for n in
                                          ("legacy", "pre-upgrade", "migrated", "rollback"))
    seed_legacy(original)
    before = regular_tree(original, skip_lock=True)
    dump(case.evidence / "legacy-files.json", before)
    case.report["fixture"] = {"kind": "synthetic-v14.36-schema", "reference": LEGACY_SOURCE}
    case.command("backup-legacy", [tools["backup"], "--backup", original, backup])
    case.command("verify-legacy-backup", [tools["backup"], "--verify", backup])
    case.command("restore-upgrade-copy", [tools["backup"], "--restore", backup, migrated])
    case.check("pre-upgrade-byte-parity", regular_tree(migrated, True) == before)
    case.command("migrate-recover", [tools["history_store"], "recover", migrated])
    first = sqlite_status(migrated)
    wanted = [("legacy-human", None, 1, 0), ("legacy-pending", "2026-12-10", 1, 0),
              ("legacy-watch", None, 1, 0)]
    case.check("migration-import-and-pending-recovery", first == {"schema": 1, "rows": wanted}, first)
    case.check("pending-file-consumed", not (migrated / "history-pending.json").exists())
    snapshot = regular_tree(migrated, True)
    case.check("legacy-history-preserved",
               all(snapshot.get(k) == v for k, v in before.items()
                   if k.startswith(("history/", "settings/", "selfplay/"))))
    case.command("recover-again", [tools["history_store"], "recover", migrated])
    case.check("sqlite-recovery-idempotent", sqlite_status(migrated) == first)
    result = case.command("audit-migrated", [tools["dataset_audit"], migrated, "--json"])
    audit_counts(read_json(result), 3, 1, 9)
    case.check("migrated-dataset-consistent", True)
    exported = w / "exported"
    case.command("export-migrated", [tools["dataset_export"], migrated, exported])
    manifest = read_json(exported / "manifest.json")
    case.check("export-counts", manifest["matches"] == 1 and manifest["moves"] == 9)
    expected = {"matches.jsonl", "moves.jsonl"}
    case.check("export-file-set", {f["path"] for f in manifest["files"]} == expected
               and len(manifest["files"]) == 2)
    for f in manifest["files"]:
        path = exported / f["path"]
        case.check("export-hash-" + path.name,
                   path.stat().st_size == f["bytes"] and digest(path) == f["sha256"])
    case.check("human-and-private-exclusion",
               "legacy-human" not in (exported / "matches.jsonl").read_text(encoding="utf-8")
               and "legacy-pending" not in (exported / "matches.jsonl").read_text(encoding="utf-8")
               and "private_field" not in (exported / "matches.jsonl").read_text(encoding="utf-8"))
    upgraded_backup = w / "upgraded-backup"
    case.command("backup-upgraded", [tools["backup"], "--backup", migrated, upgraded_backup])
    case.command("verify-upgraded-backup", [tools["backup"], "--verify", upgraded_backup])
    upgraded_copy = w / "upgraded-copy"
    case.command("restore-upgraded", [tools["backup"], "--restore", upgraded_backup, upgraded_copy])
    result = case.command("audit-restored-upgraded", [tools["dataset_audit"], upgraded_copy, "--json"])
    audit_counts(read_json(result), 3, 1, 9)
    case.check("upgraded-restore-consistent", sqlite_status(upgraded_copy) == first)
    migrated_before = regular_tree(migrated, True)
    case.command("refuse-overwrite", [tools["backup"], "--restore", backup, migrated], expected=None)
    case.check("existing-migrated-data-unchanged", regular_tree(migrated, True) == migrated_before)
    tampered = w / "tampered-backup"
    shutil.copytree(backup, tampered)
    with (tampered / "data/history/2026-12-09.jsonl").open("ab") as out:
        out.write(b"tampered\n")
    case.command("reject-tampered-backup", [tools["backup"], "--verify", tampered], expected=None)
    rejected = w / "rejected-restore"
    case.command("reject-tampered-restore", [tools["backup"], "--restore", tampered, rejected], expected=None)
    case.check("invalid-backup-not-published", not rejected.exists())
    case.command("rollback-to-new-copy", [tools["backup"], "--restore", backup, rollback])
    after = regular_tree(rollback, True)
    dump(case.evidence / "rollback-files.json", after)
    case.check("rollback-byte-exact", after == before)
    case.check("original-untouched", regular_tree(original, True) == before)
    case.command("verify-pre-upgrade-backup-again", [tools["backup"], "--verify", backup])
    case.report["rollback"] = {"byte_exact": True, "old_writer_executed": False,
                               "original_preserved": True}
    dump(case.evidence / "export-manifest.json", manifest)


def validate_stress(report, games, workers):
    require(report["schema_version"] == 1 and report["profile"] == "actual-engine",
            "Wrong engine report")
    require(report["status"] == "pass" and report["requested_games"] == games
            and report["completed_games"] == games and report["workers"] == workers,
            "Incomplete/wrong engine profile")
    require(report["completed"] is True and report["dataset_consistent"] is True
            and report["soft_memory_budget_pass"] is True
            and report["deadline_requested"] is False and report["engine_error"] is None
            and report["audit_error"] is None, "Stress or resource failure")
    rss, available = report["rss_sampled_peak_bytes"], report["available_sampled_min_bytes"]
    require(isinstance(rss, int) and 0 < rss < 2 * GIB
            and isinstance(available, int) and available >= 1536 * 1024 ** 2,
            "Sampled RAM policy failed")
    require(report["elapsed_seconds"] > 0 and report["games_per_minute"] > 0,
            "Invalid timing evidence")
    audit_counts(report["audit"], games, games)
    require(report["audit"]["moves"]["valid"] > 0, "No actual move evidence")


def stress(case, args):
    case.check("supported-profile", (args.games, args.workers) in PROFILES
               and 1 <= args.deadline <= 86400)
    case.report["profile"] = {"games": args.games, "workers": args.workers,
                              "deadline_seconds": args.deadline}
    if args.require_target_8g:
        case.check("target-8g-not-hosted", case.report["host"]["nominal_8g_profile"]
                   and not case.report["host"]["hosted_ci"])
    tools = case.build("caro-selfplay", ["stress"])
    temp = case.work / "isolated-temp"
    temp.mkdir()
    env = os.environ.copy()
    for key in ("TEMP", "TMP", "TMPDIR", "CARO_DATA_DIR"):
        env[key] = str(temp)
    # Cooperative engine deadline plus a bounded external watchdog.
    output = case.command("actual-engine", [tools["stress"], args.games, args.workers, args.deadline],
                          timeout=args.deadline + 180, env=env)
    report = read_json(output)
    dump(case.evidence / "engine-report.json", report)
    validate_stress(report, args.games, args.workers)
    data = Path(report["evidence_directory"]).resolve()
    case.check("isolated-engine-data", data.parent == temp.resolve()
               and data.name.startswith("caro-engine-stress-") and data.is_dir())
    dump(case.evidence / "engine-data-hashes.json", regular_tree(data, True))
    case.check("engine-counts-audit-memory", True)
    case.report["metrics"] = {k: report[k] for k in (
        "completed_games", "elapsed_seconds", "games_per_minute", "rss_sampled_peak_bytes",
        "available_sampled_min_bytes", "cpu_process_sampled_peak_pct", "cpu_system_sampled_peak_pct")}
    case.report["target_8g_evidence"] = bool(args.require_target_8g)


def windows_window(pid):
    from ctypes import wintypes
    user = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    user.EnumWindows.restype = wintypes.BOOL
    user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user.GetWindowThreadProcessId.restype = wintypes.DWORD
    user.IsWindowVisible.argtypes = [wintypes.HWND]
    user.IsWindowVisible.restype = wintypes.BOOL
    user.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    user.GetWindowTextW.restype = ctypes.c_int
    found = []

    @callback_type
    def visit(handle, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(handle):
            title = ctypes.create_unicode_buffer(512)
            user.GetWindowTextW(handle, title, len(title))
            if title.value.startswith("CARO LAB ") and title.value.endswith(" | Studio"):
                found.append((handle, title.value))
        return True

    user.EnumWindows(visit, 0)
    return found


def gui_smoke(case, executable):
    from ctypes import wintypes
    root = case.work / "gui-data"
    env = os.environ.copy()
    env["CARO_DATA_DIR"] = str(root)
    with (case.evidence / "gui.stdout.log").open("wb") as out, \
            (case.evidence / "gui.stderr.log").open("wb") as err:
        child = subprocess.Popen([str(executable)], cwd=executable.parent, env=env,
                                 stdout=out, stderr=err)
        try:
            until = time.monotonic() + 45
            windows = []
            while time.monotonic() < until:
                if child.poll() is not None:
                    break
                windows = windows_window(child.pid)
                if windows:
                    break
                time.sleep(0.2)
            case.check("studio-window-visible", len(windows) == 1,
                       [title for _, title in windows])
            case.command("second-instance", [executable], timeout=20, expected=1, env=env)
            error = (case.evidence / "second-instance.stderr.log").read_text(
                encoding="utf-8", errors="replace")
            case.check("second-instance-rejected-by-project-lock",
                       "Cannot open CARO LAB data" in error)
            user = ctypes.WinDLL("user32", use_last_error=True)
            user.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT,
                                          wintypes.WPARAM, wintypes.LPARAM]
            user.PostMessageW.restype = wintypes.BOOL
            case.check("window-close-request", user.PostMessageW(windows[0][0], 0x0010, 0, 0))
            case.check("graceful-gui-exit", child.wait(timeout=30) == 0)
            case.check("gui-created-valid-sqlite", sqlite_status(root)["schema"] == 1)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=10)


def windows(case, args):
    require(os.name == "nt", "Windows UAT requires native Windows")
    package = args.package.resolve()
    info = read_json(package / "BUILD-INFO.json")
    verified = read_json(args.verification)
    case.check("independent-build-identity", verified == {"status": "verified", **info}
               and info["source_commit"] == case.report["source_commit"]
               and info["cargo_lock_sha256"] == case.report["cargo_lock_sha256"]
               and info["target"] == "windows-x86_64" and info["binary"] == "caro-lab.exe")
    if case.report["host"]["hosted_ci"]:
        case.check("same-run-and-attempt", str(info["workflow_run_id"]) == case.report["run_id"]
                   and str(info["workflow_attempt"]) == case.report["run_attempt"])
    case.check("package-file-set", {p.name for p in package.iterdir()} ==
               {"caro-lab.exe", "BUILD-INFO.json", "README.txt", "SHA256SUMS.txt"})
    case.check("package-manifest", (package / "SHA256SUMS.txt").read_bytes() ==
               release_package.manifest(package, "caro-lab.exe").encode("ascii"))
    binary = package / "caro-lab.exe"
    case.check("package-binary-hash", digest(binary) == info["binary_sha256"]
               and binary.stat().st_size == info["binary_bytes"])
    release_package.check_architecture(binary, "windows-x86_64")
    portable = case.work / "portable"
    portable.mkdir()
    exe = portable / "caro-lab.exe"
    shutil.copy2(binary, exe)
    case.check("relocated-copy-hash", digest(exe) == info["binary_sha256"])
    release_package.smoke(exe, info)
    case.check("native-cli-smoke", True)
    case.report["binary_sha256"] = info["binary_sha256"]
    case.report["gui_executed"] = args.gui
    if args.gui:
        gui_smoke(case, exe)
    dump(case.evidence / "manual-uat-template.json",
         {"source_commit": info["source_commit"], "binary_sha256": info["binary_sha256"],
          "status": "pending-human-review", "cases": [
              {"id": i + 1, "description": text, "result": "pending", "notes": ""}
              for i, text in enumerate(MANUAL_CASES)]})


def review(case, args):
    required = {"migration-Linux", "migration-Windows", "stress-100-1", "stress-100-2",
                "stress-1000-2", "windows-package"}
    seen = {}
    for folder in sorted(args.inputs.iterdir()):
        if not folder.is_dir():
            continue
        require((folder / "SHA256SUMS.txt").read_bytes() ==
                evidence_manifest(folder).encode("utf-8"), "UAT evidence hash mismatch")
        report = read_json(folder / "summary.json")
        require(report["status"] == "pass"
                and all(report[k] == case.report[k] for k in
                        ("source_commit", "cargo_lock_sha256", "run_id", "run_attempt")),
                "Wrong or failed UAT evidence")
        if report["kind"] == "migration":
            key = "migration-" + report["host"]["os"]
            require(report["rollback"]["byte_exact"] is True
                    and report["rollback"]["original_preserved"] is True, "Rollback evidence missing")
            audit_counts(read_json(folder / "audit-migrated.stdout.log"), 3, 1, 9)
            audit_counts(read_json(folder / "audit-restored-upgraded.stdout.log"), 3, 1, 9)
            require(read_json(folder / "legacy-files.json") ==
                    read_json(folder / "rollback-files.json"), "Rollback hashes differ")
        elif report["kind"] == "stress":
            profile = report["profile"]
            key = f"stress-{profile['games']}-{profile['workers']}"
            require(report["host"]["os"] == "Windows", "Wrong stress platform")
            validate_stress(read_json(folder / "engine-report.json"),
                            profile["games"], profile["workers"])
        elif report["kind"] == "windows":
            key = "windows-package"
            require(report["host"]["os"] == "Windows", "Wrong package smoke host")
        else:
            raise ValueError("Unexpected UAT evidence kind")
        require(key in required and key not in seen, "Unexpected or duplicate UAT profile")
        seen[key] = report
    case.check("all-required-automated-uat-profiles", set(seen) == required, sorted(seen))
    dump(case.evidence / "automated-uat-details.json", seen)
    case.report["manual_target_acceptance"] = "pending"
    case.report["stable_release_authorized"] = False


class Tests(unittest.TestCase):
    def test_fixture_and_byte_hash(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "legacy"
            seed_legacy(root)
            original = regular_tree(root, True)
            (root / ".caro.lock").write_bytes(b"")
            self.assertEqual(regular_tree(root, True), original)
            self.assertEqual(len((root / "history/2026-12-09.jsonl").read_text().splitlines()), 2)
            self.assertEqual(sum(len(p.read_text().splitlines()) for p in
                                 root.glob("selfplay/*/moves.jsonl")), 9)
            (root / "history-pending.json").write_bytes(b"damaged")
            self.assertNotEqual(regular_tree(root, True), original)

    def test_new_report_only_and_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "report"
            case = Case(out, "fixture")
            finish(case.evidence, {"status": "pass"})
            self.assertEqual((case.evidence / "SHA256SUMS.txt").read_text(),
                             evidence_manifest(case.evidence))
            with self.assertRaises(FileExistsError):
                Case(out, "fixture")

    def test_real_audit_schema_v1_and_duplicate_rejections(self):
        # This fixture is the actual migration audit output from run 48039760192.
        fixture = ROOT / "tests/fixtures/uat-audit-v1.json"
        audit_counts(read_json(fixture), 3, 1, 9)
        for category in ("history", "matches", "moves"):
            for variant in ("missing", "plural", 1, "0", -1, False):
                with self.subTest(category=category, variant=variant):
                    bad = read_json(fixture)
                    row = bad[category]
                    if variant == "missing":
                        del row["duplicate"]
                    elif variant == "plural":
                        row["duplicates"] = row.pop("duplicate")
                    else:
                        row["duplicate"] = variant
                    with self.assertRaises(ValueError):
                        audit_counts(bad, 3, 1, 9)
        for key, value in (("schema_version", 2), ("store_present", False),
                           ("pending_commits", 1)):
            with self.subTest(key=key):
                bad = read_json(fixture)
                if key == "schema_version":
                    bad[key] = value
                else:
                    bad["recovery"][key] = value
                with self.assertRaises(ValueError):
                    audit_counts(bad, 3, 1, 9)

    def test_stress_rejects_wrong_counts_and_pending(self):
        counts = {"valid": 100, "invalid": 0, "duplicate": 0}
        audit = {"schema_version": 1, "status": "consistent", "training_ready": True,
                 "history": dict(counts),
                 "matches": dict(counts), "moves": dict(counts),
                 "cross_validation": dict.fromkeys(CROSS, 0),
                 "recovery": {"active_batch": False, "legacy_pending": False,
                              "store_present": True, **dict.fromkeys(RECOVERY, 0)}}
        report = {"schema_version": 1, "profile": "actual-engine", "status": "pass",
                  "requested_games": 100, "completed_games": 100, "workers": 2,
                  "completed": True, "dataset_consistent": True, "soft_memory_budget_pass": True,
                  "deadline_requested": False, "engine_error": None, "audit_error": None,
                  "rss_sampled_peak_bytes": 1, "available_sampled_min_bytes": 2 * GIB,
                  "elapsed_seconds": 1, "games_per_minute": 1, "audit": audit}
        validate_stress(report, 100, 2)
        with self.assertRaises(ValueError):
            validate_stress(report, 1000, 2)
        audit["recovery"]["pending_commits"] = 1
        with self.assertRaises(ValueError):
            validate_stress(report, 100, 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="kind", required=True)
    sub.add_parser("self-test")
    for kind in ("migration", "stress", "windows", "review"):
        p = sub.add_parser(kind)
        p.add_argument("--out", type=Path, required=True, help="new report directory")
        if kind == "stress":
            p.add_argument("--games", type=int, choices=(100, 1000), required=True)
            p.add_argument("--workers", type=int, choices=(1, 2), required=True)
            p.add_argument("--deadline", type=int, default=3600, metavar="SECONDS")
            p.add_argument("--require-target-8g", action="store_true")
        elif kind == "windows":
            p.add_argument("--package", type=Path, required=True)
            p.add_argument("--verification", type=Path, required=True,
                           help="windows.json from independent CI verification artifact")
            p.add_argument("--gui", action="store_true", help="interactive Windows desktop required")
        elif kind == "review":
            p.add_argument("--inputs", type=Path, required=True)
    args = parser.parse_args()
    if args.kind == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    case = Case(args.out, args.kind)
    try:
        case.report.update(source_identity())
        if args.kind == "migration":
            migration(case)
        else:
            {"stress": stress, "windows": windows, "review": review}[args.kind](case, args)
        case.report["status"] = "pass"
    except Exception as exc:
        case.report["error"] = f"{type(exc).__name__}: {exc}"
        print(case.report["error"], file=sys.stderr)
    finally:
        finish(case.evidence, case.report)
        print(json.dumps(case.report, indent=2, ensure_ascii=False))
    return 0 if case.report["status"] == "pass" else 1


if __name__ == "__main__":
    raise SystemExit(main())
