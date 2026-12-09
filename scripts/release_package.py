#!/usr/bin/env python3
"""Package and independently verify unsigned CARO LAB CI binaries.

No network, external dependencies, archive extraction, or executable launch in
verify mode. Native smoke only runs the local, just-built executable in pack.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
import unittest

TARGETS = {"windows-x86_64": "caro-lab.exe", "linux-x86_64": "caro-lab"}
HASH = re.compile(r"[0-9a-f]{64}")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    require(path.is_file() and not path.is_symlink(), f"Not a regular file: {path}")
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def check_architecture(path, target):
    with path.open("rb") as stream:
        header = stream.read(64)
        require(len(header) == 64, "Truncated executable")
        if target == "linux-x86_64":
            require(header[:6] == b"\x7fELF\x02\x01", "Expected little-endian ELF64")
            kind, machine = struct.unpack_from("<HH", header, 16)
            require(kind in (2, 3) and machine == 62, "Expected x86_64 ELF executable")
        else:
            require(header[:2] == b"MZ", "Expected PE executable")
            offset = struct.unpack_from("<I", header, 60)[0]
            require(64 <= offset <= path.stat().st_size - 26, "Invalid PE offset")
            stream.seek(offset)
            pe = stream.read(26)
            require(pe[:4] == b"PE\0\0", "Invalid PE signature")
            require(struct.unpack_from("<H", pe, 4)[0] == 0x8664, "Expected x86_64 PE")
            require(struct.unpack_from("<H", pe, 24)[0] == 0x20B, "Expected PE32+")


def identity(args):
    require(re.fullmatch(r"[0-9a-f]{40}", args.commit), "Invalid source commit")
    require(args.run_id > 0 and args.attempt > 0, "Invalid workflow identity")
    packages = json.loads(args.metadata.read_text(encoding="utf-8"))["packages"]
    roots = [p for p in packages if p["name"] == "caro-lab"]
    require(len(roots) == 1, "Missing/ambiguous root package")
    version = roots[0]["version"]
    require(re.fullmatch(r"[0-9A-Za-z.+-]+", version), "Invalid package version")
    return {
        "schema_version": 1,
        "version": version,
        "source_commit": args.commit,
        "workflow_run_id": args.run_id,
        "workflow_attempt": args.attempt,
        "target": args.target,
        "binary": TARGETS[args.target],
        "cargo_lock_sha256": digest(args.lock),
        "native_cli_smoke": "passed",
        "signed": False,
    }


def build_digest(path, target):
    # GNU sha256sum emits either two spaces (text mode) or space + "*"
    # (binary mode, notably Git Bash on Windows). Accept exactly one record.
    report = path.read_text(encoding="utf-8")
    match = re.fullmatch(r"([0-9a-f]{64}) [ *]([^\r\n]+)\n?", report)
    require(match is not None, "Invalid build checksum")
    name = TARGETS[target]
    require(match[2] == f"target/release/{name}", "Wrong build checksum filename")
    return match[1]


def smoke(binary, info):
    binary = binary.resolve()
    env = os.environ.copy()
    env.pop("CARO_DATA_DIR", None)

    def call(flag, current_env):
        return subprocess.run(
            [str(binary), flag], cwd=binary.parent, env=current_env,
            check=True, capture_output=True, text=True, encoding="utf-8", timeout=30,
        ).stdout.strip()

    require(call("--version", env) == f"caro-lab {info['version']}", "Version smoke failed")
    expected = binary.parent / "data"
    require(Path(call("--print-data-dir", env)).resolve() == expected.resolve(),
            "Portable data-directory smoke failed")
    override = binary.parent / "smoke-data-override"
    env["CARO_DATA_DIR"] = str(override)
    require(Path(call("--print-data-dir", env)).resolve() == override.resolve(),
            "Explicit data-directory smoke failed")
    require(not expected.exists() and not override.exists(), "CLI smoke created data")
    env["CARO_DATA_DIR"] = "relative-invalid"
    bad = subprocess.run(
        [str(binary), "--print-data-dir"], cwd=binary.parent, env=env,
        capture_output=True, timeout=30,
    )
    require(bad.returncode != 0, "Relative data directory must fail")


def manifest(directory, name):
    return "".join(f"{digest(directory / file)}  {file}\n"
                   for file in (name, "BUILD-INFO.json", "README.txt"))


def package(args):
    info = identity(args)
    expected_hash = build_digest(args.build_checksum, args.target)
    require(digest(args.binary) == expected_hash, "Built executable checksum mismatch")
    check_architecture(args.binary, args.target)
    args.out.mkdir(parents=True, exist_ok=False)
    binary = args.out / info["binary"]
    shutil.copy2(args.binary, binary)
    require(digest(binary) == expected_hash, "Copy checksum mismatch")
    check_architecture(binary, args.target)
    smoke(binary, info)
    info.update(binary_sha256=expected_hash, binary_bytes=binary.stat().st_size)
    (args.out / "BUILD-INFO.json").write_text(
        json.dumps(info, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (args.out / "README.txt").write_text(
        "CARO LAB - unsigned CI build (not a published release)\n"
        "Verify SHA256SUMS.txt before use. Keep files together in a writable directory.\n"
        "Linux: chmod +x caro-lab; sha256sum -c SHA256SUMS.txt; ./caro-lab\n"
        "Windows: Get-FileHash .\\caro-lab.exe -Algorithm SHA256; compare SHA256SUMS.txt.\n"
        "Data defaults to the adjacent data directory. CARO_DATA_DIR can specify an absolute path.\n"
        "Use --version and --print-data-dir without starting the GUI.\n"
        "Back up existing data before upgrading. No automatic migration of the old location.\n"
        "Runtime desktop dependencies, GPU compatibility, signing and GUI acceptance remain separate.\n",
        encoding="utf-8")
    (args.out / "SHA256SUMS.txt").write_bytes(manifest(args.out, info["binary"]).encode("ascii"))
    return verify(args)


def verify(args):
    info = identity(args)
    name = info["binary"]
    wanted = {name, "BUILD-INFO.json", "README.txt", "SHA256SUMS.txt"}
    require(args.out.is_dir() and not args.out.is_symlink(), "Invalid artifact directory")
    require({p.name for p in args.out.iterdir()} == wanted, "Unexpected artifact files")
    expected_manifest = manifest(args.out, name)
    sums = args.out / "SHA256SUMS.txt"
    require(sums.is_file() and not sums.is_symlink(), "Missing checksum manifest")
    require(sums.read_bytes() == expected_manifest.encode("ascii"), "Manifest mismatch")
    binary = args.out / name
    check_architecture(binary, args.target)
    actual = digest(binary)
    require(actual == build_digest(args.build_checksum, args.target), "Build-report hash mismatch")
    info.update(binary_sha256=actual, binary_bytes=binary.stat().st_size)
    recorded = json.loads((args.out / "BUILD-INFO.json").read_text(encoding="utf-8"))
    require(recorded == info, "Build identity mismatch")
    return {"status": "verified", **info}


class VerificationTests(unittest.TestCase):
    def fixture(self, directory, target):
        from types import SimpleNamespace
        out = directory / "package"
        out.mkdir()
        meta = directory / "metadata.json"
        meta.write_text('{"packages":[{"name":"caro-lab","version":"0.14.37-rc.1"}]}')
        lock = directory / "Cargo.lock"
        lock.write_text("fixture")
        checksum = directory / "build.sha256"
        args = SimpleNamespace(
            out=out, target=target, metadata=meta, lock=lock, build_checksum=checksum,
            commit="a" * 40, run_id=1, attempt=1)
        name = TARGETS[target]
        header = bytearray(128)
        if target == "linux-x86_64":
            header[:6] = b"\x7fELF\x02\x01"
            struct.pack_into("<HH", header, 16, 3, 62)
        else:
            header[:2] = b"MZ"
            struct.pack_into("<I", header, 60, 64)
            header[64:68] = b"PE\0\0"
            struct.pack_into("<H", header, 68, 0x8664)
            struct.pack_into("<H", header, 88, 0x20B)
        (out / name).write_bytes(header)
        sha = digest(out / name)
        checksum.write_text(f"{sha}  target/release/{name}\n")
        info = identity(args)
        info.update(binary_sha256=sha, binary_bytes=len(header))
        (out / "BUILD-INFO.json").write_text(json.dumps(info))
        (out / "README.txt").write_text("fixture")
        (out / "SHA256SUMS.txt").write_bytes(manifest(out, name).encode("ascii"))
        return args

    def test_both_architectures_and_tampering(self):
        for target in TARGETS:
            with self.subTest(target=target), tempfile.TemporaryDirectory() as temp:
                args = self.fixture(Path(temp), target)
                self.assertEqual(verify(args)["status"], "verified")
                binary = args.out / TARGETS[target]
                binary.write_bytes(binary.read_bytes() + b"x")
                with self.assertRaises(ValueError):
                    verify(args)

    def test_wrong_commit_and_extra_file(self):
        with tempfile.TemporaryDirectory() as temp:
            args = self.fixture(Path(temp), "linux-x86_64")
            args.commit = "b" * 40
            with self.assertRaises(ValueError):
                verify(args)
            args.commit = "a" * 40
            (args.out / "extra").write_text("unexpected")
            with self.assertRaises(ValueError):
                verify(args)

    def test_checksum_text_and_binary_modes(self):
        for target, name in TARGETS.items():
            with self.subTest(target=target), tempfile.TemporaryDirectory() as temp:
                args = self.fixture(Path(temp), target)
                sha = digest(args.out / name)
                for marker in (" ", "*"):
                    for newline in ("\n", "\r\n"):
                        args.build_checksum.write_bytes(
                            f"{sha} {marker}target/release/{name}{newline}".encode("ascii"))
                        self.assertEqual(verify(args)["status"], "verified")
                for invalid in (
                    f"{sha} ?target/release/{name}\n",
                    f"{sha} **target/release/{name}\n",
                    f"{sha} *../target/release/{name}\n",
                    f"{sha} *target/release/{name}\n{sha} *target/release/{name}\n",
                ):
                    args.build_checksum.write_bytes(invalid.encode("ascii"))
                    with self.assertRaises(ValueError):
                        verify(args)

    def test_wrong_report_and_architecture(self):
        with tempfile.TemporaryDirectory() as temp:
            args = self.fixture(Path(temp), "windows-x86_64")
            args.build_checksum.write_text(f"{'0' * 64}  target/release/caro-lab.exe\n")
            with self.assertRaises(ValueError):
                verify(args)
            with self.assertRaises(ValueError):
                check_architecture(args.out / "caro-lab.exe", "linux-x86_64")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=["pack", "verify", "self-test"])
    parser.add_argument("--target", choices=TARGETS)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--metadata", type=Path)
    parser.add_argument("--lock", type=Path)
    parser.add_argument("--build-checksum", type=Path)
    parser.add_argument("--commit")
    parser.add_argument("--run-id", type=int)
    parser.add_argument("--attempt", type=int)
    args = parser.parse_args()
    if args.operation == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(VerificationTests)).wasSuccessful() else 1
    for field in ("target", "out", "metadata", "lock", "build_checksum", "commit", "run_id", "attempt"):
        require(getattr(args, field) is not None, f"Missing --{field.replace('_', '-')}")
    if args.operation == "pack":
        require(args.binary is not None, "Missing --binary")
    result = package(args) if args.operation == "pack" else verify(args)
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
