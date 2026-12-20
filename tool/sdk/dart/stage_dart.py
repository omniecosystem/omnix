# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Stage a standalone Dart SDK from a clean commit and reviewed bridge files."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[3]
TARGETS = {
    "windows-x64": "{package}_bridge.dll",
    "android-arm64": "lib{package}_bridge.so",
}
PROFILES = {"core": {"litertlm", "litertlm+model-installation"}, "storage": {"sqlite"}}


def copy_bridges(module, bundle, destination):
    package = f"omnix_{module}"
    manifest = json.loads((bundle / "manifest.json").read_text(encoding="utf8"))
    if manifest["schema"] != 1 or manifest["package"] != package:
        raise ValueError("Wrong bridge manifest")
    crate = tomllib.loads((destination / "rust/Cargo.toml").read_text(encoding="utf8"))
    version = crate["package"]["version"]
    if manifest["version"] != version:
        raise ValueError(f"Expected bridge version {version}")
    if not manifest["sha256"]:
        raise ValueError("An empty bundle cannot supply a prebuilt SDK")
    native = destination / "native"
    native.mkdir()
    for key, checksum in manifest["sha256"].items():
        target, profile = key.split("/")
        if target not in TARGETS or profile not in PROFILES[module]:
            raise ValueError(f"Unsupported bridge configuration {key}")
        relative = Path(key) / TARGETS[target].format(package=package)
        source = bundle / relative
        if not source.resolve().is_relative_to(bundle.resolve()):
            raise ValueError(f"Invalid input path {source}")
        output = native / relative
        output.parent.mkdir(parents=True)
        shutil.copyfile(source, output)
        with output.open("rb") as binary:
            if hashlib.file_digest(binary, "sha256").hexdigest() != checksum:
                raise ValueError(f"Checksum mismatch for {key}")
    (native / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf8"
    )


def stage(module, bundle, output):
    if output.exists() or output.resolve().is_relative_to(ROOT):
        raise ValueError("Choose a new output folder outside the checkout")
    package = Path("modules") / module / "dart-api"
    if subprocess.check_output(
        ["git", "status", "--porcelain", "--", str(package)], cwd=ROOT
    ):
        raise ValueError(f"Commit changes to {package} before staging")
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "--", str(package)], cwd=ROOT
    ).decode().split("\0")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        sdk = Path(tmp) / f"omnix_{module}"
        for name in filter(None, paths):
            relative = Path(name).relative_to(package)
            # Resolve the bridge against the registry, without a checkout lock.
            if relative == Path("rust/Cargo.lock"):
                continue
            file = sdk / relative
            file.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, file)
        copy_bridges(module, bundle, sdk)
        sdk.rename(output)


def assemble(module, artifacts, output):
    """Require a complete matrix from the same workflow run."""
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp)
        merged = None
        for target in TARGETS:
            source = artifacts / f"{module}-{target}"
            manifest = json.loads((source / "manifest.json").read_text(encoding="utf8"))
            hashes = manifest.pop("sha256")
            if set(hashes) != {f"{target}/{profile}" for profile in PROFILES[module]}:
                raise ValueError(f"Incomplete or unexpected profiles for {module} {target}")
            if merged is None:
                merged = dict(manifest, sha256={})
            if manifest != {k: v for k, v in merged.items() if k != "sha256"}:
                raise ValueError("Target manifest metadata differs")
            merged["sha256"].update(hashes)
            shutil.copytree(source / target, bundle / target)
        (bundle / "manifest.json").write_text(json.dumps(merged), encoding="utf8")
        stage(module, bundle, output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", choices=PROFILES)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--matrix", action="store_true", help="Require every release profile")
    args = parser.parse_args()
    action = assemble if args.matrix else stage
    action(args.module, args.bundle, args.output)
