# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Compare two Windows x64 Qdrant DLLs through the corresponding Dart SDKs."""

import argparse
import json
from pathlib import Path
import shutil
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

from storage_ffi import SDK, STORAGE, digest, stage


def build(root, mode, binary):
    dist = root / mode
    if mode == "ffi":
        inputs = root / "inputs"
        engine = inputs / "windows-x64/qdrant"
        engine.mkdir(parents=True)
        shutil.copyfile(binary, engine / "omnix_storage_c.dll")
        (engine / "sha256").write_text(digest(binary), encoding="ascii")
        stage(inputs, dist)
    else:
        sdk = dist / "omnix_storage"
        for folder in ("hook", "lib", "tool"):
            shutil.copytree(SDK / folder, sdk / folder)
        shutil.copyfile(SDK / "pubspec.yaml", sdk / "pubspec.yaml")
        (dist / "assets").mkdir()
        shutil.copyfile(binary, dist / "assets/windows-x64-qdrant-omnix_storage_bridge.dll")
        manifest = dict(schema=2, package="omnix_storage", version="0.4.0",
                        sha256={"windows-x64/qdrant": digest(binary)})
        (sdk / "native").mkdir()
        (sdk / "native/manifest.json").write_text(json.dumps(manifest), encoding="utf8")

    app = dist / "consumer"
    app.mkdir()
    spec = """name: storage_benchmark
publish_to: none
environment:
  sdk: ^3.12.2
dependencies:
  omnix_storage:
    path: ../omnix_storage
hooks:
  user_defines:
    omnix_storage:
      engines: [qdrant]
      native_dir: ../assets
      offline: true
"""
    if mode == "frb":
        spec += "      bridge: prebuilt\n"
    (app / "pubspec.yaml").write_text(spec, encoding="utf8")
    shutil.copyfile(STORAGE / "c-api/tests/parity/tool/vector_benchmark.dart", app / "main.dart")
    for args in (["pub", "get", "--offline"], ["build", "cli", "-t", "main.dart", "-o", "out"]):
        subprocess.run([shutil.which("dart"), *args], cwd=app, check=True)
    bundle = app / "out/bundle"
    dll, = (bundle / "lib").glob("*.dll")
    if digest(dll) != digest(binary):
        raise ValueError(f"Unexpected {mode} library in bundle")
    exe, = (bundle / "bin").glob("*.exe")
    return exe


def compare(executables, pairs):
    rows = []
    for pair in range(pairs):
        order = ("frb", "ffi") if pair % 2 == 0 else ("ffi", "frb")
        for writer, reader in (order, order[::-1]):
            with TemporaryDirectory() as root:
                (Path(root) / ".vector-benchmark").touch()
                for phase, mode in (("write", writer), ("read", reader), ("verify", writer)):
                    raw = subprocess.check_output([executables[mode], phase, root], text=True)
                    result = json.loads(raw)
                    if result["phase"] != phase:
                        raise ValueError(result)
                    rows.append(dict(pair=pair, mode=mode, **result))
        print(f"Pair {pair + 1} passed", flush=True)
    return rows


def summarize(rows):
    for mode in ("frb", "ffi"):
        for phase in ("write", "read"):
            group = [r for r in rows if r["mode"] == mode and r["phase"] == phase]
            print(mode, phase, "openUs", median(r["openUs"] for r in group))
            for op in (["insert"] if phase == "write" else ["search", "filtered"]):
                print(mode, op, {k: median(r[op][k] for r in group) for k in ("p50Us", "p95Us")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frb", type=Path)
    parser.add_argument("ffi", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pairs", type=int, default=8)
    args = parser.parse_args()
    if not 1 <= args.pairs <= 100:
        parser.error("Choose 1 to 100 pairs")
    out = args.output.resolve()
    out.mkdir()
    apps = {mode: build(out, mode, getattr(args, mode)) for mode in ("ffi", "frb")}
    results = compare(apps, args.pairs)
    (out / "results.json").write_text(json.dumps(results, indent=2), encoding="utf8")
    summarize(results)
