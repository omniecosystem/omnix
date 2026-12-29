# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Select native and integration tests independently from SDK distribution."""

import json
import os
import subprocess
import tomllib
from pathlib import Path

from scope import changed_paths, git, module_path, plan
from tested_merge import verified_merge
from pr_reuse import follow_up

MODULES = {"core", "nexus", "storage"}
CHECKS = {"a2a", "knowledge", "kotlin", "agent", "workflow", "sqlite", "adapters"}
LOCAL = {"omnix-core", "omnix-storage", "omnix-core-c", "omnix-storage-c"}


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
            jobs.add("kotlin")
            if path in ("modules/core/rust/Cargo.toml", "modules/storage/rust/Cargo.toml",
                        "modules/core/c-api/Cargo.toml", "modules/storage/c-api/Cargo.toml"):
                modules.add(path.split("/")[1])
            continue
        path = module_path(path)
        if path.startswith("modules/") and path.count("/") >= 2:
            _, module, sub = path.split("/", 2)
            if module in MODULES and sub.startswith("dart-api/"):
                # The target-specific Flutter probe or Android archive test
                # validates these loaders without rebuilding Windows consumers.
                if distribution in ("android", "apple"):
                    continue
                modules.add(module)
                continue
        if path.startswith("modules/core/rust/"):
            modules.add("core")
            jobs.update(["knowledge", "agent", "kotlin", "adapters"])
        elif path.startswith("modules/storage/rust/"):
            modules.add("storage")
            jobs.update(["knowledge", "sqlite", "kotlin"])
        elif path.startswith("modules/nexus/rust/backend/tests/a2a_"):
            jobs.add("a2a")
        elif path.startswith("modules/nexus/"):
            modules.add("nexus")
            jobs.update(["a2a", "kotlin"])
        elif path == "modules/knowledge/c-api/build-windows.ps1":
            # Packaging scripts are parsed in scope and do not change Rust code.
            continue
        elif path.startswith("modules/knowledge/"):
            jobs.update(["knowledge", "kotlin"])
        elif path.startswith("modules/agent/"):
            jobs.update(["agent", "kotlin", "adapters"])
        elif path.startswith("modules/workflow/"):
            jobs.update(["workflow", "kotlin"])
        elif path.startswith("modules/storage/c-api/"):
            modules.add("storage")
        elif path.startswith("modules/core/c-api/"):
            jobs.add("adapters")
        elif path.startswith(("examples/public-a2a-agent/", "tool/matter_", "tool/test_matter",
                              "tool/stage_matter", ".github/workflows/nexus-transport.yml")):
            modules.add("nexus")
            jobs.add("a2a")
        elif path.startswith(("examples/knowledge-rust/", "tool/sdk/pack-knowledge-")):
            jobs.add("knowledge")
        elif path.startswith("kotlin/"):
            jobs.add("kotlin")
        elif (path.startswith(("dart-api/", "rust/")) or
              path == "tool/test_module_composition.ps1") and not Path(path).exists():
            # Removing the old root SDKs only affects their former JNI consumer.
            jobs.add("kotlin")
        elif path in {".gitignore", ".github/workflows/sdk-preview.yml"}:
            continue
        else:
            full = True
    return {"modules": sorted(MODULES if full else modules),
            **{key: full or key in jobs for key in sorted(CHECKS)}}


if __name__ == "__main__":
    paths = follow_up("quality") or changed_paths()
    result = select([] if verified_merge() else paths or None)
    print("Quality plan", result)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        for key, value in result.items():
            print(f"{key}={json.dumps(value)}", file=output)
