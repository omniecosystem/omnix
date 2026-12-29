# Shipping native bridges for Dart and Flutter

The Core 0.3.0 and Storage 0.5.0 candidate matrix has seven Core
bridges and ten Storage C libraries, one per engine and target. Windows and Android each have a default
LiteRT-LM CPU bridge and an alternative with model installation. Apple
targets use CPU text chat only. Apps supply a local model file.

| Target | Bridge | Inference runtime |
| --- | --- | --- |
| Windows x64 | GitHub Release DLL | The build hook fetches the pinned LiteRT-LM archive and extracts the selected libraries. |
| Android ARM64, API 31+ | GitHub Release shared library | Enable extracted native libraries. Core 0.2.0 needs a local archive. Starting with 0.2.1, the hook fetches the pinned CPU runtime. |
| Apple silicon Mac | ARM64 dylib | The hook verifies and bundles the macOS LiteRT-LM archive. |
| iOS device and Apple silicon simulator | Separate ARM64 dylibs | Each target needs its own runtime archive and bridge. |

On Windows, look for build assets in `%LOCALAPPDATA%/omnix/native` or
`%USERPROFILE%/.cache/omnix/native` when the hook environment omits
`LOCALAPPDATA`. Each folder is named by its SHA-256 digest. Apps bundle
their selected libraries and do not depend on this cache after deployment.
Model weights and user data are separate.

## Naming future release assets

Use separate names for the build package, the downloadable asset and the
library loaded by the OS. Cargo builds the Rust package `omnix-core` and
its separate ABI adapter `omnix-core-c` in the same dependency graph.
Keep that distinction in Cargo. Dart applications import `omnix_core`.

For a future manifest revision, use `omnix-<module>-<variant>-<target>.<ext>`
for release assets. Include only dimensions that distinguish actual builds.
The release tag already specifies the version. Examples for Storage are
`omnix-storage-qdrant-android-arm64.so` and
`omnix-storage-sqlite-windows-x64.dll`. These contain Omnix APIs. Keep
upstream runtime names on unmodified third-party binaries. For multi-file
archives, preserve the dependencies' required filenames inside the archive.

Store the download name and loader filename separately in the manifest.
Keep the loader name stable for existing clients and native dependencies.
Never rename existing published assets in place. Migrate the producer,
checksums, Dart hook and verification fixtures in one release. Verify old
package downloads and an empty-cache installation of the new package.

## Consumer contract

Each package works independently. Dart owns the public language API, Rust
owns inference and storage, and Flutter supplies the app UI. Core and Storage use their public
C ABIs through Dart FFI. Android hosts using JNI need the standalone Android adapter.
Each Dart package pins the native libraries it was tested against.

## Qualify the Core C ABI before release

The manual **Flutter Apple Core** workflow builds the local C crate, stages
a schema 3 package and runs a fresh Flutter consumer. Choose one target for
a retry. The full run shares a single Mac, Cargo target directory and
checksum-verified Gemma file. macOS and the iOS simulator run inference.
The iOS device step inspects an unsigned app and cannot establish that the
model runs on a physical iPhone.

For a local candidate, start at the repository root with Python 3.11 or
later, the Rust toolchain pinned in `modules/core/c-api` and the
target toolchain installed. Use fresh output directories outside the checkout.

```sh
python tool/sdk/dart/core_ffi.py android-arm64 ../candidate/native --profile litertlm+model-installation
python tool/sdk/dart/stage_dart.py core ../candidate/native ../candidate/omnix_core
```

Set `ANDROID_NDK_HOME` before the Android build. In a disposable Flutter
project, use the staged package as a path dependency and point the
`omnix_core.native_dir` hook setting at its sibling `omnix_core-assets`.
Include the pinned LiteRT-LM runtime archive in that mirror. Select
`model_installation: true` for the profile above. The hook verifies the
profile and digest before registering the native asset. A schema 2 bridge
cannot substitute for that library.

For Android hardware tests, use a unique test ID, API 31 or newer, ARM64
and extracted native libraries. Supply a verified model in app-private
storage and pass the absolute model path and an existing cache directory
separately. Flutter's temporary directory may resolve to `code_cache`.
Check streaming, history export and restore, cancellation, a new reply
after cancellation, and final handle release. Repeat after a cold restart.

These packages exercise local Rust changes. The release workflow still
uses its registry pins and requires separate qualification before publication.

## Local candidates

Extract both SDK ZIPs under a common directory. Extract each assets ZIP to
a sibling directory named after that archive, without the .zip extension.
For a consumer in a third sibling directory use the following pubspec.

```yaml
dependencies:
  omnix_core:
    path: ../omnix_core
  omnix_storage:
    path: ../omnix_storage
hooks:
  user_defines:
    omnix_core:
      native_dir: ../omnix_core-assets
      bridge: prebuilt
      offline: true
      litertlm_archive: ../litertlm-0.17.1-a.tar.gz
    omnix_storage:
      native_dir: ../omnix_storage-assets
      offline: true
```

