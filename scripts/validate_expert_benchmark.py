#!/usr/bin/env python3
"""Validate actual Expert CSV and optimized desktop build; no release claim."""
import argparse
import csv
import io
import json
import os
from pathlib import Path
import subprocess
import tomllib
import unittest

from uat_v14_37 import digest, host_info, require, source_identity

ROOT = Path(__file__).resolve().parents[1]
FIELDS = (
    "position", "engine", "elapsed_ms", "move", "completed_depth", "nodes",
    "tactical_nodes", "proof_nodes", "proven_win", "refuted_root_moves",
    "table_allocated", "table_bytes", "table_entries",
)


def bounded(row, name, maximum=None):
    value = int(row[name])
    require(value >= 0 and (maximum is None or value <= maximum), "Invalid " + name)
    return value


def boolean(row, name):
    require(row[name] in ("true", "false"), "Invalid " + name)
    return row[name] == "true"


def parse_rows(stream):
    reader = csv.DictReader(stream)
    require(tuple(reader.fieldnames or []) == FIELDS, "Unexpected benchmark schema")
    expected = {(i, engine) for i in range(3) for engine in ("legacy", "expert")}
    seen = set()
    result = []
    for row in reader:
        require(None not in row and all(v is not None for v in row.values()),
                "Malformed CSV row")
        pos = bounded(row, "position", 2)
        engine = row["engine"]
        key = (pos, engine)
        require(key in expected and key not in seen, "Unexpected or duplicate fixture")
        seen.add(key)
        item = {
            "position": pos, "engine": engine,
            "elapsed_ms": bounded(row, "elapsed_ms"),
            "move": bounded(row, "move", 224),
        }
        if engine == "legacy":
            require(all(row[name] == "" for name in FIELDS[4:]),
                    "Unexpected legacy diagnostics")
        else:
            depth = bounded(row, "completed_depth", 13)
            nodes = bounded(row, "nodes", 200000)
            proof = bounded(row, "proof_nodes", nodes)
            tactical = bounded(row, "tactical_nodes", nodes - proof)
            proven = boolean(row, "proven_win")
            refuted = bounded(row, "refuted_root_moves", 24)
            allocated = boolean(row, "table_allocated")
            size = bounded(row, "table_bytes", 8 * 1024 * 1024)
            entries = bounded(row, "table_entries", 32768)
            require(allocated or (size == 0 and entries == 0),
                    "Unavailable table has allocation")
            require(entries == 0 or size > 0, "Stored entries without table")
            require(not proven or proof > 0, "Proof result without proof nodes")
            item.update(completed_depth=depth, nodes=nodes, proof_nodes=proof,
                        tactical_nodes=tactical, proven_win=proven,
                        refuted_root_moves=refuted, table_allocated=allocated,
                        table_bytes=size, table_entries=entries)
        result.append(item)
    require(seen == expected, "Missing benchmark fixtures")
    return result


def emit(path, data):
    report = {
        **source_identity(), "host": host_info(),
        "run_id": os.environ.get("GITHUB_RUN_ID"),
        "run_attempt": os.environ.get("GITHUB_RUN_ATTEMPT"),
        **data,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    path.write_text(text, encoding="utf-8")
    print(text)


def validate(args):
    with args.csv.open(encoding="utf-8-sig", newline="") as stream:
        rows = parse_rows(stream)
    emit(args.out, {"status": "pass", "kind": "position-benchmark",
                    "csv_sha256": digest(args.csv), "rows": rows,
                    "scope": "Measured position diagnostics, not a win-rate test"})


def desktop(args):
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["package"]["version"]
    binary = ROOT / "target" / "release" / ("caro-lab.exe" if os.name == "nt" else "caro-lab")
    require(binary.is_file() and binary.stat().st_size > 0, "Missing built binary")
    result = subprocess.run([str(binary), "--version"], cwd=ROOT, capture_output=True,
                            text=True, timeout=30, check=True)
    require(result.stdout.strip() == "caro-lab " + version, "Version smoke mismatch")
    emit(args.out, {"status": "pass", "kind": "pre-RC-engineering-build",
                    "version": version, "binary_sha256": digest(binary),
                    "binary_bytes": binary.stat().st_size, "cli_version": result.stdout.strip(),
                    "gui_tested": False, "release_authorized": False})


class Tests(unittest.TestCase):
    def fixture(self):
        out = io.StringIO()
        writer = csv.writer(out)
        writer.writerow(FIELDS)
        for pos in range(3):
            writer.writerow([pos, "legacy", 1, 112] + [""] * 9)
            writer.writerow([pos, "expert", 10, 112, 3, 100, 60, 20,
                             "false", 1, "true", 8192, 12])
        return out.getvalue()

    def test_valid(self):
        self.assertEqual(len(parse_rows(io.StringIO(self.fixture()))), 6)

    def test_missing(self):
        with self.assertRaises(ValueError):
            parse_rows(io.StringIO("\n".join(self.fixture().splitlines()[:-1])))

    def test_bound(self):
        with self.assertRaises(ValueError):
            parse_rows(io.StringIO(self.fixture().replace(",8192,12", ",8388609,12")))

    def test_node_subsets(self):
        with self.assertRaises(ValueError):
            parse_rows(io.StringIO(self.fixture().replace(",100,60,20,", ",100,90,20,")))

    def test_duplicate(self):
        data = self.fixture()
        with self.assertRaises(ValueError):
            parse_rows(io.StringIO(data + data.splitlines()[1] + "\n"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="kind", required=True)
    sub.add_parser("self-test")
    for name in ("validate", "desktop"):
        command = sub.add_parser(name)
        command.add_argument("--out", type=Path, required=True)
        if name == "validate":
            command.add_argument("--csv", type=Path, required=True)
    args = parser.parse_args()
    if args.kind == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    {"validate": validate, "desktop": desktop}[args.kind](args)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
