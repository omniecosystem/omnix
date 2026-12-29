# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
import queue
import unittest
from unittest.mock import patch

from tool.sdk.apple import simulator_test as simulator


class SimulatorTest(unittest.TestCase):
    def test_only_post_build_stalls_expire(self):
        lines = queue.Queue()
        lines.put("00:00 +0: loading integration_test/chat_test.dart\n")
        lines.put("Xcode build done.\n")
        self.assertFalse(simulator.monitor(lines, timeout=0))
        lines.put("Xcode build done.\n")
        lines.put("00:04 +0: first conversation\n")
        lines.put(None)
        self.assertTrue(simulator.monitor(lines, timeout=0))

    @patch("tool.sdk.apple.simulator_test.os.environ", {"GITHUB_ACTIONS": "true"})
    @patch("tool.sdk.apple.simulator_test.subprocess.run")
    @patch("tool.sdk.apple.simulator_test.attempt")
    def test_retry_one_stall_only(self, attempt, command):
        attempt.side_effect = [1]
        self.assertEqual(simulator.run("phone", "test"), 1)
        command.assert_not_called()
        for outcome, expected in [(0, 0), (None, 124), (1, 1)]:
            attempt.side_effect = [None, outcome]
            self.assertEqual(simulator.run("phone", "test"), expected)
        self.assertEqual(command.call_count, 6)
