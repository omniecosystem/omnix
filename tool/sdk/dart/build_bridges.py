# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Build one release target outside all workspace Cargo patches."""

import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import tomllib

from stage_dart import APPLE_TARGETS, PROFILES, RELEASE_TARGETS, ROOT, library_name, profiles_for, sdk_version

TRIPLES = {"windows-x64": "x86_64-pc-windows-msvc", "android-arm64": "aarch64-linux-android"}
TRIPLES.update({
    "macos-arm64": "aarch64-apple-darwin",
    "ios-arm64": "aarch64-apple-ios",
    "ios-sim-arm64": "aarch64-apple-ios-sim",
})
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def registry_lock(module, lock, pin):
    # Contributor locks resolve the local module. Replace only its entry,
    # preserving the exact transitive dependencies tested in the checkout.
    name = f"omnix-{module}"
    version = pin["version"]
    checksum = pin["checksum"]
    if not re.fullmatch(r"[0-9a-f]{64}", checksum):
        raise ValueError(f"Invalid registry checksum for {name}")
    header = f'name = "{name}"\nversion = "{version}"\n'
    if lock.count(header) != 1:
        raise ValueError(f"Update the {name} registry pin for the release")
    return lock.replace(header, header + f'source = "{REGISTRY}"\nchecksum = "{checksum}"\n')


def registry_pin(module):
    return tomllib.loads(Path(__file__).with_name(f"{module}-registry.toml").read_text())


def prepare(module, work):
    source = ROOT / "modules" / module / "c-api"
    shutil.copytree(source / "src", work / "src")
    shutil.copyfile(source / "Cargo.toml", work / "Cargo.toml")
    shutil.copyfile(source / "rust-toolchain.toml", work / "rust-toolchain.toml")
    channel = tomllib.loads((source / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    lock = (source / "Cargo.lock").read_text(encoding="utf8")
    pin = registry_pin(module)
    if module == "storage":
        manifest = work / "Cargo.toml"
        spec = manifest.read_text(encoding="utf8")
        dependency = tomllib.loads(spec)["dependencies"]["omnix-storage"]
        if dependency["version"] != "=" + pin["version"]:
            raise ValueError("Publish the matching Rust Storage crate and update storage-registry.toml first")
        spec = spec.replace('path = "../rust", ', '')
        if "path" in tomllib.loads(spec)["dependencies"]["omnix-storage"]:
            raise ValueError("Release must resolve Storage from crates.io")
        manifest.write_text(spec, encoding="utf8")
    else:
        # Agent is an optional checkout-only adapter, never a Dart dependency.
        manifest = work / "Cargo.toml"
        spec = manifest.read_text(encoding="utf8")
        spec = re.sub(r"^(?:legacy-knowledge-agent|omnix-agent) = .*\n", "", spec, flags=re.M)
        lib = work / "src/lib.rs"
        code = lib.read_text(encoding="utf8")
        start = code.index('#[cfg(feature = "legacy-knowledge-agent")]')
        end = code.index('mod knowledge_agent;', start) + len('mod knowledge_agent;')
        lib.write_text(code[:start] + code[end:], encoding="utf8")
        spec = spec.replace('path = "../rust"', f'version = "={pin["version"]}"')
        if any("path" in dep for dep in tomllib.loads(spec)["dependencies"].values()):
            raise ValueError("Release must resolve Core from crates.io")
        manifest.write_text(spec, encoding="utf8")
        lock = re.sub(r'\[\[package\]\]\nname = "omnix-agent"\n.*?(?=\[\[package\]\])',
                      "", lock, flags=re.S).replace(' "omnix-agent",\n', "")
    lock = registry_lock(module, lock, pin)
    (work / "Cargo.lock").write_text(lock, encoding="utf8")
    # The Dart package and its private bridge can ship a patch independently
    # of the public runtime crate pinned above.
    return channel, sdk_version(module)


def ndk_tools():
    host = "windows-x86_64" if os.name == "nt" else "linux-x86_64"
    return Path(os.environ["ANDROID_NDK_HOME"]) / "toolchains/llvm/prebuilt" / host / "bin"


def environment(target):
    env = dict(os.environ, OMNIX_CORE_LITERTLM_HOST_PACKAGING="1")
    if target == "windows-x64":
        env["RUSTFLAGS"] = "-C target-feature=+crt-static"
    elif target in APPLE_TARGETS:
        env.update(MACOSX_DEPLOYMENT_TARGET="10.15", IPHONEOS_DEPLOYMENT_TARGET="13.0")
    else:
        tools = ndk_tools()
        suffix = ".cmd" if os.name == "nt" else ""
        cc = str(tools / "aarch64-linux-android31-clang")
        env.update(CC_aarch64_linux_android=cc + suffix, CXX_aarch64_linux_android=cc + "++" + suffix,
                   AR_aarch64_linux_android=str(tools / "llvm-ar"),
                   CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=cc + suffix,
                   RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384")
    return env


def verify_android(binary):
    tools = ndk_tools()
    report = subprocess.check_output(
        [str(tools / ("llvm-readelf.exe" if os.name == "nt" else "llvm-readelf")),
         "-W", "-h", "-l", str(binary)], text=True
    )
    alignments = [int(line.split()[-1], 16) for line in report.splitlines()
                  if line.strip().startswith("LOAD ")]
    if "AArch64" not in report or not alignments or min(alignments) < 16384:
        raise ValueError(f"Expected an ARM64 bridge with 16 KB page alignment: {binary}")


def build(module, target, work, output):
    if work.resolve().is_relative_to(ROOT) or output.exists():
        raise ValueError("Use a separate build directory and fresh output")
    channel, version = prepare(module, work)
    triple = TRIPLES[target]
    package = f"omnix_{module}"
    hashes = {}
    env = environment(target)
    if module == "core" and target == "macos-arm64":
        env["MACOSX_DEPLOYMENT_TARGET"] = "14.0"
    for profile in sorted(profiles_for(module, target)):
        name = library_name(module, target, profile)
        built_name = library_name(module, target, "sqlite") if module == "storage" else name
        if module == "storage":
            env["CARGO_PROFILE_RELEASE_STRIP"] = "symbols"
        subprocess.run(["cargo", f"+{channel}", "build", "--release", "--locked",
                        "--target", triple, "--target-dir", str(work / "target"),
                        "--no-default-features", "--features", profile.replace("litertlm", "litertlm-runtime").replace("+", ",")],
                       cwd=work, env=env, check=True)
        key = f"{target}/{profile}"
        destination = output / key / name
        destination.parent.mkdir(parents=True)
        shutil.copyfile(work / "target" / triple / "release" / built_name, destination)
        if target == "android-arm64":
            verify_android(destination)
        with destination.open("rb") as binary:
            hashes[key] = hashlib.file_digest(binary, "sha256").hexdigest()
    manifest = dict(schema=3 if module == "core" else 1, package=package, version=version, sha256=hashes)
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", choices=PROFILES)
    parser.add_argument("target", choices=TRIPLES)
    parser.add_argument("work", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    build(args.module, args.target, args.work.resolve(), args.output.resolve())
