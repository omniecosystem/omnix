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
APPLE_TARGETS = dict.fromkeys(
    ("macos-arm64", "ios-arm64", "ios-sim-arm64"), "lib{package}_bridge.dylib"
)
PROFILES = {"core": {"litertlm", "litertlm+model-installation"}, "storage": {"sqlite", "qdrant"}}


ANDROID_CPU = "litertlm-android-arm64-cpu.tar.gz"
ANDROID_SHA = "3e660389486115dd7f7123d1d1593234ef5e8079cc9cde4dcc6b0e2e9f0e0c55"


RELEASE_TARGETS = TARGETS | APPLE_TARGETS


def profiles_for(module, target):
    if target not in RELEASE_TARGETS:
        raise ValueError(f"Unknown release target: {target}")
    if module == "core" and target in APPLE_TARGETS:
        return {"litertlm"}
    return PROFILES[module]


def copy_verified(source, output, checksum):
    shutil.copyfile(source, output)
    with output.open("rb") as binary:
        if hashlib.file_digest(binary, "sha256").hexdigest() != checksum:
            raise ValueError(f"Checksum mismatch for {source.name}")


def library_name(module, target, profile, *, core_ffi=False):
    name = RELEASE_TARGETS[target].format(package=f"omnix_{module}")
    if module == "storage":
        stem = {"sqlite": "omnix_storage_c", "qdrant": "omnix_vector_c"}[profile]
        return name.replace("omnix_storage_bridge", stem)
    return name.replace("omnix_core_bridge", "omnix_core_c") if core_ffi else name


def copy_bridges(module, bundle, destination, assets, android_runtime):
    package = f"omnix_{module}"
    manifest = json.loads((bundle / "manifest.json").read_text(encoding="utf8"))
    core_ffi = module == "core" and manifest["schema"] == 3
    if (manifest["schema"] != 1 and not core_ffi) or manifest["package"] != package:
        raise ValueError("Wrong bridge manifest")
    source = ROOT / "modules/storage/c-api" if module == "storage" else destination / "rust"
    crate = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf8"))
    version = crate["package"]["version"]
    if manifest["version"] != version:
        raise ValueError(f"Expected bridge version {version}")
    if not manifest["sha256"]:
        raise ValueError("An empty bundle cannot supply a prebuilt SDK")
    native = destination / "native"
    native.mkdir()
    for key, checksum in manifest["sha256"].items():
        target, profile = key.split("/")
        if profile not in profiles_for(module, target):
            raise ValueError(f"Unsupported bridge configuration {key}")
        relative = Path(key) / library_name(module, target, profile, core_ffi=core_ffi)
        source = bundle / relative
        if not source.resolve().is_relative_to(bundle.resolve()):
            raise ValueError(f"Invalid input path {source}")
        name = f"{target}-{profile.replace('+', '-')}-{relative.name}"
        if core_ffi:
            # Cargo distinguishes the binding crate from its Rust dependency.
            # Dart loads the module by name without the internal crate suffix.
            name = name.replace("omnix_core_c.", "omnix_core.")
        if module == "storage":
            name = f"{target}-{profile}-c-{relative.name}"
        copy_verified(source, assets / name, checksum)
    if core_ffi:
        selector = destination / "lib/src/ffi/distribution.dart"
        selector.write_text("// Generated for the Core C asset distribution.\n"
                            "const bool usesCoreCAssets = true;\n", encoding="utf8")
    manifest = dict(schema=3 if core_ffi else 2, package=package, version=version,
                    sha256=manifest["sha256"])
    if module == "storage":
        manifest = dict(schema=1, sha256={f"{k}-c": v for k, v in manifest["sha256"].items()},
                        asset_base=f"https://github.com/omniecosystem/omnix/releases/download/dart-storage-v{version}")
    if android_runtime is not None:
        if module != "core":
            raise ValueError("Only Core can stage the Android runtime")
        copy_verified(android_runtime, assets / ANDROID_CPU, ANDROID_SHA)
        manifest["android_cpu"] = ANDROID_SHA
    (native / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf8"
    )


def stage(module, bundle, output, android_runtime=None):
    asset_output = output.with_name(output.name + "-assets")
    if asset_output.exists():
        raise ValueError(f"Choose a fresh asset directory: {asset_output}")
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
        assets = Path(tmp) / "assets"
        assets.mkdir()
        copy_bridges(module, bundle, sdk, assets, android_runtime)
        assets.rename(asset_output)
        sdk.rename(output)


def assemble(module, artifacts, output, android_runtime=None):
    """Require a complete matrix from the same workflow run."""
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp)
        merged = None
        for target in RELEASE_TARGETS:
            source = artifacts / f"{module}-{target}"
            manifest = json.loads((source / "manifest.json").read_text(encoding="utf8"))
            hashes = manifest.pop("sha256")
            if set(hashes) != {f"{target}/{profile}" for profile in profiles_for(module, target)}:
                raise ValueError(f"Incomplete or unexpected profiles for {module} {target}")
            if merged is None:
                merged = dict(manifest, sha256={})
            if manifest != {k: v for k, v in merged.items() if k != "sha256"}:
                raise ValueError("Target manifest metadata differs")
            merged["sha256"].update(hashes)
            shutil.copytree(source / target, bundle / target)
        (bundle / "manifest.json").write_text(json.dumps(merged), encoding="utf8")
        stage(module, bundle, output, android_runtime)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", choices=PROFILES)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--matrix", action="store_true", help="Require every release profile")
    parser.add_argument("--android-runtime", type=Path, help="Reviewed CPU prefill archive")
    args = parser.parse_args()
    action = assemble if args.matrix else stage
    action(args.module, args.bundle, args.output, args.android_runtime)
