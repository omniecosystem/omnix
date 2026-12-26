# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Decide whether a main push already passed Quality on the same merge tree."""

import json
import os
import re
import subprocess

from scope import git


def api(path):
    repo = os.environ["GITHUB_REPOSITORY"]
    return json.loads(subprocess.check_output(
        ["gh", "api", f"repos/{repo}/{path}"], timeout=15))


def already_tested(base, head, tree):
    # GitHub lists PR runs under the branch tip. The workflow title records
    # the synthetic commit actually checked out, even after the PR is closed.
    runs = api("actions/workflows/quality.yml/runs?event=pull_request"
               f"&head_sha={head}&status=success&per_page=10")
    for run in runs["workflow_runs"]:
        match = re.fullmatch(r"Quality ([a-f0-9]{40})", run["display_title"])
        if not match or run["conclusion"] != "success":
            continue
        tested = api("git/commits/" + match[1])
        if (tested["tree"]["sha"] == tree and
                [p["sha"] for p in tested["parents"]] == [base, head]):
            print("Reusing successful Quality run", run["html_url"])
            return True
    return False


def verified_merge():
    if os.environ.get("GITHUB_EVENT_NAME") != "push":
        return False
    parents = git("rev-list", "--parents", "-1", "HEAD").decode().split()[1:]
    if len(parents) != 2:
        return False
    try:
        with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf8") as event:
            if json.load(event)["before"] != parents[0]:
                return False
        return already_tested(*parents, git("rev-parse", "HEAD^{tree}").decode().strip())
    except (KeyError, ValueError, OSError, subprocess.SubprocessError):
        print("Could not confirm the previous run. Checking the push.")
        return False
