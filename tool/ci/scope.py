# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Select checks from the whole proposed merge, never just the newest commit."""

import json
import os
import subprocess
from pathlib import Path

# These consumers and independent modules do not supply inputs to the
# published Core and Storage Dart bridges. Unknown paths keep full coverage.
CONSUMERS = (
    "examples/", "kotlin/", "tool/matter_",
    "tool/test_matter", "tool/stage_matter", "tool/sdk/pack-knowledge-",
    ".github/workflows/nexus-transport.yml",
)
INDEPENDENT = {"agent", "knowledge", "nexus", "workflow"}


def module_path(path):
    # The complete PR diff includes deletions under the old directory names.
    parts = path.split("/", 2)
    if len(parts) == 3 and parts[0] == "modules" and parts[1].startswith("omnix_"):
        short = parts[1].removeprefix("omnix_")
        if short in INDEPENDENT:
            return f"modules/{short}/{parts[2]}"
    return path


def outside_distribution(path):
    path = module_path(path)
    return path.startswith(CONSUMERS) or any(
        path.startswith(f"modules/{name}/") for name in INDEPENDENT
    )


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
    """Limit isolated platform edits. Always assemble the complete trusted release."""
    if not paths:
        return dict(mode="all", core_only=False)
    changes = [p for p in paths if not p.endswith(".md") and not p.startswith("website/")]
    # PR native matrices build checkout Core. A registry pin alone changes
    # only the release build, which always runs the full matrix on dispatch.
    pin = "tool/sdk/dart/core-registry.toml"
    if pin in changes and all(p in {pin, ".github/workflows/dart-distribution.yml"}
                              or p.startswith("tool/ci/") for p in changes):
        return dict(mode="registry", core_only=True)
    if all(p.startswith("tool/ci/") or outside_distribution(p) or p in {
        ".github/workflows/quality.yml", ".github/workflows/dart-distribution.yml"
    } for p in changes):
        return dict(mode="policy", core_only=False)

    core = "modules/core/dart-api/"
    android = core + "tool/src/android_litertlm_bundle.dart"
    apple = core + "tool/src/apple_litertlm_bundle.dart"
    if all(p == android for p in changes):
        return dict(mode="android", core_only=True)
    if all(p == apple or p.startswith("modules/core/tool/apple/") for p in changes):
        return dict(mode="apple", core_only=True)
    if all(p.startswith("tool/sdk/apple/") or p == ".github/workflows/apple-distribution.yml"
           for p in changes):
        return dict(mode="apple", core_only=False)
    return dict(mode="all", core_only=all(p.startswith((core, "modules/core/c-api/", "modules/core/tool/apple/"))
                                          for p in changes))


def write_outputs(result, output):
    # Actions compares mode as plain text. JSON encoding would include quotes.
    print(f"mode={result['mode']}", file=output)
    print(f"core_only={json.dumps(result['core_only'])}", file=output)


if __name__ == "__main__":
    from pr_reuse import follow_up

    # Windows source-only helpers are exercised by the two Quality consumers.
    if follow_up("dart-distribution"):
        result = dict(mode="policy", core_only=False)
    else:
        result = plan(changed_paths())
    print("Distribution plan", result)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        write_outputs(result, output)
