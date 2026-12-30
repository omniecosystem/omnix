# Omnix

**Extended Mind**

Omnix gives a device an Extended Mind. It helps people express what they want
in everyday language, draw on information they choose and use tools they
authorize. Start with a local conversation. Add capabilities as the work demands.

Omnix is open source and built in Rust. Your application selects individual
modules and owns the interface, permissions and external actions. See the
[Extended Mind design](doc/EXTENDED_MIND.md) for the relationship between
human needs, modules and the technologies underneath them.

[Developer docs](https://omnix.omniecosystem.xyz/docs) · [Examples](examples/) ·
[Releases](https://github.com/omniecosystem/omnix/releases) ·
[Architecture](doc/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

## Choose a layer

| Build with | Core | Storage |
| --- | --- | --- |
| Rust for typed operations and providers | [Crate](modules/core/rust/) | [Crate](modules/storage/rust/) |
| C for native applications and language bindings | [Header](modules/core/c-api/include/omnix_core.h) | [Header](modules/storage/c-api/include/omnix_storage.h) |
| Dart for apps and Flutter UI | [Package](modules/core/dart-api/) | [Package](modules/storage/dart-api/) |

C coverage varies by module. The [Storage guide](modules/storage/README.md)
distinguishes the published Dart path from the experimental C transport.

## Run your first local conversation

| API | Where to start | Delivery |
| --- | --- | --- |
| C / C++ | [Build and run the Windows example](tool/sdk/WINDOWS.md) | Windows x64 Core SDK ZIP with the C header, DLL, import library, and CMake example |
| Kotlin | [Build and run the Android example](examples/android-kotlin/README.md) | Android ARM64 Core AAR for API 31+ |
| Rust | [Run the Core conversation example](modules/core/rust/README.md) | [omnix-core on crates.io](https://crates.io/crates/omnix-core) |
| Dart | [Dart and Flutter guide](modules/core/dart-api/README.md) and [example](modules/core/dart-api/example/README.md) | [omnix_core on pub.dev](https://pub.dev/packages/omnix_core) |

For **Dart and Flutter on Windows x64**, run `dart pub add omnix_core` or
`flutter pub add omnix_core`. Core selects LiteRT-LM CPU by default.
The first build fetches the verified bridge and runtime. Supply a compatible
model separately. Android ARM64 requires a local runtime archive.
See [native delivery](doc/SDK_DISTRIBUTION.md) for details.

The [0.1.0 SDK release](https://github.com/omniecosystem/omnix/releases/tag/v0.1.0)
qualifies **CPU text conversations with LiteRT-LM** on Windows x64 and Android
ARM64. Download a compatible local model. The samples use
[`gemma-4-E2B-it.litertlm`](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm)
(2.59 GB). The [SDK installation guide](tool/sdk/README.md) covers checksums,
toolchains, and how the sample builds fetch and verify the pinned runtime.

For source integrations, pin a Git tag or exact revision. See the [Core release record](releases/core/) for registry checksums. The older pub.dev `omnix` package
predates this implementation.

## Modules

| Module | What it owns |
| --- | --- |
| [Core](modules/core/README.md) | Model loading, conversations, streaming, cancellation, and embeddings. Select LiteRT-LM or llama.cpp for supported configurations. |
| [Agent](modules/agent/README.md) | Model and tool rounds, skills, events, and approval contracts. The host supplies tools and permissions. |
| [Knowledge](modules/knowledge/README.md) | [Rust and Windows x64 C SDKs](https://github.com/omniecosystem/omnix/releases/tag/knowledge-v0.1.0) for local indexing and attributed retrieval. |
| [Storage](modules/storage/README.md) | SQLite records and Qdrant Edge vectors. |
| [Workflow](modules/workflow/README.md) | Durable execution, saved results, retry, and recovery. |
| [Nexus](modules/nexus/README.md) | [Rust A2A SDK](https://github.com/omniecosystem/omnix/releases/tag/nexus-v0.1.0) for public agents, plus paired exchanges and experimental Matter. |

See the [module guide](doc/MODULES.md) for scope and the
[integration guide](doc/MODULE_COMPOSITION.md) for how modules work together.
Runtime, model, and platform combinations determine which modalities and
accelerators are available. The module guides document their validation scope.

## Repository layout

| Path | Contents |
| --- | --- |
| [`modules/`](modules/) | Core and Storage use `rust/`. Other modules use `rust/backend/`. Language adapters sit alongside `rust/`. |
| [`kotlin/`](kotlin/README.md) | Android Kotlin SDK and the Rust JNI adapter in `kotlin/native/` |
| [`examples/`](examples/) | Native sample apps and links to package-specific examples |
| [`website/`](website/README.md) | Developer website |

Core, Agent, Knowledge, Storage, and Workflow have module C APIs under
`c-api/`. Core, Knowledge, Storage, and Nexus also have module Dart packages
under `dart-api/`. Agent and Workflow have no standalone Dart SDK yet.
The [language API layout](doc/ARCHITECTURE.md#language-api-layout) maps
these adapters to their Rust owners.

## Contribute

See [CONTRIBUTING.md](CONTRIBUTING.md) for build and test instructions,
[the roadmap](doc/ROADMAP.md) for development priorities, and
[SECURITY.md](SECURITY.md) for vulnerability reporting. Omnix is licensed under
[Apache-2.0](LICENSE). Bundled runtimes and other third-party components retain
their own licenses and redistribution requirements.
