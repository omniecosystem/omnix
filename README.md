# Omnix

Omnix is an open-source, Rust-first runtime for building on-device AI assistants
and other applications. Run local models, give them tools, retrieve relevant
context, store conversations, and run workflows that can recover after an
interruption. Use the Cognitive System API to compose these capabilities or
integrate the Rust modules independently.

OmniAsk uses Omnix for on-device AI. Its native Android app calls the Rust
runtime from Kotlin through JNI. Flutter apps can reach the runtime through the
Dart bindings. The host app owns the interface, media capture, operating-system
permissions and authority to perform external actions.

## Choose your integration

See the [SDK guide](tool/sdk/README.md) for Windows x64 and
Android ARM64 binary integration and external examples.

| Integration | Use it when |
| --- | --- |
| [Dart API](dart-api/README.md) | You want sessions, agents and selected modules coordinated through `package:omnix`. |
| [Kotlin host](kotlin/README.md) | You want native Android integration. Include the Kotlin Gradle subproject and package the Omnix native library and selected runtime with your app. |
| [Module C APIs](doc/ARCHITECTURE.md#language-api-layout) | You want to link Core, Agent, Knowledge, Storage or Workflow from C, C++ or another C-compatible language. |
| Independent Rust crates | You want to compose capabilities directly without Dart or Flutter. |
| Module Dart packages | You want a focused capability in a Flutter application. |

The root Dart package is headless. The current Core, Storage, Knowledge and Nexus
Dart packages require the Flutter SDK for their bindings and build integration.
Workflow is available as an independent Rust crate and through root Omnix's Dart
API; a separate Workflow Dart package is not yet available.

For package paths and dependency rules, see [language API layout](doc/ARCHITECTURE.md#language-api-layout).

## Modules

| Module | Responsibilities | Selectable components |
| --- | --- | --- |
| [Core](modules/omnix_core/README.md) | Model execution, streaming, cancellation, embeddings and model installation | LiteRT-LM, llama.cpp |
| [Storage](modules/omnix_storage/README.md) | Conversation snapshots, workflow checkpoints and vector persistence | SQLite, Qdrant Edge |
| [Knowledge](modules/omnix_knowledge/README.md) | Profile-bound indexing, retrieval and source attribution | Optional Qdrant and Core adapters |
| [Workflow](modules/omnix_workflow/README.md) | Sequential execution, saved results, recovery and cancellation | Host-supplied journals and executors |
| [Agent](modules/omnix_agent/README.md) | Model/tool rounds, skills, agent events and approval contracts | Host-supplied tools and grants |
| [Nexus](modules/omnix_nexus/README.md) | Authenticated A2A exchanges and experimental Matter integrations | A2A, Matter adapters |

The optional agent capability is implemented by the independent Agent module
and composed by root Omnix. Supply tool definitions,
skill instructions, execution callbacks and access policies appropriate to your
application. Core runs the model; Workflow persists jobs; Knowledge supplies
retrieval; Nexus connects permitted remote capabilities.

## Source layout

```text
dart-api/                       Dart package, FRB adapter, build hooks and example
kotlin/                         Kotlin host for the root Rust JNI API
rust/                           Rust composition and transport-independent host APIs
modules/
  omnix_core/
  omnix_storage/
  omnix_knowledge/
  omnix_workflow/
  omnix_agent/
  omnix_nexus/
website/                        Developer website, deployed separately
```

Core, Storage, Knowledge and Nexus use this layout:

```text
modules/omnix_core/
  lib/                          Dart API
  hook/                         Native build configuration
  example/                      Standalone Flutter example
  rust/
    src/                        Flutter Rust Bridge adapter
    backend/
      src/                      Independent Rust implementation
      Cargo.toml                Backend crate manifest
```

Workflow and Agent currently contain independent Rust crates under `rust/backend`,
with Dart integration exposed by root Omnix.

The root Cargo package is `omnix-system`. An application can name its dependency
`omnix` using Cargo's `package = "omnix-system"` dependency alias. The Rust
composition does not depend on FRB. Dart uses the `omnix-dart` adapter and
its `omnix_dart` native library through the existing `package:omnix` imports.
Native Android uses the `omnix_system` JNI library. The module C APIs are separate
crates under the corresponding module's `c-api/` directory.
Current source packages have publication disabled; the older
pub.dev `omnix` release is not this modular Rust-first implementation.

For a local checkout, point the Dart dependency at the package directory:

```yaml
dependencies:
  omnix:
    path: ../omnix/dart-api
```

For a Git dependency, set `path: dart-api` within the dependency's `git` map.
Dart imports use `package:omnix/...`.

## Start a conversation

For native Android, follow the [Kotlin host guide](kotlin/README.md) to configure
the native libraries and open a streaming conversation from Kotlin.

### Dart

Use a compatible local model and include its runtime in the application's native
build configuration. Neither inference runtime is included implicitly.

```yaml
hooks:
  user_defines:
    omnix:
      windows:
        runtimes: [litertlm]
```

The following example takes an absolute model path as its first argument:

```dart
import 'package:omnix/omnix.dart';

Future<void> main(List<String> arguments) async {
  if (arguments.length != 1) {
    throw ArgumentError('Supply an absolute path to a compatible model.');
  }

  final engine = await OmnixCognitiveEngine.open(runtimes: ['litertlm']);
  try {
    final session = await engine.startSession(
      modelPath: arguments.single,
      instructions: 'Reply briefly.',
    );
    try {
      await for (final delta in session.sendStream('Hello')) {
        print(delta);
      }
    } finally {
      await session.close();
    }
  } finally {
    await engine.close();
  }
}
```

Build-time inclusion and runtime selection are separate: selecting a runtime in
Dart cannot add a backend omitted from the native build. Model and native-library
paths must refer to trusted artifacts. Model licensing and device compatibility
depend on the selected model and runtime.

## Platforms and packaging

Android ARM64 LiteRT-LM integration powers OmniAsk, including compatible Gemma
image/audio input and tools. Android packaging requires API 31 or later and
extracted native libraries. Both direct APK packaging and bundle-generated APKs
must preserve that extraction setting.

Windows native integrations include LiteRT-LM and llama.cpp. CPU/GPU availability
depends on the adapter, model and device; NPU support is experimental. Other
targets are not currently supported as complete end-to-end integrations.

Rust and platform compiler tools are build prerequisites. CMake and a C++ compiler
are needed for llama.cpp source builds. Native assets are selected by build hooks;
their manifests document artifact pins, checksums and licensing requirements.
Some Android profiles currently require a separately built pinned archive.

## Examples

Choose an API and run a local conversation from the [examples directory](examples/).

## Development status

The Core SDK has a pre-1.0 release. Module APIs and storage formats can still
evolve. Cargo and pub publication
are disabled for the extracted packages; integrate from a source checkout.
OmniAsk uses Omnix, but applications should verify their own models, target
platforms and lifecycle requirements before deployment.

See [Contributing](CONTRIBUTING.md) for where to make changes and how to check
them. See the [public roadmap](doc/ROADMAP.md) for development priorities.

To work on the aggregate Dart package from the repository root:

```sh
cd dart-api
dart pub get
dart analyze lib test hook
dart test
```

Native integration tests may require explicit runtime and model paths. Tests
without those inputs can be skipped; a skipped native test is not execution
coverage.

After changing bridge declarations, regenerate bindings with
`flutter_rust_bridge_codegen generate` using version `2.13.0`. Applications
consuming the existing bindings do not need to run the generator.

Omnix is licensed under Apache-2.0. Bundled runtimes and other third-party
components retain their own licenses and redistribution requirements.
