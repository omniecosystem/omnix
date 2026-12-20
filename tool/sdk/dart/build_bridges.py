# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Build one release target outside all workspace Cargo patches."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

from stage_dart import PROFILES, ROOT, TARGETS

TRIPLES = {"windows-x64": "x86_64-pc-windows-msvc", "android-arm64": "aarch64-linux-android"}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def prepare(module, work):
    source = ROOT / "modules" / module / "dart-api" / "rust"
    shutil.copytree(source / "src", work / "src")
    shutil.copyfile(source / "Cargo.toml", work / "Cargo.toml")
    channel = tomllib.loads((source / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    lock = (source / "Cargo.lock").read_text(encoding="utf8")
    # Core's contributor lock uses modules/core/.cargo/config.toml. Replace
    # only that local entry, retaining every transitive dependency pin.
    if module == "core":
        pin = tomllib.loads(Path(__file__).with_name("core-registry.toml").read_text())
        header = f'name = "omnix-core"\nversion = "{pin["version"]}"\n'
        if lock.count(header) != 1:
            raise ValueError("Update the Core registry pin for the release")
        lock = lock.replace(header, header + f'source = "{REGISTRY}"\nchecksum = "{pin["checksum"]}"\n')
    packages = tomllib.loads(lock)["package"]
    crate = next(p for p in packages if p["name"] == f"omnix-{module}")
    if crate.get("source") != REGISTRY or not crate.get("checksum"):
        raise ValueError("Expected a checksum-pinned registry crate")
    (work / "Cargo.lock").write_text(lock, encoding="utf8")
    return channel, crate["version"]


def ndk_tools():
    host = "windows-x86_64" if os.name == "nt" else "linux-x86_64"
    return Path(os.environ["ANDROID_NDK_HOME"]) / "toolchains/llvm/prebuilt" / host / "bin"


def environment(target):
    env = dict(os.environ, OMNIX_CORE_LITERTLM_HOST_PACKAGING="1")
    if target == "windows-x64":
        env["RUSTFLAGS"] = "-C target-feature=+crt-static"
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
    name = TARGETS[target].format(package=package)
    hashes = {}
    for profile in sorted(PROFILES[module]):
        subprocess.run(["cargo", f"+{channel}", "build", "--release", "--locked",
                        "--target", triple, "--target-dir", str(work / "target"),
                        "--no-default-features", "--features", profile.replace("+", ",")],
                       cwd=work, env=environment(target), check=True)
        key = f"{target}/{profile}"
        destination = output / key / name
        destination.parent.mkdir(parents=True)
        shutil.copyfile(work / "target" / triple / "release" / name, destination)
        if target == "android-arm64":
            verify_android(destination)
        with destination.open("rb") as binary:
            hashes[key] = hashlib.file_digest(binary, "sha256").hexdigest()
    manifest = dict(schema=1, package=package, version=version, sha256=hashes)
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", choices=PROFILES)
    parser.add_argument("target", choices=TRIPLES)
    parser.add_argument("work", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    build(args.module, args.target, args.work.resolve(), args.output.resolve())
