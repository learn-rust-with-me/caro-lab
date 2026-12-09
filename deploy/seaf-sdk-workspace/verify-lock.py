"""Verify standalone dependency identities before any build.
Requires Python 3.11+ (stdlib only). Not a vulnerability scanner.
"""
import hashlib
import json
import pathlib
import re
import sys
import tomllib

EXPECTED = {"seaf-core", "seaf-ai-provider", "seaf-coding-agent", "seaf-sdk"}
MAX_BYTES = 16 * 1024 * 1024


def read(path):
    path = pathlib.Path(path)
    with path.open("rb") as f:
        raw = f.read(MAX_BYTES + 1)
    if not raw or len(raw) > MAX_BYTES:
        raise ValueError("empty or oversized input")
    return raw


def identities(raw):
    data = tomllib.loads(raw.decode("utf-8"))
    if data.get("version") != 4:
        raise ValueError("expected Cargo lock version 4")
    local, external = set(), set()
    for row in data["package"]:
        name, version = row["name"], row["version"]
        if not isinstance(name, str) or not isinstance(version, str):
            raise ValueError("invalid package identity")
        source = row.get("source")
        checksum = row.get("checksum")
        if source is None:
            if checksum is not None:
                raise ValueError("unexpected local checksum")
            target, key = local, (name, version)
        else:
            if not isinstance(source, str) or not isinstance(checksum, str):
                raise ValueError("unverifiable external dependency")
            if not re.fullmatch(r"[0-9a-f]{64}", checksum):
                raise ValueError("invalid external checksum")
            target, key = external, (name, version, source, checksum)
        if key in target:
            raise ValueError("duplicate package identity")
        target.add(key)
    return local, external


def verify(parent, child, meta, commit):
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("invalid source commit")
    pl, pe = identities(parent)
    cl, ce = identities(child)
    if {n for n, _ in cl} != EXPECTED or len(cl) != len(EXPECTED) or not cl <= pl:
        raise ValueError("standalone local package set changed")
    if not ce or not ce <= pe:
        raise ValueError("new or changed external dependency identity")
    if any(n.startswith(("caro-", "iced")) or n == "caro-lab" for n, *_ in ce):
        raise ValueError("domain/UI dependency in headless workspace")
    m = json.loads(meta)
    members = m["workspace_members"]
    packages = {p["id"]: p for p in m["packages"]}
    if len(members) != len(EXPECTED) or len(set(members)) != len(members):
        raise ValueError("invalid standalone members")
    if {(packages[p]["name"], packages[p]["version"]) for p in members} != cl:
        raise ValueError("metadata and lock members differ")
    if any(packages[p].get("source") is not None for p in members):
        raise ValueError("workspace member must be local")
    metadata_external = {(p["name"], p["version"], p["source"])
                         for p in packages.values() if p.get("source") is not None}
    if not metadata_external <= {(n, v, s) for n, v, s, _ in ce}:
        raise ValueError("metadata resolves package outside verified lock")
    return {
        "schema": "seaf-standalone-lock/1", "source_commit": commit,
        "parent_sha256": hashlib.sha256(parent).hexdigest(),
        "standalone_sha256": hashlib.sha256(child).hexdigest(),
        "local_members": sorted(n for n, _ in cl),
        "external_packages": len(ce), "parent_external_packages": len(pe),
        "external_identities_preserved": True,
        "vulnerability_audit_executed": False,
    }


def main():
    if len(sys.argv) != 6:
        raise SystemExit("usage: verify-lock.py PARENT CHILD METADATA NEW_REPORT COMMIT")
    parent, child, metadata, report, commit = sys.argv[1:]
    result = verify(read(parent), read(child), read(metadata), commit)
    with pathlib.Path(report).open("x", encoding="utf-8") as f:
        json.dump(result, f, indent=2, sort_keys=True)
        f.write("\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
