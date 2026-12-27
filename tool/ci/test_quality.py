# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
import unittest
from unittest.mock import patch

from quality import CHECKS, MODULES, normalized, select
from tested_merge import already_tested


class QualityTest(unittest.TestCase):
    def test_unknown_and_manual(self):
        for paths in (None, ["modules/unknown/api.rs"], ["rust/src/main.rs", "unknown"]):
            result = select(paths)
            self.assertEqual(result["modules"], sorted(MODULES))
            self.assertTrue(all(result[key] for key in CHECKS))

    def test_local_version_rollout(self):
        paths = ["modules/core/rust/Cargo.toml", "modules/storage/rust/Cargo.toml",
                 "modules/nexus/dart-api/rust/Cargo.lock",
                 "modules/agent/rust/backend/Cargo.toml", "rust/Cargo.toml",
                 "tool/ci/quality.py", "tool/sdk/dart/stage_dart.py"]
        result = select(paths, lambda p: p.endswith(("Cargo.toml", "Cargo.lock")))
        self.assertEqual(result["modules"], ["core", "storage"])
        self.assertEqual({key for key in CHECKS if result[key]}, {"kotlin"})

    def test_version_filter_keeps_feature_and_registry_changes(self):
        manifest = '[dependencies]\nomnix-core = {path="../core", version="0.3", features=["tools"]}'
        def parse(text):
            return normalized("Cargo.toml", text)
        self.assertEqual(parse(manifest), parse(manifest.replace("0.3", "0.4")))
        self.assertNotEqual(parse(manifest), parse(manifest.replace("tools", "history")))
        lock = '[[package]]\nname="omnix-core"\nversion="0.3"\nsource="registry+url"'
        self.assertNotEqual(normalized("Cargo.lock", lock),
                            normalized("Cargo.lock", lock.replace("0.3", "0.4")))

    def test_native_scopes(self):
        for module, needed, skipped in [
            ("core", ["knowledge", "agent", "adapters", "kotlin"], ["a2a", "workflow"]),
            ("storage", ["sqlite", "knowledge", "kotlin"], ["workflow", "agent"]),
            ("nexus", ["a2a", "kotlin"], ["agent", "knowledge"]),
            ("workflow", ["kotlin", "workflow"], ["agent", "knowledge"]),
            ("agent", ["kotlin", "agent", "adapters"], ["sqlite", "workflow"]),
        ]:
            with self.subTest(module=module):
                result = select([f"modules/{module}/rust/src/lib.rs"])
                self.assertTrue(all(result[key] for key in needed))
                self.assertFalse(any(result[key] for key in skipped))

    def test_combined_changes_keep_all_affected_checks(self):
        jobs = select(["modules/nexus/rust/src/lib.rs", "modules/storage/rust/src/lib.rs"])
        self.assertEqual(jobs["modules"], ["nexus", "storage"])
        self.assertTrue(jobs["a2a"] and jobs["sqlite"])

    def test_platform_loader_uses_distribution_checks(self):
        for platform in ("android", "apple"):
            path = f"modules/core/dart-api/tool/src/{platform}_litertlm_bundle.dart"
            self.assertFalse(any(select([path]).values()))
            self.assertIn("core", select([path, "modules/core/dart-api/lib/core.dart"])["modules"])

    def test_android_host_and_independent_dart_api(self):
        for path in ["kotlin/native/Cargo.toml", "kotlin/native/src/lib.rs", "dart-api/hook/build.dart"]:
            result = select([path])
            self.assertEqual({key for key in CHECKS if result[key]}, {"kotlin"})
            self.assertEqual(result["modules"], [])
        self.assertFalse(select(["modules/core/dart-api/tool/src/windows_crt.dart"])["kotlin"])
        sdk = select(["modules/core/dart-api/lib/core.dart"])
        self.assertFalse(sdk["kotlin"])
        self.assertEqual(sdk["modules"], ["core"])

    def test_loopback_test_only(self):
        jobs = select(["modules/nexus/rust/backend/tests/a2a_http_loopback.rs"])
        self.assertEqual({key for key in jobs if jobs[key]}, {"a2a"})

    def test_knowledge_packaging_does_not_rebuild_backends(self):
        script = "modules/knowledge/c-api/build-windows.ps1"
        self.assertFalse(any(select([script]).values()))
        self.assertTrue(select([script, "modules/knowledge/rust/backend/src/lib.rs"])["knowledge"])

    def test_module_moves_cover_both_paths(self):
        for name in ["agent", "workflow", "knowledge", "nexus"]:
            path = f"modules/{name}/rust/backend/src/lib.rs"
            old = f"modules/omnix_{name}/rust/backend/src/lib.rs"
            self.assertEqual(select([old, path]), select([path]))
            self.assertFalse({"core", "storage"} & set(select([old, path])["modules"]))
        mixed = select([old, path, "modules/core/rust/build.rs", "modules/storage/rust/src/lib.rs"])
        self.assertEqual(mixed["modules"], ["core", "nexus", "storage"])

    def test_ci_only(self):
        jobs = select(["tool/ci/quality.py", ".github/workflows/quality.yml"])
        self.assertFalse(any(jobs.values()))

    @patch("tested_merge.api")
    def test_reuse_requires_success_both_parents_and_identical_tree(self, api):
        for result, base, tree, expected in [
            ("success", "base", "tree", True), ("failure", "base", "tree", False),
            ("success", "older", "tree", False), ("success", "base", "other", False)
        ]:
            run = dict(display_title="Quality " + "a"*40, conclusion=result, html_url="example")
            commit = dict(tree=dict(sha=tree), parents=[dict(sha=base), dict(sha="head")])
            api.side_effect = [dict(workflow_runs=[run]), commit]
            self.assertEqual(already_tested("base", "head", "tree"), expected)


if __name__ == "__main__":
    unittest.main()
