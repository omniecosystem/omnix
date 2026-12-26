# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Select native and integration tests independently from SDK distribution."""

import json
import os
import subprocess
import tomllib
from pathlib import Path

from scope import MODULES, changed_paths, git, plan
from tested_merge import verified_merge

CHECKS = {"a2a", "dart", "rust", "knowledge", "host", "agent", "workflow", "sqlite", "adapters"}
LOCAL = {"omnix-core", "omnix-storage", "omnix_core_bridge", "omnix_storage_bridge"}


def normalized(path, data):
    """Ignore only local release versions. Preserve features, sources and checksums."""
    doc = tomllib.loads(data)
    if path.endswith("Cargo.lock"):
        for entry in doc.get("package", []):
            if entry["name"] in LOCAL and "source" not in entry:
                entry.pop("version", None)
    else:
        package = doc.get("package", {})
        if package.get("name") in LOCAL:
            package.pop("version", None)
        for table in [doc, *doc.get("target", {}).values()]:
            for name, dep in table.get("dependencies", {}).items():
                if name in LOCAL and isinstance(dep, dict) and "path" in dep:
                    dep.pop("version", None)
    return doc


def version_only(path):
    if not path.endswith(("/Cargo.lock", "/Cargo.toml")):
        return False
    try:
        old = git("show", "HEAD^1:" + path).decode()
        new = Path(path).read_text(encoding="utf8")
        return normalized(path, old) == normalized(path, new)
    except (OSError, KeyError, ValueError, subprocess.CalledProcessError):
        return False


def select(paths, metadata=version_only):
    jobs = set()
    modules = set()
    full = paths is None
    distribution = plan(paths)["mode"]
    for path in paths or []:
        if path.endswith(".md") or path.startswith(("website/", "tool/ci/", "tool/sdk/dart/",
                                                    "tool/sdk/apple/", "modules/core/tool/apple/")):
            continue
        if path in {".github/workflows/" + name + ".yml" for name in
                    ("quality", "apple-storage", "apple-distribution", "flutter-apple-core",
                     "dart-distribution")}:
            continue
        if metadata(path):
            # Check dependency resolution on the shared Rust composition.
            jobs.add("rust")
            if path in ("modules/core/rust/Cargo.toml", "modules/storage/rust/Cargo.toml",
                        "modules/core/dart-api/rust/Cargo.toml", "modules/storage/dart-api/rust/Cargo.toml"):
                modules.add(path.split("/")[1])
            continue
        if path.startswith("modules/") and path.count("/") >= 2:
            _, module, sub = path.split("/", 2)
            if module in MODULES and sub.startswith("dart-api/"):
                # The target-specific Flutter probe or Android archive test
                # validates these loaders without rebuilding Windows consumers.
                if distribution in ("android", "apple"):
                    continue
                modules.add(module)
                if (module != "omnix_nexus" and sub.startswith("dart-api/tool/") and
                        sub != "dart-api/tool/src/apple_litertlm_bundle.dart"):
                    jobs.update(["host", "dart"])
                continue
        if path.startswith("modules/core/rust/"):
            modules.add("core")
            jobs.update(["rust", "knowledge", "agent", "host", "adapters"])
        elif path.startswith("modules/storage/rust/"):
            modules.add("storage")
            jobs.update(["rust", "knowledge", "sqlite", "host"])
        elif path.startswith("modules/omnix_nexus/"):
            modules.add("omnix_nexus")
            jobs.update(["rust", "a2a"])
        elif path.startswith("modules/omnix_knowledge/"):
            jobs.update(["rust", "knowledge"])
        elif path.startswith("modules/omnix_agent/"):
            jobs.update(["rust", "agent", "host", "adapters"])
        elif path.startswith("modules/omnix_workflow/"):
            jobs.update(["rust", "workflow", "host"])
        elif path.startswith("modules/core/c-api/"):
            jobs.add("adapters")
        elif path.startswith("dart-api/"):
            jobs.update(["dart", "host", "rust"])
        elif path.startswith("rust/"):
            jobs.update(["rust", "host", "dart"])
        else:
            full = True
    if "host" in jobs:
        jobs.add("dart")
    return {"modules": sorted(MODULES if full else modules),
            **{key: full or key in jobs for key in sorted(CHECKS)}}


if __name__ == "__main__":
    paths = changed_paths()
    result = select([] if verified_merge() else paths or None)
    print("Quality plan", result)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        for key, value in result.items():
            print(f"{key}={json.dumps(value)}", file=output)