For Windows provide the pinned LiteRT-LM archive as shown, or remove
`litertlm_archive` and use a populated cache. Set `offline: false` to fetch
the Windows runtime on a cache miss. For Android ARM64 use API 31+, extracted
native libraries and a CPU profile. With 0.2.1, an explicit
`litertlm_android_archive` wins, followed by an approved runtime in the
release manifest. Otherwise the hook fetches [Flutter Edge AI native-v0.18.0-h](https://github.com/DenisovAV/flutter_edge_ai/releases/tag/native-v0.18.0-h)
directly. For a mirror, put `litertlm-android_arm64.tar.gz` next to the
bridge. Its SHA-256 is `d7ed14f761905cfe50bc06e3693e9abf934a96584c869410a78dfaef26080e62`.
The hook maps `libLiteRtLm.so` to the bridge's `liblitert-lm.so` and
includes `libGemmaModelConstraintProvider.so` by default. The remaining
libraries stay out of the app. The upstream build lacks the optional
prefill-on-init extension. Keep the patched local archive for that API.
Review third-party notices before shipping the app.

Run `dart pub get` and `dart run` for a CLI, or `flutter pub get` and
`flutter run` for an app. Supply the model and a writable database path.
Flutter still needs platform build tools. For offline dependency resolution
use a warm pub cache and `pub get --offline`. The hook setting controls
these native asset downloads only. Building a custom profile from source
can also require dependencies from Cargo.

### Core bridge modes

* `auto` (default) uses an exact package, OS, architecture and feature match.
  Missing profiles take the existing Rust source path.
* `prebuilt` rejects unavailable profiles. Use this in no-Rust consumer tests.
* `source` always uses the Rust builder for local changes or custom features.

An advertised binary that is missing or fails SHA-256 verification fails the
build in both automatic and strict mode. Rebuilding locally requires an
explicit switch to source.

## What happens after installation

1. `dart pub add omnix_core` resolves dependencies
   and caches the package with a small checksum manifest. Adding
   Storage is independent. There is no model download during installation.
2. On `dart run` or a Flutter build, the package hook selects the target
   profile and downloads only its binary. The target and sorted features
   select an asset from a versioned GitHub release. A local `native_dir`
   replaces this lookup and never falls through to the network.
   With no hook settings Core selects LiteRT-LM and Storage selects
   SQLite. Windows x64 obtains and verifies the pinned LiteRT-LM CPU archive
   during the build. The app must still provide a compatible model.
3. Subsequent projects can reuse native files from the per-user cache.
   SHA-256 identifies the contents and is checked before reuse. If a cache
   entry is corrupt, remove only the indicated file and rebuild online. For offline builds, prepopulate the pub
   cache and supply `litertlm_archive` explicitly. Deploy the runtime libraries
   alongside the application.
4. Explicitly selecting llama.cpp or embeddings
   currently requires a source build. The Rust edition of Core still requires
   an explicit runtime feature, for example `cargo add omnix-core --features litertlm`.

## CI candidates

Run **Dart SDK distribution** on the reviewed commit after publishing both
matching Rust crates. Changes to the distribution tooling or prebuilt loader
also run the workflow as a PR check. PR artifacts are for testing only.
Only trigger a release candidate from a trusted ref. The workflow has read
access and no registry publishing credentials.

Each target builds against Cargo.lock outside the checkout, avoiding the
contributor patch. For each module, copy the published version and its
independently verified crates.io checksum into `tool/sdk/dart/<module>-registry.toml`.
The Dart version follows its private bridge version. A packaging patch can
keep the existing public Rust crate pin. Build each module once
per architecture, sharing compilation between profiles in the job. Registry
downloads are cached. Apple jobs cache Cargo targets by platform and dependency inputs.
Each Apple runner builds and exercises its staged bridges. macOS and the
iOS simulator run Gemma and reopen SQLite. The iPhone job checks an
unsigned build and its framework metadata. Physical iPhone testing is separate.
Use the manual Flutter Apple Core workflow for checkout debugging only.

The final job checks profile completeness and digests, stages two package
directories, runs pub validation, and uses local path dependencies in a
standalone Windows Dart consumer. This exercises default selection, Core
initialization and SQLite reopen without Rust tools. It requires no model.
The commit-labelled artifact contains a package ZIP and an assets ZIP per
module. Inspect and extract both. Publish each individual file from the
assets ZIP under the GitHub release tag `dart-<module>-v<version>`, for
example `dart-core-vX.Y.Z`. Never upload the asset ZIP as a substitute for
its individual files. Verify the hosted files against the package manifest
and test a clean consumer without `native_dir` before publishing to pub.dev. These ZIPs are review inputs, not pub
archives or proof of a published installation. Match the run SHA and artifact
digest to the approved release before further testing.

## Preparing a candidate

Use Python 3.11+ and a clean package checkout. Build the private bridge from
the release commit against its exact published crate. Keep outputs outside
Git. The input directory contains manifest.json and one subdirectory per
target and sorted feature set, such as
`windows-x64/sqlite/omnix_storage_c.dll`. Android uses
`android-arm64/qdrant/libomnix_vector_c.so`. Windows and Android Core profiles are
`litertlm` and `litertlm+model-installation` with the corresponding Core
library name. Only include profiles actually built and tested.

```json
{
  "schema": 1,
  "package": "omnix_storage",
  "version": "0.5.0",
  "sha256": {"windows-x64/sqlite": "<64 lowercase hex digits>"}
}
```

Run `python tool/sdk/dart/stage_dart.py storage BUNDLE NEW_OUTPUT` from the
repository root. Repeat for Core using its own reviewed manifest. The tool
writes a manifest (schema 3 for Core, schema 1 for Storage) to NEW_OUTPUT/native, places verified assets
in NEW_OUTPUT-assets and omits the development Cargo lockfile. Pass
`--android-runtime PATH` only for an approved Core redistribution. The
stager verifies the CPU prefill archive against its fixed pin before
including it in the asset set and enabling automatic acquisition. Each package carries its
own loader because pub consumers cannot import repository-level helpers.

Checksums detect corruption. Release CI must independently establish artifact
provenance, check licenses and package contents, and test each staged package
without Rust on PATH before publication. Exercise inference, cancellation
and SQLite reopen on target hardware. Check both default and strict selection
and keep source builds covered. Staging never uploads a package.
