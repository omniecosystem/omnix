# Omnix Core for Rust

Run local inference through directly integrated native runtime APIs. This crate
owns provider selection, model and conversation lifetimes, streaming,
cancellation and embedding execution. It does not execute host tools, store
documents or depend on Flutter.

## Add Core to a Rust application

For a LiteRT-LM model, select the runtime in your application's Cargo manifest.

```toml
[dependencies]
omnix-core = { version = "0.4.0", features = ["litertlm"] }
```

For GGUF text models on Windows, select `llamacpp`. With both providers
enabled, the built-in loader reads the file header and opens the matching
runtime. Supply an absolute path to a trusted model.

```rust,no_run
use omnix_core::{ConversationOptions, CoreError, LocalModels};
use std::path::Path;

fn ask(path: &Path, question: &str) -> Result<String, CoreError> {
    let models = LocalModels::default();
    let model = models.load(path, Default::default())?;
    let mut chat = model.start_conversation(ConversationOptions {
        thinking: false,
        system_prompt: None,
        max_output_tokens: 128,
        sampling: None,
    })?;
    chat.send(question)
}
```

Try the [local chat example](https://github.com/omniecosystem/omnix/blob/main/modules/core/rust/examples/local_chat.rs)
with a model and one or more questions. Keep the conversation open for follow-up questions. For explicit accelerator
configuration see the [LiteRT-LM example](https://github.com/omniecosystem/omnix/blob/main/modules/core/rust/examples/litertlm_chat.rs).
Hosts can register a [custom provider](https://github.com/omniecosystem/omnix/blob/main/modules/core/rust/tests/custom_provider.rs)
for a recognized format with `RuntimeRegistry`.

## Upgrading from 0.3

Keep `litertlm` for automatic runtime delivery. Use `litertlm-runtime` only
when your host already supplies compatible native libraries. For custom
providers, enable `host-provider` and register them with `RuntimeRegistry`.

With `history`, use `conversation::snapshot::export` and
`conversation::snapshot::restore` to save and resume a conversation.
Restore into a fresh session with the intended system prompt. Text history
can move between compatible providers. Media checkpoints depend on the
original provider. Treat snapshot contents as private application data.

With `model-installation`, continue passing the same installation root.
Existing model directories stay in place. New installations use shorter
directory names. Use the path returned by the installer. If both layouts
exist for the same model, the installer reports a conflict and keeps both.

## Choose runtime features

Choose at least one provider feature explicitly. No runtime is selected by default.

| Feature | Purpose |
| --- | --- |
| `host-provider` | Supply a Rust provider through `RuntimeRegistry` without requiring a built-in engine |
| `litertlm` | LiteRT-LM conversations, media input, tools and history |
| `litertlm-runtime` | Same inference API for hosts that package their own compatible LiteRT-LM libraries. Skips the Rust runtime downloader. |
| `llamacpp` | llama.cpp GGUF text inference and history |
| `model-installation` | Verified imports, HTTPS downloads and host-managed transfer registration |
| `litertlm-embedding-engine` | LiteRT-LM embedding engine, including compatible multimodal models |
| `litertlm-embeddings` | Separate single-input LiteRT tensor encoder with explicit tokenizer and pooling conventions |

Features include their required dependencies; actual input modalities and
accelerators also depend on the model and runtime distribution. The current
llama.cpp adapter does not implement media or tool conversations. Inspect
provider capabilities before selecting a model.

### Supply your own Rust provider

Use `cargo add omnix-core --no-default-features --features host-provider`
with a version that includes this feature. Implement `RuntimeProvider` and
`LoadedModel`, then register the provider on your own `RuntimeRegistry`.
See [the registration test](tests/custom_provider.rs) for an existing
format. This test uses a stub model and performs no inference.

The host-only build omits `LocalModels`, which configures built-in engines.
This feature does not add a dynamic plugin loader or custom file formats.
Cargo features are additive. Another dependency can still enable an engine.

## Model storage

Give the installer an absolute, application-owned directory. Persist the path
returned by the installer or look it up through the registry. Treat directory
names as private to Core.

New installations use a short filename label and a suffix derived from the
full checksum, role and filename. Core checks the full specification in
`installed.json` before reuse or removal. Earlier installations stay at
their original paths. A conflicting directory blocks writes. Removing an
external registration leaves the linked file in place.

Older SDKs cannot discover compact installations. Avoid alternating installer
versions against a shared directory.

## Build and run

From this directory, with a compatible model at an absolute path:

```sh
cargo test --locked --features litertlm --lib
cargo run --locked --features litertlm --example litertlm_chat -- /absolute/path/model.litertlm "Say hello."
cargo run --locked --features llamacpp --example gguf_chat -- /absolute/path/model.gguf
```

Replace the model paths with local files. Models are not included. llama.cpp
builds the pinned C/C++ source and requires CMake and a C++ compiler. Generated
C bindings are checked in; ordinary consumers do not need libclang.

On Windows x64 MSVC and Apple Silicon (macOS 14+, experimental), standalone
Cargo builds with `litertlm` acquire a checksum-pinned CPU distribution
and stage its native libraries beside executables,
examples and tests. Deploy those libraries with the executable. For an offline
build, set `OMNIX_CORE_LITERTLM_ARCHIVE` to the exact pinned archive.

For ARM64 iOS builds, Cargo stages the device or simulator libraries under
`target/<triple>/<profile>/omnix-ios-runtime/`. The host application still
needs to embed and sign the appropriate frameworks. The bundled loader looks
for `Frameworks/LiteRtLm.framework/LiteRtLm` inside the iOS app or under
`Contents` in a macOS app. This staging step alone does not enable inference in an iPhone app.

A host that supplies its own verified native packaging can set
`OMNIX_CORE_LITERTLM_HOST_PACKAGING` to bypass Cargo's acquisition step.
This does not supply libraries or change runtime capabilities. The Dart Native
Assets hook handles packaging separately, including Android archives.

Use `LiteRtLmProvider::from_bundled` for the bundled distribution. An unsafe
`from_library` override requires trusted, ABI-compatible native libraries;
loading an arbitrary library executes native code in the host process.

## Ownership and execution

Providers are registered explicitly. Selection checks requested format, platform
and capabilities; it does not silently fall back after a selected provider fails.

Conversations retain their model resources. A `ModelPool` can share compatible
loads without sharing conversation histories; the host's key must identify both
the artifact and every engine-affecting setting. Optional execution admission
bounds concurrent inference and queued work.

Use streaming APIs for stoppable generation. Cancellation requests stop, but
native callbacks must drain before their resources can be released. Closing a
handle may therefore take longer than stopping visible output. The LiteRT-LM
adapter retains up to 16 logical conversations per loaded model and switches
one live native conversation between them by replaying owned history. The host manages persistence.

History and checkpoints are versioned transcript records, not portable native
KV caches. Restore operations require compatible settings and validate input
bounds. Tool declarations and results pass through Core; the host or root
orchestrator executes tools and supplies results.

## Media and embeddings

Messages carry text and encoded image/audio bytes, not host file paths.
Admission validates size and format bounds. WAV audio uses mono 16 kHz PCM16;
hosts handle capture and conversion. Enable the required model encoders before
sending media. Unsupported inputs return errors.

Embedding profiles identify weights, preprocessing and output conventions.
Keep document and query conventions consistent with the selected model.
Embedding execution does not own a vector database or retrieval policy.

## Tests and bindings

The library suite includes contract tests with synthetic models and media.
Passing those tests does not establish native inference support on another
target or for another model. Real-model integration tests require explicit local
artifacts; inspect each test's environment variables and ignored-test annotation
before running it.

The [binding generator](https://github.com/omniecosystem/omnix/blob/main/modules/core/rust/tool/bindings-generator/README.md) verifies pinned headers
before regeneration. Generated declarations do not replace adapter tests.

See the [module guide](https://github.com/omniecosystem/omnix/blob/main/modules/core/README.md) for the Dart API, platform packaging
requirements and current runtime limitations. Retain the
[third-party notices](THIRD_PARTY_NOTICES.md) when redistributing native artifacts.

## Packaged llama.cpp sources

The repository preserves the [upstream snapshot and provenance](vendor/LLAMA_UPSTREAM.md).
The Cargo manifest excludes unused accelerator and remote backends from the
published CPU build. When changing build flags, review those exclusions and
run the llama.cpp tests from an extracted Cargo package offline.
