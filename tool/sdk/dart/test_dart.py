# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0

import hashlib
import json
from pathlib import Path
import tempfile
import tomllib
import unittest
from unittest.mock import patch

from build_bridges import REGISTRY, prepare, registry_lock
from storage_ffi import stage as stage_storage_ffi
from stage_dart import APPLE_TARGETS, ROOT, TARGETS, assemble, library_name, sdk_version, stage


class DistributionTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.output = self.root / "sdk"
        crate = ROOT / "modules/storage/c-api/Cargo.toml"
        version = tomllib.loads(crate.read_text())["package"]["version"]
        for target, filename in (TARGETS | APPLE_TARGETS).items():
            folder = self.root / f"storage-{target}"
            hashes = {}
            for profile in ("sqlite", "qdrant"):
                key = f"{target}/{profile}"
                binary = folder / key / library_name("storage", target, profile)
                binary.parent.mkdir(parents=True)
                binary.write_bytes(key.encode())
                hashes[key] = hashlib.sha256(binary.read_bytes()).hexdigest()
            manifest = dict(schema=1, version=version, package="omnix_storage", sha256=hashes)
            (folder / "manifest.json").write_text(json.dumps(manifest))

    def test_storage_ffi_separates_apple_targets_and_engines(self):
        expected = {}
        for target in ("macos-arm64", "ios-arm64", "ios-sim-arm64"):
            for engine, stem in (("sqlite", "storage"), ("qdrant", "vector")):
                folder = self.root / target / engine
                folder.mkdir(parents=True)
                data = f"{target}/{engine}".encode()
                (folder / "libomnix_storage_c.dylib").write_bytes(data)
                (folder / "sha256").write_text(hashlib.sha256(data).hexdigest())
                expected[f"{target}-{engine}-c-libomnix_{stem}_c.dylib"] = data

        stage_storage_ffi(self.root, self.output)
        assets = self.output / "assets"
        self.assertEqual({p.name: p.read_bytes() for p in assets.iterdir()}, expected)
        manifest = json.loads((self.output / "omnix_storage/native/manifest.json").read_text())
        for data in expected.values():
            self.assertEqual(manifest["sha256"][data.decode() + "-c"],
                             hashlib.sha256(data).hexdigest())

    def test_storage_rejects_wrong_registry_version(self):
        stale = dict(version="0.0.0", checksum="a" * 64)
        with patch("build_bridges.registry_pin", return_value=stale):
            with self.assertRaisesRegex(ValueError, "Publish the matching"):
                prepare("storage", self.root / "stale")

    def test_release_uses_registry_without_checkout_patch(self):
        # New versions can be reviewed before the registry issues a checksum.
        for module in ("storage", "core"):
            rust = tomllib.loads((ROOT / "modules" / module / "rust/Cargo.toml").read_text())
            fixture = dict(version=rust["package"]["version"], checksum="a" * 64)
            with self.subTest(module=module), patch("build_bridges.registry_pin", return_value=fixture):
                self.check_registry_manifest(module)

    def test_core_rejects_stale_release_pin(self):
        stale = dict(version="0.0.0", checksum="a" * 64)
        with patch("build_bridges.registry_pin", return_value=stale):
            with self.assertRaisesRegex(ValueError, "Update the omnix-core registry pin"):
                prepare("core", self.root / "stale-core")

    def check_registry_manifest(self, module):
        work = self.root / module
        _, version = prepare(module, work)
        lock = tomllib.loads((work / "Cargo.lock").read_text())
        name = f"omnix-{module}"
        crate, = (p for p in lock["package"] if p["name"] == name)
        self.assertEqual(crate["source"], REGISTRY)
        self.assertRegex(crate["checksum"], r"^[0-9a-f]{64}$")
        manifest = tomllib.loads((work / "Cargo.toml").read_text())
        dependency = manifest.get("dependencies", {}).get(name)
        if dependency is None:
            dependency, = (target["dependencies"][name]
                           for target in manifest["target"].values()
                           if name in target.get("dependencies", {}))
        self.assertNotIn("path", dependency)
        self.assertEqual(dependency["version"], "=" + crate["version"])
        if module == "storage":
            self.assertEqual(version, manifest["package"]["version"])
        else:
            self.assertNotIn("omnix-agent", manifest["dependencies"])
            self.assertNotIn("omnix-agent", {dep["name"] for dep in lock["package"]})
        pubspec = ROOT / "modules" / module / "dart-api/pubspec.yaml"
        self.assertIn(f"version: {version}", pubspec.read_text().splitlines())

    def test_reject_stale_or_malformed_registry_pin(self):
        lock = '[[package]]\nname = "omnix-storage"\nversion = "1.2.3"\n'
        for version, checksum in [("1.2.2", "a" * 64), ("1.2.3", "invalid")]:
            with self.subTest(version=version, checksum=checksum):
                pin = {"version": version, "checksum": checksum}
                with self.assertRaisesRegex(ValueError, "registry"):
                    registry_lock("storage", lock, pin)

    def test_loader_parity(self):
        for name in ("native_asset.dart", "bridge_target.dart"):
            relative = f"dart-api/tool/src/{name}"
            modules = ROOT / "modules"
            self.assertEqual((modules / "core" / relative).read_text(),
                             (modules / "storage" / relative).read_text())

    def test_apple_storage_profiles_are_distinct(self):
        for target, filename in APPLE_TARGETS.items():
            with self.subTest(target=target):
                bundle = self.root / target
                key = f"{target}/sqlite"
                binary = bundle / key / library_name("storage", target, "sqlite")
                binary.parent.mkdir(parents=True)
                binary.write_bytes(target.encode())
                manifest = json.loads((self.root / "storage-windows-x64/manifest.json").read_text())
                manifest["sha256"] = {key: hashlib.sha256(binary.read_bytes()).hexdigest()}
                (bundle / "manifest.json").write_text(json.dumps(manifest))
                sdk = self.root / f"sdk-{target}"
                stage("storage", bundle, sdk)
                staged = json.loads((sdk / "native/manifest.json").read_text())
                self.assertEqual(staged["sha256"], {key + "-c": manifest["sha256"][key]})
                asset, = sdk.with_name(sdk.name + "-assets").iterdir()
                self.assertEqual(asset.name, f"{target}-sqlite-c-{binary.name}")
                self.assertEqual(asset.read_bytes(), binary.read_bytes())

    def test_core_release_profiles(self):
        version = sdk_version("core")
        for target, filename in (TARGETS | APPLE_TARGETS).items():
            folder = self.root / f"core-{target}"
            profiles = ["litertlm"] if target in APPLE_TARGETS else ["litertlm", "litertlm+model-installation"]
            hashes = {}
            for profile in profiles:
                key = f"{target}/{profile}"
                binary = folder / key / filename.format(package="omnix_core_c")
                binary.parent.mkdir(parents=True)
                binary.write_bytes(key.encode())
                hashes[key] = hashlib.sha256(key.encode()).hexdigest()
            (folder / "manifest.json").write_text(json.dumps(dict(
                schema=3, package="omnix_core", version=version, sha256=hashes)))
        assemble("core", self.root, self.output)
        self.assertEqual(len(list((self.root / "sdk-assets").iterdir())), 7)
        path = self.root / "core-ios-arm64/manifest.json"
        manifest = json.loads(path.read_text())
        for keys in [{}, {"ios-arm64/litertlm+model-installation": "0" * 64}]:
            manifest["sha256"] = keys
            path.write_text(json.dumps(manifest))
            with self.assertRaisesRegex(ValueError, "profiles"):
                assemble("core", self.root, self.root / "incomplete")

    def test_core_c_apple_candidates(self):
        version = sdk_version("core")
        for target in APPLE_TARGETS:
            with self.subTest(target=target):
                key = f"{target}/litertlm"
                bundle = self.root / target
                binary = bundle / key / "libomnix_core_c.dylib"
                binary.parent.mkdir(parents=True)
                binary.write_bytes(target.encode())
                checksum = hashlib.sha256(binary.read_bytes()).hexdigest()
                manifest = dict(schema=3, package="omnix_core", version=version,
                                sha256={key: checksum})
                (bundle / "manifest.json").write_text(json.dumps(manifest))
                output = self.root / f"sdk-{target}"
                stage("core", bundle, output)
                asset, = output.with_name(output.name + "-assets").iterdir()
                self.assertEqual(asset.name, f"{target}-litertlm-libomnix_core.dylib")
                self.assertEqual(asset.read_bytes(), binary.read_bytes())

    def test_core_c_distribution(self):
        version = sdk_version("core")
        key = "windows-x64/litertlm+model-installation"
        bundle = self.root / "core-c"
        binary = bundle / key / "omnix_core_c.dll"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"test")
        checksum = hashlib.sha256(binary.read_bytes()).hexdigest()
        manifest = dict(schema=3, package="omnix_core", version=version, sha256={key: checksum})
        (bundle / "manifest.json").write_text(json.dumps(manifest))
        stage("core", bundle, self.output)
        self.assertFalse((self.output / "lib/src/rust").exists())
        self.assertNotIn("flutter_rust_bridge", (self.output / "pubspec.yaml").read_text())
        self.assertEqual(json.loads((self.output / "native/manifest.json").read_text()), manifest)
        asset = self.root / "sdk-assets/windows-x64-litertlm-model-installation-omnix_core.dll"
        self.assertEqual(asset.read_bytes(), binary.read_bytes())

    def test_manifest_only(self):
        assemble("storage", self.root, self.output)
        native = self.output / "native"
        self.assertEqual(list(native.iterdir()), [native / "manifest.json"])
        manifest = json.loads((native / "manifest.json").read_text())
        self.assertEqual(manifest["schema"], 1)
        expected = {"android-arm64", "windows-x64", "ios-arm64", "ios-sim-arm64", "macos-arm64"}
        self.assertEqual(set(manifest["sha256"]), {f"{t}/{p}-c" for t in expected for p in ("sqlite", "qdrant")})
        self.assertEqual(len(list((self.root / "sdk-assets").iterdir())), 2 * len(expected))

    def test_device_cannot_substitute_for_simulator(self):
        device = self.root / "storage-ios-arm64/manifest.json"
        simulator = self.root / "storage-ios-sim-arm64/manifest.json"
        simulator.write_bytes(device.read_bytes())
        with self.assertRaisesRegex(ValueError, "ios-sim-arm64"):
            assemble("storage", self.root, self.output)
        self.assertFalse(self.output.exists())

    def test_missing_apple_artifact_blocks_release(self):
        (self.root / "storage-macos-arm64/manifest.json").unlink()
        with self.assertRaises(FileNotFoundError):
            assemble("storage", self.root, self.output)
        self.assertFalse(self.output.exists())

    def test_reject_incomplete_matrix(self):
        manifest = self.root / "storage-android-arm64/manifest.json"
        data = json.loads(manifest.read_text())
        del data["sha256"]["android-arm64/qdrant"]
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
