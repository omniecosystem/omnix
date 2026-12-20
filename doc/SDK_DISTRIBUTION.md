# Shipping native bridges for Dart and Flutter

The published Core 0.1.0 and Storage 0.2.0 packages build their Rust bridges
from source. Prebuilt bridges are under evaluation for the next releases.
A source checkout contains no binaries.

## Consumer contract

Each package works independently. Dart owns the public language API, Rust
owns inference and storage, and Flutter supplies the app UI. Android hosts using the optional
[Java helper](../modules/storage/dart-api/README.md#android-java-and-kotlin-callbacks)
register it explicitly. A Dart bridge is private to its matching package.
C and C++ developers should use the separate public C API and matching SDK.

For a staged Windows x64 package, add the following to the consuming pubspec.
Use path dependencies pointing at the two staging directories for local tests.

```yaml
hooks:
  user_defines:
    omnix_core:
      bridge: prebuilt
      runtimes: [litertlm]
    omnix_storage:
      bridge: prebuilt
      engines: [sqlite]
```

Run `dart pub get` and `dart run` for a CLI, or `flutter pub get` and
`flutter run` for an app. Supply the model and a writable database path.
The runtime libraries are separate from the bridge. Windows can fetch the
pinned LiteRT-LM archive or use a local copy. Android ARM64 requires API 31+
for these prebuilds and the pinned Android archive. Set
`litertlm_android_archive` to an absolute path or a path relative to the consuming pubspec. Flutter still needs its platform build tools.

* `auto` (default) uses an exact package, OS, architecture and feature match.
  Missing profiles take the existing Rust source path.
* `prebuilt` rejects unavailable profiles. Use this in no-Rust consumer tests.
* `source` always uses the Rust builder for local changes or custom features.

An advertised binary that is missing or fails SHA-256 verification fails the
build in both automatic and strict mode. Rebuilding locally requires an
explicit switch to source.

## What happens after installation

1. Once the candidate ships, `dart pub add omnix_core` resolves dependencies
   and caches the package, including all its bundled bridge profiles. Adding
   Storage is independent. There is no model download during installation.
2. On `dart run` or a Flutter build, the package hook selects the target
   profile. With no hook settings Core selects LiteRT-LM and Storage selects
   SQLite. Windows x64 obtains and verifies the pinned LiteRT-LM CPU archive
   during the build. The app must still provide a compatible model.
3. A subsequent build can reuse cached files. A fresh build directory may
   require the runtime archive again. For offline builds, prepopulate the pub
   cache and supply `litertlm_archive` explicitly. Deploy the runtime libraries
   alongside the application.
4. Explicitly selecting llama.cpp, embeddings, graph, snapshots or Qdrant
   currently requires a source build. The Rust edition of Core still requires
   an explicit runtime feature, for example `cargo add omnix-core --features litertlm`.

## CI candidates

Run **Dart SDK distribution** on the reviewed commit after publishing both
matching Rust crates. Changes to the distribution tooling or prebuilt loader
also run the workflow as a PR check. PR artifacts are for testing only.
Only trigger a release candidate from a trusted ref. The workflow has read
access and no registry publishing credentials.

Each target builds against Cargo.lock outside the checkout, avoiding the
contributor patch. When updating Core, copy the published version and its
independently verified crates.io checksum into `tool/sdk/dart/core-registry.toml`.
Storage already uses the registry entry in its lock. Build each module once
per architecture, sharing compilation between profiles in the job. Registry
downloads are cached. Compiled outputs are isolated per run.

The final job checks profile completeness and digests, stages two package
directories, runs pub validation, and uses local path dependencies in a
standalone Windows Dart consumer. This exercises default selection, Core
initialization and SQLite reopen without Rust tools. It requires no model.
The commit-labelled artifact contains two ZIPs of the staged directories.
Extract each one before using pub. These ZIPs are review inputs, not pub
archives or proof of a published installation. Match the run SHA and artifact
digest to the approved release before further testing.

## Preparing a candidate

Use Python 3.11+ and a clean package checkout. Build the private bridge from
the release commit against its exact published crate. Keep outputs outside
Git. The input directory contains manifest.json and one subdirectory per
target and sorted feature set, such as
`windows-x64/sqlite/omnix_storage_bridge.dll`. Android uses
`android-arm64/sqlite/libomnix_storage_bridge.so`. Core profiles are
`litertlm` and `litertlm+model-installation` with the corresponding Core
library name. Only include profiles actually built and tested.

```json
{
  "schema": 1,
  "package": "omnix_storage",
  "version": "0.2.0",
  "sha256": {"windows-x64/sqlite": "<64 lowercase hex digits>"}
}
```

Run `python tool/sdk/dart/stage_dart.py storage BUNDLE NEW_OUTPUT` from the
repository root. Repeat for Core using its own reviewed manifest. The tool
copies tracked package files, omits the development Cargo lockfile, and
checks each supplied binary against the manifest. Each package carries its
own loader because pub consumers cannot import repository-level helpers.

Checksums detect corruption. Release CI must independently establish artifact
provenance, check licenses and package contents, and test each staged package
without Rust on PATH before publication. Exercise inference, cancellation
and SQLite reopen on target hardware. Check both default and strict selection
and keep source builds covered. Staging never uploads a package.
