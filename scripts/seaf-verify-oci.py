#!/usr/bin/env python3
"""Inspect OCI archive without extraction. Integrity is not independent trust."""
import argparse
import hashlib
import json
import re
import tarfile
from pathlib import Path

SOURCE = "17448762ed07d0f99552062cb90d3a7a89cf682b"
DIGEST = re.compile(r"sha256:[0-9a-f]{64}\Z")
BASE = re.compile(r"(?:docker\.io/)?(?:library/)?rust@sha256:[0-9a-f]{64}\Z")
REVISION = re.compile(r"[0-9a-f]{40}\Z")
LIMIT = 4 * 1024**3


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest_file(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inspect(path):
    require(path.is_file() and 0 < path.stat().st_size <= LIMIT, "archive size")
    with tarfile.open(path, "r:*") as archive:
        members = {}
        for member in archive:
            name = member.name.removeprefix("./").rstrip("/")
            require(name not in members and not name.startswith("/")
                    and ".." not in name.split("/") and "\\" not in name,
                    "duplicate or unsafe archive path")
            require(member.isfile() or member.isdir(), "unexpected archive entry type")
            members[name] = member
            require(len(members) <= 10000, "too many entries")

        def read_json(name):
            member = members.get(name)
            require(member is not None and member.isfile() and member.size <= 2 * 1024**2,
                    "metadata size or missing: " + name)
            with archive.extractfile(member) as stream:
                return json.load(stream)

        verified = set()

        def descriptor(value, metadata=False):
            digest = value["digest"]
            require(isinstance(digest, str) and DIGEST.fullmatch(digest), "invalid digest")
            name = "blobs/sha256/" + digest[7:]
            member = members.get(name)
            require(member is not None and member.isfile() and
                    member.size == value["size"] and 0 <= member.size <= LIMIT,
                    "missing blob or wrong size")
            with archive.extractfile(member) as stream:
                require(hashlib.file_digest(stream, "sha256").hexdigest() == digest[7:],
                        "blob digest mismatch: " + digest)
            verified.add(name)
            return read_json(name) if metadata else None

        require(read_json("oci-layout")["imageLayoutVersion"] == "1.0.0", "OCI layout")
        index = read_json("index.json")
        require(index["schemaVersion"] == 2 and len(index["manifests"]) == 1,
                "expected one image manifest")
        desc = index["manifests"][0]
        manifest = descriptor(desc, True)
        require(manifest["schemaVersion"] == 2, "image manifest schema")
        config = descriptor(manifest["config"], True)
        require(config["os"] == "linux" and config["architecture"] == "amd64",
                "unexpected platform")
        layers = manifest["layers"]
        require(0 < len(layers) <= 100, "layer count")
        for layer in layers:
            descriptor(layer)
        require(len(config["rootfs"]["diff_ids"]) == len(layers), "layer/config mismatch")
        labels = config["config"]["Labels"]
        require(labels["org.opencontainers.image.revision"] == SOURCE and
                labels["io.seaf.scope"] == "synthetic-zero-dependency-fixture" and
                labels["io.seaf.independently-approved"] == "false", "scope labels")
        require(BASE.fullmatch(labels["io.seaf.base-image"]) and
                REVISION.fullmatch(labels["io.seaf.advisory-revision"]), "provenance labels")
        require(not config["config"].get("Volumes"), "implicit image volumes")
        require(config["config"].get("Entrypoint") == ["/bin/sh"], "entrypoint")
        env = dict(row.split("=", 1) for row in config["config"].get("Env", []))
        require(env.get("RUSTUP_HOME") == "/opt/seaf/rustup" and
                env.get("CARGO_HOME") == "/opt/seaf/cargo-home" and
                env.get("CARGO_NET_OFFLINE") == "true" and
                env.get("RUSTUP_TOOLCHAIN") == "1.100.1", "runtime environment")
        require(not any(key in env for key in (
            "OPENAI_API_KEY", "ANTHROPIC_API_KEY", "GEMINI_API_KEY", "GITHUB_TOKEN",
            "GH_TOKEN", "SSH_AUTH_SOCK", "CARGO_REGISTRIES_CRATES_IO_TOKEN")),
            "credential variable in image")
        require(all(not member.isfile() or not name.startswith("blobs/") or name in verified
                    for name, member in members.items()), "unreferenced blob")
        return {"schema": "seaf-fixture-oci-evidence/1", "source_commit": SOURCE,
                "archive_sha256": digest_file(path), "archive_bytes": path.stat().st_size,
                "manifest_digest": desc["digest"], "image_id": manifest["config"]["digest"],
                "layer_count": len(layers), "base_image": labels["io.seaf.base-image"],
                "advisory_revision": labels["io.seaf.advisory-revision"],
                "scope": labels["io.seaf.scope"], "integrity_verified": True,
                "independent_review_complete": False, "rootless_uat": False,
                "local_ai_uat": False, "release_eligible": False}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    parser.add_argument("--expected-sha256")
    args = parser.parse_args()
    if args.expected_sha256 is not None:
        require(re.fullmatch(r"[0-9a-f]{64}", args.expected_sha256) and
                digest_file(args.archive) == args.expected_sha256, "approved archive digest mismatch")
    print(json.dumps(inspect(args.archive), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
