# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Exercise the real Windows Dart hook without publishing any artifacts."""

from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading

from storage_ffi import SDK, stage


def test_sdk(dist):
    """Run the shipping SDK tests with native assets resolved by the FFI hook."""
    app = dist / "contract"
    tests = app / "test"
    tests.mkdir(parents=True)
    (app / "pubspec.yaml").write_text("""name: storage_contract
publish_to: none
environment:
  sdk: ^3.12.2
dependencies:
  omnix_storage:
    path: ../omnix_storage
dev_dependencies:
  test: ^1.26.0
  path: ^1.9.1
hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite]
      adapters: [snapshots, graph]
      native_dir: ../assets
      offline: true
""", encoding="utf8")
    for suite in ("native_graph", "native_sqlite", "native_storage", "graph_transport",
                  "conversation_snapshot_store", "sqlite_database", "sqlite_codec", "vector_store"):
        name = f"{suite}_test.dart"
        shutil.copyfile(SDK / "test" / name, tests / name)
    # Replace only FRB initialization. The tests still perform real database I/O.
    (tests / "native_test_support.dart").write_text("""import 'dart:io';

Future<void> loadTestBridge() async {
  if (!File('.dart_tool/lib/omnix_storage_c.dll').existsSync()) {
    throw StateError('Missing SQLite native asset');
  }
}
""", encoding="utf8")
    dart = shutil.which("dart")
    subprocess.run([dart, "pub", "get"], cwd=app, check=True, stdout=subprocess.DEVNULL)
    subprocess.run([dart, "test", "-r", "expanded"], cwd=app, check=True)


def verify(inputs, root):
    requests = []

    class Handler(SimpleHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            super().do_GET()

    dist = root / "dist"
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=str(dist / "assets")))
    stage(inputs, dist, f"http://127.0.0.1:{server.server_port}")
    index = json.loads((dist / "omnix_storage/native/manifest.json").read_text())
    digest = index["sha256"]["windows-x64/sqlite-c"]
    cache = root / "cache"
    cached = cache / digest / "omnix_storage_c.dll"

    vector = "windows-x64/qdrant-c" in index["sha256"]
    probes = {
        "sqlite": ("sqlite_consumer.dart", "PASS SQLite", "omnix_storage_c.dll"),
        "qdrant": ("vector_consumer.dart", "PASS Qdrant", "omnix_vector_c.dll"),
    }

    def run(name, config="", failure=None, engines=("sqlite",)):
        # A new project forces the hook to run again, even when the server is down.
        app = dist / name
        app.mkdir()
        spec = """name: storage_consumer
publish_to: none
environment:
  sdk: ^3.12.2
dependencies:
  omnix_storage:
    path: ../omnix_storage
hooks:
  user_defines:
    omnix_storage:
      native_cache: ../../cache
"""
        if engines != ("sqlite",):
            spec += f"      engines: [{', '.join(engines)}]\n"
        if config:
            spec += "      " + config + "\n"
        (app / "pubspec.yaml").write_text(spec, encoding="utf8")
        subprocess.run([shutil.which("dart"), "pub", "get", "--offline"], cwd=app,
                       check=True, stdout=subprocess.DEVNULL)
        imports, calls = [], []
        for engine in engines:
            source = probes[engine][0]
            shutil.copyfile(Path(__file__).with_name(source), app / source)
            imports.append(f"import '{source}' as {engine};")
            calls.append(f"await {engine}.main();")
        program = imports + ["Future<void> main() async {", *calls, "}"]
        (app / "main.dart").write_text("\n".join(program), encoding="utf8")
        result = subprocess.run([shutil.which("dart"), "run", "main.dart"],
                                cwd=app, capture_output=True, text=True)
        message = result.stdout + result.stderr
        if failure:
            if not result.returncode or failure not in message:
                raise AssertionError(message)
        elif result.returncode or any(probes[e][1] not in message for e in engines):
            raise AssertionError(message)
        else:
            actual = {p.name for p in (app / ".dart_tool/lib").glob("*.dll")}
            expected = {probes[e][2] for e in engines}
            if actual != expected:
                raise AssertionError((actual, expected))
        print(name, "passed", flush=True)

    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        run("missing", "offline: true", "Offline build needs")
        run("online")
        if vector:
            run("vector", engines=("qdrant",))
    finally:
        server.shutdown()
        server.server_close()
    expected = ["/windows-x64-sqlite-c-omnix_storage_c.dll"]
    if vector:
        expected.append("/windows-x64-qdrant-c-omnix_vector_c.dll")
        run("combined", "offline: true", engines=("sqlite", "qdrant"))
    if requests != expected or not cached.is_file():
        raise AssertionError((requests, cached.is_file()))
    run("cached", "offline: true")
    cached.write_bytes(b"broken")
    run("corrupt", "offline: true", "Checksum mismatch")
    run("mirror", "native_dir: ../assets")
    test_sdk(dist)


if __name__ == "__main__":
    if os.name != "nt":
        raise SystemExit("The Windows consumer needs a Windows host.")
    with tempfile.TemporaryDirectory() as directory:
        verify(Path(sys.argv[1]).resolve(), Path(directory))
