# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
from io import StringIO
import unittest

from unittest.mock import patch

from scope import changed_paths, plan, write_outputs


class ScopeTest(unittest.TestCase):
    def test_actions_receives_literal_modes_and_lowercase_booleans(self):
        for mode, flag in [("all", False), ("apple", True), ("android", True), ("policy", False)]:
            with self.subTest(mode=mode):
                output = StringIO()
                write_outputs(dict(mode=mode, core_only=flag), output)
                self.assertEqual(output.getvalue().splitlines(),
                                 [f"mode={mode}", f"core_only={str(flag).lower()}"])

    @patch.dict("os.environ", GITHUB_EVENT_NAME="workflow_dispatch")
    def test_dispatch_always_runs_full_matrix(self):
        self.assertEqual(plan(changed_paths())["mode"], "all")
        self.assertFalse(plan(changed_paths())["core_only"])

    @patch.dict("os.environ", GITHUB_EVENT_NAME="pull_request")
    @patch("scope.git")
    def test_merge_diff_includes_both_sides_of_moves(self, git):
        git.side_effect = [b"head base branch", b"modules/core/dart-api/src/a\0rust/src/a\0"]
        self.assertEqual(plan(changed_paths())["mode"], "all")
        git.assert_called_with("diff", "--no-renames", "--name-only", "-z", "HEAD^1", "HEAD")

    @patch.dict("os.environ", GITHUB_EVENT_NAME="pull_request")
    @patch("scope.git", return_value=b"head")
    def test_missing_merge_parent_falls_back_to_full(self, _git):
        self.assertEqual(plan(changed_paths())["mode"], "all")

    def test_core_pin_verifies_registry_without_checkout_rebuilds(self):
        pin = "tool/sdk/dart/core-registry.toml"
        for paths in [[pin], [pin, "tool/ci/scope.py", ".github/workflows/dart-distribution.yml"]]:
            self.assertEqual(plan(paths), dict(mode="registry", core_only=True))
        for path in ("modules/core/c-api/src/lib.rs", "tool/sdk/dart/build_bridges.py",
                     "modules/storage/dart-api/pubspec.yaml", "unknown"):
            self.assertEqual(plan([pin, path])["mode"], "all")

    def test_platform_selection(self):
        core = "modules/core/dart-api/"
        android = core + "tool/src/android_litertlm_bundle.dart"
        apple = core + "tool/src/apple_litertlm_bundle.dart"
        for paths, mode, core_only in [
            ([android], "android", True),
            ([apple], "apple", True),
            (["modules/core/tool/apple/verify.sh"], "apple", True),
            (["tool/sdk/apple/verify_storage.sh"], "apple", False),
            ([android, apple], "all", True),
            ([core + "hook/build.dart"], "all", True),
            ([core + "rust/Cargo.lock", "modules/storage/dart-api/pubspec.yaml"], "all", False),
            (["tool/sdk/dart/build_bridges.py"], "all", False),
            ([".github/workflows/dart-distribution.yml", "tool/ci/scope.py"], "policy", False),
            (["tool/ci/scope.py", android], "all", False),
            (["tool/ci/scope.py", "modules/omnix_nexus/rust/Cargo.toml",
              "modules/nexus/rust/Cargo.toml"], "policy", False),
            (["modules/core/c-api/src/lib.rs"], "all", True),
            (["modules/nexus/rust/Cargo.toml", "modules/storage/dart-api/hook/build.dart"], "all", False),
            (["unclassified"], "all", False),
        ]:
            with self.subTest(paths=paths):
                self.assertEqual(plan(paths), dict(mode=mode, core_only=core_only))
