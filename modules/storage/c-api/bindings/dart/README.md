# Storage C ABI from Dart

This independent consumer generates Dart bindings from the [SQLite](../../include/omnix_storage.h)
and [vector](../../include/omnix_vector.h) headers.
It uses no FRB or OmniAsk dependency. [SqliteWorker](lib/sqlite_worker.dart)
owns one connection per isolate and queues calls in arrival order.
[NativeConnection](lib/src/native_connection.dart) owns native allocations for both engines.
The [snapshot probe](lib/snapshot_store.dart) separately exercises synchronous callbacks.

## Run on Windows x64

From this directory with Rust and Dart installed, use PowerShell.

~~~powershell
cargo build --locked --manifest-path ../../Cargo.toml --target-dir .dart_tool/native
$env:STORAGE_DLL = (Resolve-Path .dart_tool/native/debug/omnix_storage_c.dll).Path
dart pub get
dart analyze
dart test
~~~

To regenerate after a header change, run 'dart run tool/ffigen.dart' with
libclang installed. LIBCLANG_DLL can point to the library and CLANG_INCLUDE
to its header directory. Review the generated diff before testing.

## Compare with the shipping Dart API

After the commands above, keep the same shell and run the comparison package.
Only this second package requires the SDK and its FRB build hook.

```powershell
Set-Location ../../tests/parity
dart pub get
dart test test ../../../dart-api/test/native_sqlite_test.dart ../../../dart-api/test/sqlite_database_test.dart ../../../dart-api/test/sqlite_codec_test.dart
```

The [comparison](../../tests/parity/test/transport_test.dart) injects an [FFI adapter](../../tests/parity/test/ffi_transport.dart)
into the SDK and runs the same cases with its default FRB transport.
The FFI path is experimental. It requires an explicit library path, uses
one isolate per connection and exercises SQLite. The vector comparison
below uses the SDK build hooks and independently packaged libraries.

## Windows x64 benchmark

From `../../tests/parity` after `dart pub get`, run `./tool/benchmark.ps1` in
PowerShell 7. The script builds release DLLs against the same local Rust
source and writes per-process JSON to a unique temporary directory. It
keeps build artifacts there for inspection. Run on an idle machine.

The AOT executable loads one library per process. Eight pairs alternate
order. Startup measures library loading, creating a temporary database
and the first query. After measuring one and eight open connections, the
runner closes seven and uses one connection for the remaining workloads.
Each workload has ten warmups. The report takes the median of the runs
for each percentile and throughput. Writes count transactions per second.
RSS is a process working-set estimate relative to startup, not allocation
tracking. Native DLL sizes exclude the Dart executable and application.

## Qdrant compatibility and timing on Windows x64

From the repository root, supply two vector-only Windows DLLs built from the
same Storage and Qdrant revisions. Use identical optimization settings.
The [runner](../../../../../tool/sdk/dart/compare_storage_vectors.py) needs
the Dart dependencies in the pub cache and a fresh output directory outside
the checkout.

```powershell
python tool/sdk/dart/compare_storage_vectors.py $frbDll $ffiDll "$work/vector-results"
```

Both SDKs compile the [same Dart program](../../tests/parity/tool/vector_benchmark.dart)
to native executables. In each direction, one process writes 256 deterministic
384-dimensional vectors. A second process opens that index through the other
transport, verifies ranking and metadata, filters, and deletes one point.
The original transport then checks that the deletion persisted and another
point survived. The runner alternates order over eight pairs. Search timings
include result checks after ten warmups. Open timings exclude process startup.
Keep the raw `results.json` to assess variation between runs.

## Private precompiled candidate

The manual [Storage FFI workflow](../../../../../.github/workflows/storage-ffi.yml)
builds Windows x64 and Android ARM64 (API 31+). Its artifact contains
`omnix_storage/` and `assets/`. Place an independent consumer beside them
and use the following pubspec entries for an offline build.

```yaml
dependencies:
  omnix_storage:
    path: ../omnix_storage
hooks:
  user_defines:
    omnix_storage:
      native_dir: ../assets
      offline: true
```

SQLite is the default. Enable Qdrant in the manual workflow or build the
extra libraries below. Under `omnix_storage` beside `offline`, set
`engines: [qdrant]` for vector search alone or `engines: [sqlite, qdrant]`
for both. Selection happens at build time. The candidate SQLite binary includes both
graph and snapshot support. Existing `adapters` lists are validated, but
omitting an adapter does not trim this experimental binary. Graph tables
are created only by graph operations. Snapshots use a separate file.

The [vector example](../../../../../tool/sdk/dart/vector_consumer.dart)
uses fixed embeddings and a temporary index.

Run the [SQLite consumer](../../../../../tool/sdk/dart/sqlite_consumer.dart) with
`dart run` on Windows or call it from a Flutter app. Android needs a minimum
SDK of 31 and `flutter build apk --release --target-platform android-arm64`.
The hook validates the package pins, stages one C library per selected engine and registers
the asset used by generated bindings. No runtime network access is required.

From the repository root on Windows with the pinned Rust toolchain, Windows
C++ tools, Android ARM64 Rust target and ANDROID_NDK_HOME set to NDK 28.2.13676358:

```powershell
$work = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
python tool/sdk/dart/storage_ffi.py windows-x64 "$work/inputs"
python tool/sdk/dart/storage_ffi.py android-arm64 "$work/inputs"
# Optional vector artifacts
python tool/sdk/dart/storage_ffi.py windows-x64 "$work/inputs" --engine qdrant
python tool/sdk/dart/storage_ffi.py android-arm64 "$work/inputs" --engine qdrant
python tool/sdk/dart/storage_ffi.py stage "$work/inputs" --output "$work/candidate"
Push-Location "$work/candidate/omnix_storage"
dart pub get
dart analyze
Pop-Location
python tool/sdk/dart/verify_storage_ffi.py "$work/inputs"
```

For a privately hosted test, stage with `--asset-base https://host/path`
and serve the contents of `assets/` there. SQLite consumers can then omit the hooks
block. Keep the engine selection for vector support. With no asset base the hook uses only the cache or an explicit mirror.
`native_cache` overrides the digest-keyed cache directory. The verifier uses
a loopback server and a disposable cache. This private candidate
cannot be published. The normal SDK still uses FRB.

## Apple verification

In the manual Apple SDK distribution workflow, select `storage_ffi=sqlite`
for the SQLite probe or `both` to include vector search. Choose one target
to retry it or `all` to run sequentially on one Mac. Exact native cache
hits skip Rust installation and compilation. Staging still validates the
hashes, and the Flutter apps are rebuilt and tested on every run. These selections skip
the standard bridge jobs and publish nothing. Leave `storage_ffi` disabled
to use the original distribution workflow.

The macOS and simulator tests exercise the staged SDK in a fresh Flutter
project. The iPhone step builds an unsigned release and inspects the bundled
frameworks. A physical iPhone still needs a separate on-device test.
To reproduce the combined check on macOS from the repository root, use
`bash tool/sdk/apple/storage_ffi.sh all both "$(mktemp -d)/storage"` with
Flutter 3.44.6, Python 3.12, Rustup and Xcode installed.

On a Mac with Xcode, install the pinned Rust toolchain with the targets
`aarch64-apple-darwin`, `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
The build commands above also accept `macos-arm64`, `ios-arm64` and
`ios-sim-arm64`. Stage only targets built successfully. Simulator and device
assets have separate hashes even though both use ARM64. Check actual loading
and persistence on each platform before distributing a candidate.
