# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Build and stage a private Storage Dart candidate. Never publishes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

from build_bridges import TRIPLES, environment, verify_android
from stage_dart import APPLE_TARGETS, ROOT, copy_verified

STORAGE = ROOT / "modules/storage"
SDK = STORAGE / "dart-api"

LIBRARIES = {
    "linux-x64": "libomnix_storage_c.so",
    "windows-x64": "omnix_storage_c.dll",
    "android-arm64": "libomnix_storage_c.so",
    **dict.fromkeys(APPLE_TARGETS, "libomnix_storage_c.dylib"),
}


def digest(file):
    with file.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def build(target, output, engine):
    triple = "x86_64-unknown-linux-gnu" if target == "linux-x64" else TRIPLES[target]
    channel = tomllib.loads((STORAGE / "c-api/rust-toolchain.toml").read_text())["toolchain"]["channel"]
    env = os.environ.copy() if target == "linux-x64" else environment(target)
    env["CARGO_PROFILE_RELEASE_STRIP"] = "symbols"
    if target == "linux-x64":
        # Linux only hosts the ABI tests. Reuse dependencies across engines.
        env["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "0"
    elif engine == "sqlite":
        env.update(CARGO_PROFILE_RELEASE_LTO="thin", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="1")
    else:
        # Keep preview builds practical on memory-constrained runners.
        env["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "1"
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", output / "target")).resolve()
    command = ["cargo", "+" + channel]
    flags = ["--locked", "--target", triple, "--no-default-features", "--features", engine]
    cwd = STORAGE / "c-api"
    tree = subprocess.check_output(command + ["tree", *flags, "--prefix", "none", "-e", "normal"],
                                   cwd=cwd, env=env, text=True)
    engines = {line.split()[0] for line in tree.splitlines() if line} & {"qdrant-edge", "libsqlite3-sys"}
    if engines != {"qdrant-edge" if engine == "qdrant" else "libsqlite3-sys"}:
        raise ValueError(f"Unexpected {engine} dependencies: {engines}")
    subprocess.run(command + ["build", "--release", *flags, "--target-dir", str(target_dir)],
                   cwd=cwd, env=env, check=True)
    binary = target_dir / triple / "release" / LIBRARIES[target]
    if target == "android-arm64":
        verify_android(binary)
    folder = output / target / engine
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(binary, folder / binary.name)
    (folder / "sha256").write_text(digest(binary), encoding="ascii")


def stage(inputs, output, asset_base=None):
    if output.exists() or output.is_relative_to(ROOT):
        raise ValueError("Choose a fresh output outside the checkout")
    sdk = output / "omnix_storage"
    paths = subprocess.check_output(["git", "ls-files", "-z", "."], cwd=SDK).decode()
    for name in filter(None, paths.split("\0")):
        destination = sdk / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(SDK / name, destination)
    write_assets(inputs, sdk / "native", output / "assets", asset_base)


def write_assets(inputs, native, assets, asset_base=None):
    hashes = {}
    for target, name in LIBRARIES.items():
        for engine in ("sqlite", "qdrant"):
            folder = inputs / target / engine
            if not folder.exists():
                continue
            pin = (folder / "sha256").read_text(encoding="ascii").strip()
            assets.mkdir(parents=True, exist_ok=True)
            filename = name if engine == "sqlite" else name.replace("storage_c", "vector_c")
            copy_verified(folder / name, assets / f"{target}-{engine}-c-{filename}", pin)
            hashes[f"{target}/{engine}-c"] = pin
    if not hashes:
        raise ValueError("No Storage libraries supplied")
    manifest = dict(schema=1, asset_base=asset_base, sha256=hashes)
    native.mkdir(parents=True, exist_ok=True)
    (native / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=[*LIBRARIES, "stage", "local"])
    parser.add_argument("inputs", type=Path)
    parser.add_argument("--engine", choices=("sqlite", "qdrant"), default="sqlite")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--asset-base", help="HTTPS directory containing the staged assets")
    args = parser.parse_args()
    if args.action == "local":
        native = SDK / ".dart_tool/omnix"
        write_assets(args.inputs.resolve(), native, native / "assets")
    elif args.action == "stage":
        if not args.output:
            parser.error("stage requires --output")
        stage(args.inputs.resolve(), args.output.resolve(), args.asset_base)
    else:
        build(args.action, args.inputs.resolve(), args.engine)
