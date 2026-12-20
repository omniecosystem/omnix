# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0

import hashlib
import json
from pathlib import Path
import tempfile
import tomllib
import unittest

from stage_dart import ROOT, TARGETS, assemble


class DistributionTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.output = self.root / "sdk"
        crate = ROOT / "modules/storage/dart-api/rust/Cargo.toml"
        version = tomllib.loads(crate.read_text())["package"]["version"]
        for target, filename in TARGETS.items():
            folder = self.root / f"storage-{target}"
            key = f"{target}/sqlite"
            binary = folder / key / filename.format(package="omnix_storage")
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"sample")
            manifest = dict(schema=1, version=version, package="omnix_storage",
                            sha256={key: hashlib.sha256(b"sample").hexdigest()})
            (folder / "manifest.json").write_text(json.dumps(manifest))

    def test_loader_parity(self):
        for name in ("prebuilt_bridge.dart", "native_asset.dart"):
            relative = f"dart-api/tool/src/{name}"
            modules = ROOT / "modules"
            self.assertEqual((modules / "core" / relative).read_text(),
                             (modules / "storage" / relative).read_text())

    def test_manifest_only(self):
        assemble("storage", self.root, self.output)
        native = self.output / "native"
        self.assertEqual(list(native.iterdir()), [native / "manifest.json"])
        manifest = json.loads((native / "manifest.json").read_text())
        self.assertEqual(manifest["schema"], 2)
        self.assertEqual(len(list((self.root / "sdk-assets").iterdir())), 2)

    def test_reject_incomplete_matrix(self):
        manifest = self.root / "storage-android-arm64/manifest.json"
        data = json.loads(manifest.read_text())
        data["sha256"] = {}
        manifest.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "profiles"):
            assemble("storage", self.root, self.output)
        self.assertFalse(self.output.exists())

    def test_reject_corruption(self):
        next(self.root.rglob("*.dll")).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "Checksum"):
            assemble("storage", self.root, self.output)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
