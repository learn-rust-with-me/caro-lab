"""Synthetic OCI integrity regression; no container runtime required."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import tarfile
import tempfile
import unittest

inspect=runpy.run_path(str(Path(__file__).with_name("seaf-verify-oci.py")))["inspect"]
SOURCE="17448762ed07d0f99552062cb90d3a7a89cf682b"


def archive(path, fault=None):
    files={}
    def raw(name,data):
        files[name]=data
    def descriptor(data):
        digest=hashlib.sha256(data).hexdigest()
        raw("blobs/sha256/"+digest,data)
        return {"digest":"sha256:"+digest,"size":len(data)}
    def obj(value):
        return descriptor(json.dumps(value).encode())
    layer=descriptor(b"synthetic compressed layer bytes; no image execution")
    env=["RUSTUP_HOME=/opt/seaf/rustup","CARGO_HOME=/opt/seaf/cargo-home",
         "CARGO_NET_OFFLINE=true","RUSTUP_TOOLCHAIN=1.100.1"]
    if fault=="credential": env.append("GITHUB_TOKEN=synthetic-not-a-secret")
    config=obj({"os":"linux","architecture":"amd64","rootfs":{"diff_ids":[layer["digest"]]},
                "config":{"Labels":{"org.opencontainers.image.revision":SOURCE,
                    "io.seaf.scope":"synthetic-zero-dependency-fixture",
                    "io.seaf.independently-approved":"false","io.seaf.base-image":"rust@sha256:"+"1"*64,
                    "io.seaf.advisory-revision":"2"*40},"Entrypoint":["/bin/sh"],"Env":env}})
    manifest=obj({"schemaVersion":2,"config":config,"layers":[layer]})
    raw("oci-layout",b'{"imageLayoutVersion":"1.0.0"}')
    raw("index.json",json.dumps({"schemaVersion":2,"manifests":[manifest]}).encode())
    if fault=="tamper":
        name="blobs/sha256/"+layer["digest"][7:]
        files[name]=b"x"*len(files[name])
    if fault=="extra": raw("blobs/sha256/"+"3"*64,b"extra")
    if fault=="traversal": raw("../outside",b"invalid")
    with tarfile.open(path,"w") as tar:
        for name,data in files.items():
            item=tarfile.TarInfo(name); item.size=len(data)
            tar.addfile(item,io.BytesIO(data))


class Integrity(unittest.TestCase):
    def test_positive_and_negatives(self):
        with tempfile.TemporaryDirectory() as root:
            p=Path(root)/"fixture.tar"
            archive(p)
            result=inspect(p)
            self.assertTrue(result["integrity_verified"])
            self.assertFalse(result["rootless_uat"])
            self.assertFalse(result["release_eligible"])
            for fault in ("tamper","extra","traversal","credential"):
                with self.subTest(fault=fault):
                    archive(p,fault)
                    with self.assertRaises(ValueError): inspect(p)

if __name__=="__main__": unittest.main()
