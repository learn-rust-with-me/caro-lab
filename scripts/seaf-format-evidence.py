"""Temporary maintainer format-evidence transport for the consolidation branch.

Only serialize changes to already tracked, regular Rust source files.
No remote write, credential lookup, environment dump or candidate execution.
The consumer must verify exact commit and Git object identities before
creating a separate formatting commit. This is not an approval or a repair
of semantic Clippy issues.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

MAX_FILES = 128
MAX_FILE_BYTES = 256 * 1024
MAX_TOTAL_BYTES = 2 * 1024 * 1024
PREFIX = "SEAF-FMT "

def git(*args):
    return subprocess.check_output(["git", *args])

def record(value):
    print(PREFIX + json.dumps(value, ensure_ascii=True, separators=(",", ":")), flush=True)

def blob_id(data):
    return hashlib.sha1(b"blob " + str(len(data)).encode("ascii") + b"\0" + data).hexdigest()

def main():
    root = Path(git("rev-parse", "--show-toplevel").decode().strip())
    os.chdir(root)
    head = git("rev-parse", "HEAD").decode().strip()
    if not re.fullmatch(r"[0-9a-f]{40}", head) or head != os.environ["GITHUB_SHA"]:
        raise ValueError("checkout identity changed")
    if os.environ["GITHUB_REF"] != "refs/heads/feat/seaf-consolidation":
        raise ValueError("not the consolidation branch")
    subprocess.run(["git", "diff", "--check"], check=True)
    subprocess.run(["cargo", "+1.100.1", "fmt", "--all", "--", "--check"], check=True)
    paths = [p.decode("utf-8") for p in git("diff", "--name-only", "-z", "HEAD").split(b"\0") if p]
    if len(paths) > MAX_FILES or len(set(paths)) != len(paths):
        raise ValueError("unexpected changed path count")
    entries = []
    total = 0
    for path in sorted(paths):
        if not re.fullmatch(r"[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*\.rs", path):
            raise ValueError("non-Rust or unsafe path")
        if any(part in (".", "..") for part in path.split("/")):
            raise ValueError("unsafe path component")
        p = Path(path)
        if not p.is_file() or p.is_symlink():
            raise ValueError("not a regular source file")
        mode, kind, before = git("ls-tree", "HEAD", "--", path).decode().split("\t", 1)[0].split()
        if mode not in ("100644", "100755") or kind != "blob":
            raise ValueError("unexpected source mode")
        if git("diff", "--name-status", "HEAD", "--", path).decode().split()[0] != "M":
            raise ValueError("only modifications are allowed")
        raw = p.read_bytes()
        total += len(raw)
        if not raw or len(raw) > MAX_FILE_BYTES or total > MAX_TOTAL_BYTES:
            raise ValueError("format evidence size limit")
        old = git("show", f"HEAD:{path}")
        if blob_id(old) != before:
            raise ValueError("original blob mismatch")
        new = blob_id(raw)
        if new == before:
            raise ValueError("format evidence contains an unchanged blob")
        contents = raw.decode("utf-8", errors="strict")
        # Chunk the JSON log records, not byte offsets; avoid partial UTF-8.
        chunks = [contents[i:i + 1000] for i in range(0, len(contents), 1000)]
        entries.append((path, mode, before, new, raw, chunks))
    record({"schema": "seaf-format-evidence/1", "kind": "begin", "head": head,
            "count": len(entries), "total_bytes": total})
    for path, mode, before, new, raw, chunks in entries:
        record({"kind": "file", "path": path, "mode": mode, "before": before,
                "after": new, "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest(),
                "chunks": len(chunks)})
        for i, chunk in enumerate(chunks):
            record({"kind": "chunk", "path": path, "index": i, "text": chunk})
    record({"kind": "end", "head": head, "count": len(entries), "total_bytes": total})

if __name__ == "__main__":
    main()
