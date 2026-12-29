# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
import json
import os
import unittest
from unittest.mock import patch

from pr_reuse import CORE_DART, eligible, follow_up, verified


class ReuseTest(unittest.TestCase):
    def test_shared_hook_requires_distribution_and_quality(self):
        for workflow in ("quality", "dart-distribution", "apple-core"):
            windows = CORE_DART + "tool/src/windows_build.dart"
            self.assertTrue(eligible(workflow, [windows]))
            self.assertFalse(eligible(workflow, [windows, "unknown"]))
            self.assertFalse(eligible(workflow, []))
            self.assertEqual(eligible(workflow, [CORE_DART + "hook/build.dart"]),
                             workflow == "apple-core")

    @patch("pr_reuse.api")
    def test_requires_success_on_same_pr_base_head_and_workflow(self, api):
        title = "Apple Core " + "a" * 40
        run = dict(display_title=title, head_sha="previous", conclusion="success",
                   pull_requests=[dict(number=45)], html_url="example")
        for change, base, expected in [
            ({}, "base", True), ({}, "old", False),
            (dict(head_sha="other"), "base", False),
            (dict(pull_requests=[]), "base", False),
            (dict(pull_requests=[dict(number=46)]), "base", False),
            (dict(conclusion="cancelled"), "base", False),
            (dict(conclusion="failure"), "base", False),
            (dict(display_title="Quality " + "a" * 40), "base", False),
        ]:
            api.side_effect = [dict(workflow_runs=[run | change]),
                               dict(parents=[dict(sha=base), dict(sha="previous")])]
            self.assertEqual(verified("apple-core", 45, "base", "previous"), expected)

    @patch("pr_reuse.os.environ", {"GITHUB_EVENT_NAME": "pull_request", "GITHUB_EVENT_PATH": "event"})
    @patch("pr_reuse.verified")
    @patch("pr_reuse.git")
    def test_only_linear_updates_and_no_reuse_after_api_errors(self, git, proof):
        event = dict(action="synchronize", before="previous", number=45,
                     pull_request=dict(head=dict(sha="new")))
        path = CORE_DART + "tool/src/windows_build.dart"
        with patch("pr_reuse.Path.read_text", return_value=json.dumps(event)):
            calls = [b"merge base new", b"new previous", path.encode() + b"\0"]
            git.side_effect = calls
            proof.return_value = True
            self.assertEqual(follow_up("quality"), [path])
            git.side_effect = calls
            proof.side_effect = OSError()
            self.assertIsNone(follow_up("quality"))
            git.side_effect = [calls[0], b"new unrelated"]
            self.assertIsNone(follow_up("quality"))
        with patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_dispatch"):
            self.assertIsNone(follow_up("apple-core"))
