# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Build a private Core C candidate from local sources for stage_dart.py."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

from build_bridges import TRIPLES, environment, verify_android
from stage_dart import ROOT, library_name, profiles_for

CORE = ROOT / "modules/core"


def build(target, output, profile=None):
    profiles = profiles_for("core", target)
    if profile is not None:
        if profile not in profiles:
            raise ValueError(f"Unsupported Core profile {target}/{profile}")
        profiles = {profile}
    if output.exists() or output.resolve().is_relative_to(ROOT):
        raise ValueError("Choose a fresh output outside the checkout")
    sdk = CORE / "dart-api/rust"
    channel = tomllib.loads((sdk / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    version = tomllib.loads((sdk / "Cargo.toml").read_text())["package"]["version"]
    triple = TRIPLES[target]
    env = environment(target)
    if target == "macos-arm64":
        env["MACOSX_DEPLOYMENT_TARGET"] = "14.0"
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", output.parent / "target")).resolve()
    hashes = {}
    for selected in sorted(profiles):
        # The Dart build hook supplies the runtime, even for offline builds.
        features = ["litertlm-runtime" if f == "litertlm" else f for f in selected.split("+")]
        command = ["cargo", f"+{channel}", "build", "--release", "--locked",
                   "--target", triple, "--target-dir", str(target_dir),
                   "--no-default-features", "--features", ",".join(features)]
        subprocess.run(command, cwd=CORE / "c-api", env=env, check=True)
        name = library_name("core", target, selected, core_ffi=True)
        key = f"{target}/{selected}"
        binary = output / key / name
        binary.parent.mkdir(parents=True)
        shutil.copyfile(target_dir / triple / "release" / name, binary)
        if target == "android-arm64":
            verify_android(binary)
        with binary.open("rb") as fp:
            hashes[key] = hashlib.file_digest(fp, "sha256").hexdigest()
    manifest = dict(schema=3, package="omnix_core", version=version, sha256=hashes)
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TRIPLES)
    parser.add_argument("output", type=Path)
    parser.add_argument("--profile", help="Build just one supported profile")
    args = parser.parse_args()
    build(args.target, args.output.resolve(), args.profile)
