# Omnix examples

Start with a local text conversation. Use the tested
[Gemma 4 E2B CPU model](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm)
and follow the instructions for your API.

| API | Example | What you need |
| --- | --- | --- |
| C ABI | [Windows C++ client](windows-c/) | [Windows x64 SDK](../tool/sdk/WINDOWS.md), Visual Studio C++ tools, CMake and PowerShell 7 |
| Kotlin | [Android chat app](android-kotlin/) | [Kotlin AAR](../tool/sdk/README.md), Android toolchain and ARM64 device |
| Rust | [LiteRT-LM chat](../modules/omnix_core/rust/backend/examples/litertlm_chat.rs) | [Core build and run instructions](../modules/omnix_core/rust/backend/README.md), Cargo and a compatible runtime |
| Dart | [Flutter showcase](../dart-api/example/) | [Dart API](../dart-api/README.md), Flutter and the native build prerequisites |

The Windows and Android examples can fetch and verify the pinned LiteRT-LM CPU
runtime. For exact SDK downloads and model setup, see the [installation guide](../tool/sdk/README.md).

To index and search local text, use the [Knowledge Rust quickstart](knowledge-rust/)
or the [Windows x64 C SDK sample](../tool/sdk/KNOWLEDGE-WINDOWS.md).
The Rust example also shows how to serve an explicitly public corpus through Nexus.

To host a public A2A agent, start with the [Nexus public agent example](public-a2a-agent/).

To try Nexus networking without downloading a model, run the
[two-peer A2A walkthrough](../modules/omnix_nexus/rust/transport/README.md).

For larger Rust integrations, see [agent composition](../rust/examples/),
[knowledge and storage](../modules/omnix_knowledge/), and
[durable workflow checkpoints](../modules/omnix_workflow/rust/backend/examples/checkpoint.rs).
