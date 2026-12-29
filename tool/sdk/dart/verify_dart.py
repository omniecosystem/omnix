# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Verify staged SDKs in one standalone Dart process on Windows."""

import argparse
import json
import os
from build_bridges import prepare
from pathlib import Path
import shutil
import subprocess

from stage_dart import PROFILES, assemble

CORE_CONSUMER = """
import 'dart:io';
import 'package:omnix_core/omnix_core.dart';

Future<void> main() async {
  final core = OmnixCore();
  final platforms = await core.supportedPlatforms();
  if (!platforms.contains('windows')) throw StateError('Missing Windows Core');
  // Platform reporting alone never opens the native library.
  try {
    await core.loadModel(modelPath: File('missing.litertlm').absolute.path);
    throw StateError('A missing model was accepted');
  } on StateError catch (error) {
    if (!error.toString().contains('model-header-unavailable')) rethrow;
  }
}
"""

CONSUMER = """
import 'dart:io';
import 'package:omnix_core/omnix_core.dart';
import 'package:omnix_storage/omnix_storage.dart';

Future<void> main() async {
  final core = OmnixCore();
  final platforms = await core.supportedPlatforms();
  if (!platforms.contains('windows')) throw StateError('Missing Windows Core');
  // Platform reporting alone never opens the native library.
  try {
    await core.loadModel(modelPath: File('missing.litertlm').absolute.path);
    throw StateError('A missing model was accepted');
  } on StateError catch (error) {
    if (!error.toString().contains('model-header-unavailable')) rethrow;
  }
  final path = File('verify.db').absolute.path;
  final db = OmnixSqliteDatabase(path: path);
  await db.batch([const OmnixSqliteStatement('CREATE TABLE sample(id INTEGER)'),
                  const OmnixSqliteStatement('INSERT INTO sample VALUES (17)')]);
  await db.close();
  final reopened = OmnixSqliteDatabase(path: path);
  final result = await reopened.query('SELECT id FROM sample');
  await reopened.close();
  if (result.rows.single.single != 17) throw StateError('SQLite reopen failed');
  print('Verified Windows Core and SQLite persistence.');
}
"""


def verify(inputs, output, windows_runtime=None, *, core_only=False):
    modules = ("core",) if core_only else PROFILES
    output.mkdir(parents=True)
    # Prevent an accidental source fallback from passing on a provisioned runner.
    env = os.environ.copy()
    env["PATH"] = os.pathsep.join(
        entry for entry in env["PATH"].split(os.pathsep)
        if not any(shutil.which(tool, path=entry) for tool in ("cargo", "rustup", "rustc"))
    )
    env.pop("FLUTTER_ROOT", None)
    # Windows PATHEXT may return dart.EXE. Dart's hook runner appends
    # another .exe when the suffix is uppercase.
    dart = shutil.which("dart.exe" if os.name == "nt" else "dart", path=env["PATH"])
    if not dart:
        raise RuntimeError("A standalone Dart SDK is required")

    def run(directory, *args):
        subprocess.run([dart, *args], check=True, env=env, cwd=directory)

    app = output / "consumer"
    app.mkdir()
    (app / "pubspec.yaml").write_text("name: verify_sdk\nenvironment:\n  sdk: ^3.12.2\n")
    (app / "main.dart").write_text(CORE_CONSUMER if core_only else CONSUMER)
    for module in modules:
        package = f"omnix_{module}"
        sdk = output / package
        assemble(module, inputs, sdk)
        if module == "core" and os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch":
            # Preserve opt-in source profiles such as llama.cpp in release packages.
            prepare(module, sdk / "rust")
        # Archive only clean inputs, before pub creates caches and locks.
        if not core_only:
            shutil.make_archive(str(sdk), "zip", output, package)
            assets = sdk.with_name(package + "-assets")
            shutil.make_archive(str(assets), "zip", assets)
        run(sdk, "pub", "publish", "--dry-run")
        run(app, "pub", "add", package, "--path", str(sdk))
    # Release URLs become live only after review. Exercise the same pins
    # against the per-module asset sets built by this run.
    with (app / "pubspec.yaml").open("a", encoding="utf8") as spec:
        spec.write("\nhooks:\n  user_defines:\n")
        for module in modules:
            spec.write(f"    omnix_{module}:\n      native_dir: ../omnix_{module}-assets\n")
            if windows_runtime:
                spec.write("      offline: true\n")
                if module == "core":
                    path = json.dumps(str(windows_runtime.resolve()))
                    spec.write(f"      litertlm_archive: {path}\n")
    run(app, "pub", "get", "--offline")
    run(app, "run", "main.dart")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--windows-runtime", type=Path, help="Local pinned archive for offline hooks")
    parser.add_argument("--core-only", action="store_true", help="Check Core without preparing a release")
    args = parser.parse_args()
    verify(args.inputs.resolve(), args.output.resolve(), args.windows_runtime, core_only=args.core_only)
