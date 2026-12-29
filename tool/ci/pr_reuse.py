# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Narrow same-PR follow-ups only after verifying the previous merge."""
import json
import os
import re
import subprocess
from pathlib import Path

from scope import git
from tested_merge import api

CORE_DART = "modules/core/dart-api/"
WINDOWS = {CORE_DART + path for path in (
    "tool/src/windows_build.dart", "tool/src/windows_crt.dart",
    "test/windows_build_test.dart", "test/windows_crt_test.dart",
)}
TITLES = {"apple-core": "Apple Core", "dart-distribution": "Dart SDK distribution",
          "quality": "Quality"}


def eligible(workflow, paths):
    if not paths:
        return False
    if workflow == "apple-core":
        # The standalone Rust harness has no dependency on Dart.
        return all(path.startswith(CORE_DART) for path in paths)
    return workflow in ("quality", "dart-distribution") and set(paths) <= WINDOWS


def verified(workflow, number, base, before):
    runs = api(f"actions/workflows/{workflow}.yml/runs?event=pull_request"
               f"&head_sha={before}&status=success&per_page=10")
    for run in runs["workflow_runs"]:
        if (run["conclusion"] != "success" or run["head_sha"] != before or
                not any(pr["number"] == number for pr in run["pull_requests"])):
            continue
        match = re.fullmatch(TITLES[workflow] + r" ([a-f0-9]{40})", run["display_title"])
        if not match:
            continue
        commit = api("git/commits/" + match[1])
        if [parent["sha"] for parent in commit["parents"]] == [base, before]:
            print("Verified previous merge", run["html_url"])
            return True
    return False


def follow_up(workflow):
    """Return a proven platform-only delta or None to keep full PR coverage."""
    if os.environ.get("GITHUB_EVENT_NAME") != "pull_request":
        return None
    try:
        event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
        if event["action"] != "synchronize":
            return None
        before = event["before"]
        _, base, head = git("rev-list", "--parents", "-1", "HEAD").decode().split()
        # At fetch depth three we can prove a single linear follow-up.
        if (head != event["pull_request"]["head"]["sha"] or
                git("rev-list", "--parents", "-1", head).decode().split() != [head, before]):
            return None
        files = git("diff", "--no-renames", "--name-only", "-z", before, head)
        paths = files.decode().split("\0")[:-1]
        if eligible(workflow, paths) and verified(workflow, event["number"], base, before):
            return paths
    except (KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError):
        print("Previous merge could not be verified. Keeping full checks.")
    return None


if __name__ == "__main__":
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        print("reuse=" + json.dumps(bool(follow_up("apple-core"))), file=output)
