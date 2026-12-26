# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
import unittest

from unittest.mock import patch

from scope import MODULES, changed_paths, plan


class ScopeTest(unittest.TestCase):
    @patch.dict("os.environ", GITHUB_EVENT_NAME="workflow_dispatch")
    def test_dispatch_always_runs_full_matrix(self):
        self.assertTrue(plan(changed_paths())["full"])
        self.assertFalse(plan(changed_paths())["core_only"])

    @patch.dict("os.environ", GITHUB_EVENT_NAME="pull_request")
    @patch("scope.git")
    def test_merge_diff_includes_both_sides_of_moves(self, git):
        git.side_effect = [b"head base branch", b"modules/core/dart-api/src/a\0rust/src/a\0"]
        self.assertTrue(plan(changed_paths())["full"])
        git.assert_called_with("diff", "--no-renames", "--name-only", "-z", "HEAD^1", "HEAD")

    @patch.dict("os.environ", GITHUB_EVENT_NAME="pull_request")
    @patch("scope.git", return_value=b"head")
    def test_missing_merge_parent_falls_back_to_full(self, _git):
        self.assertTrue(plan(changed_paths())["full"])

    def test_unknown_changes_and_manual_runs_keep_all_checks(self):
        for changes in [None, [], ["rust/src/lib.rs"], ["modules/core/rust/Cargo.toml"],
                        ["modules/core/dart-api/test/a.dart", "unclassified"]]:
            with self.subTest(paths=changes):
                self.assertEqual(plan(changes), dict(full=True, host=True,
                                 modules=sorted(MODULES), core_only=False))

    def test_apple_core_consumer(self):
        paths = [".github/workflows/flutter-apple-core.yml",
                 "modules/core/tool/apple/chat_test.dart",
                 "modules/core/dart-api/tool/src/target_support.dart",
                 "modules/core/dart-api/rust/Cargo.lock"]
        self.assertEqual(plan(paths), dict(full=False, host=True, modules=["core"], core_only=True))

    def test_core_lock_only(self):
        self.assertEqual(plan(["modules/core/dart-api/rust/Cargo.lock"]),
                         dict(full=False, host=False, modules=["core"], core_only=True))

    def test_mixed_changes_keep_both_packages(self):
        paths = ["modules/core/dart-api/lib/a.dart", "modules/storage/dart-api/lib/b.dart"]
        self.assertEqual(plan(paths), dict(full=False, host=False,
                         modules=["core", "storage"], core_only=False))

    def test_packaging_and_storage_never_use_core_only(self):
        for path in ["tool/sdk/dart/stage_dart.py", "tool/sdk/apple/verify_storage.sh",
                     ".github/workflows/apple-distribution.yml", "modules/storage/dart-api/hook/build.dart"]:
            with self.subTest(path=path):
                self.assertFalse(plan([path, "modules/core/dart-api/lib/a.dart"])["core_only"])

    def test_only_apple_probe(self):
        self.assertEqual(plan(["modules/core/tool/apple/verify.sh"]),
                         dict(full=False, host=False, modules=[], core_only=False))

    def test_umbrella_hook(self):
        self.assertEqual(plan(["dart-api/hook/build.dart"]),
                         dict(full=False, host=True, modules=[], core_only=False))
