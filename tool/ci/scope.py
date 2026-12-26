# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Select checks from the whole proposed merge, never just the newest commit."""

import json
import os
import subprocess
from pathlib import Path

MODULES = {"core", "omnix_nexus", "storage"}
APPLE_PROBE = ".github/workflows/flutter-apple-core.yml"


def git(*args):
    return subprocess.check_output(["git", *args])


def changed_paths():
    event = os.environ["GITHUB_EVENT_NAME"]
    if event == "pull_request" and len(git("rev-list", "--parents", "-1", "HEAD").split()) == 3:
        base = "HEAD^1"
    elif event == "push":
        base = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf8"))["before"]
        # Only optimize a push with a known complete comparison.
        if base.encode() not in git("rev-list", "--parents", "-1", "HEAD").split()[1:]:
            return None
    else:
        return None
    diff = git("diff", "--no-renames", "--name-only", "-z", base, "HEAD")
    return [p for p in diff.decode(errors="replace").split("\0") if p]


def plan(paths):
    full = not paths
    selected = set()
    host = False
    core_only = bool(paths)
    for path in paths or []:
        if path.endswith(".md") or path.startswith("website/"):
            continue
        if path == APPLE_PROBE or path.startswith("modules/core/tool/apple/"):
            continue
        if not path.startswith("modules/core/dart-api/"):
            core_only = False
        if path.startswith(("tool/sdk/dart/", "tool/sdk/apple/")) or path in {
            ".github/workflows/dart-distribution.yml", ".github/workflows/apple-distribution.yml"
        }:
            continue
        if path == "dart-api/hook/build.dart":
            host = True
            continue
        parts = path.split("/")
        if (len(parts) >= 4 and parts[0] == "modules" and
                parts[1] in MODULES and parts[2] == "dart-api"):
            selected.add(parts[1])
            # The umbrella hook imports shared module helpers.
            if parts[1] != "omnix_nexus" and parts[3] == "tool":
                host = True
        else:
            full = True
    return dict(full=full, host=full or host,
                modules=sorted(MODULES if full else selected),
                core_only=core_only and selected == {"core"})


if __name__ == "__main__":
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        for key, value in plan(changed_paths()).items():
            print(f"{key}={json.dumps(value)}", file=output)
