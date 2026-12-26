# Omnix Core

Run local models through an independent Rust implementation with a Dart API.
Core owns model execution, runtime resources, streaming, cancellation, embedding
execution and optional model installation. It does not require root Omnix,
Knowledge, Storage or Nexus.

The backend crate is in `rust`. The [Dart package](dart-api/) and its FRB
bridge live together and build through Flutter Native Assets.

Native C and C++ hosts can use the [Core C API preview](c-api/README.md) from a
source checkout. It builds against the independent Rust backend with Cargo.

## Where to make changes

| Task | Starting point |
| --- | --- |
| Choose a runtime or inspect a model | [Registry](rust/src/runtime/mod.rs), [routing tests](rust/src/runtime/tests.rs) and [model requests](rust/src/model/mod.rs) |
| Change the conversation contract | [Conversation API](rust/src/conversation/mod.rs) |
| Regenerate native declarations | [Generator instructions](rust/tool/bindings-generator/README.md) and [generated files](rust/src/generated/) |
| Change LiteRT-LM behavior | [Adapter](rust/src/providers/litertlm.rs) and [conversation modules](rust/src/providers/litertlm/) |
| Change GGUF execution | [llama.cpp adapter](rust/src/providers/llamacpp.rs) and [native handles](rust/src/providers/llamacpp/native.rs) |
| Manage model lifetimes or downloads | [Ownership](rust/src/ownership.rs) and [installation](rust/src/installation.rs) |
| Change Flutter packaging | [Build hook](dart-api/hook/build.dart) and [helpers](dart-api/tool/src/) |

The [Rust crate](rust/) and its lockfile share a single workspace root.
The C and Dart bridges consume that crate independently.
Keep provider tests beside the behavior they exercise. When adding a runtime,
test format detection, unsupported configurations, cancellation and teardown.

## Select runtimes

Dart and Flutter default to LiteRT-LM CPU. To include both engines, install
Rust and the native build tools and configure the consuming app as follows.

```yaml
hooks:
  user_defines:
    omnix_core:
      runtimes: [litertlm, llamacpp]
```

Choose `[litertlm]`, `[llamacpp]` or both. Runtime selection controls what is
built and bundled; a runtime switch cannot add an excluded engine to the binary.
Invalid, empty and duplicate selections fail explicitly.

Rust applications consume `rust` with `default-features = false` and
the `litertlm` and/or `llamacpp` features. Core calls the upstream native APIs
directly. The llama.cpp integration builds pinned C/C++ sources; consumers need
CMake and a C++ compiler, but do not need to generate bindings.

## How native loading works

In this checkout the Dart bridge delegates to [LocalModels](rust/src/runtime/local/mod.rs).
It probes the header on a worker thread, checks requested input types and
uses the matching compiled provider. A failed load returns its error. Core
never retries by dropping a required capability or sending data elsewhere.

A Rust host can keep one loader per trust boundary. Sharing is opt-in.
[Engine identity](rust/src/runtime/local/identity.rs) includes the model and
runtime files, effective context size, media settings and cache directory.
Each conversation keeps its own history.

```rust
use omnix_core::{CoreError, LocalModels};
use std::path::Path;

fn check_model(path: &Path) -> Result<(), CoreError> {
    let models = LocalModels::default();
    let model = models.load(path, Default::default())?;
    println!("{}", model.provider_id());
    Ok(())
}
```

For a custom provider, implement `RuntimeProvider`, register it in your own
`RuntimeRegistry` and build a request with `ModelRequest::for_text_file`.
This works for recognized formats. Adding a new container requires a probe
and a `ModelFormat` variant. To expose it through the built-in loader, add
the adapter, build feature, target packaging and tests for that target.

## Start a conversation

`loadModel` inspects the model container to choose a bundled runtime. Supply an
absolute path to a trusted, compatible model.

```dart
import 'package:omnix_core/omnix_core.dart';

Future<void> greet(String absoluteModelPath, void Function(String) onText) async {
  final model = await OmnixCore().loadModel(modelPath: absoluteModelPath);
  try {
    final conversation = await model.startConversation(maxOutputTokens: 128);
    try {
      await for (final delta in conversation.sendStream('Say hello.')) {
        onText(delta);
      }
    } finally {
      await conversation.close();
    }
  } finally {
    await model.close();
  }
}
```

Use `cancelGeneration` to request cancellation of streamed generation. Closing
a conversation requests stop and drains native completion. Native cleanup may
take longer than stopping visible text; a runtime callback must finish before
its resources can safely be released.

## Model and conversation ownership

Model and conversation handles retain native resources independently. Closing a
model handle does not invalidate a conversation that retains its engine.
`shareRuntime: true` opts into compatible-load sharing through the Rust model
pool; it does not merge conversation histories.

The LiteRT-LM adapter retains up to 16 logical conversations per loaded model,
with one live native conversation at a time. Switching conversations rebuilds
native context from owned history while retaining model weights. Root Omnix
adds session lifecycle and persistence above Core. GGUF conversations share
weights while keeping separate text histories.

The Rust tool-conversation `restart` operation allocates fresh logical state on
the same loaded LiteRT-LM model without warming an empty native conversation.
Restoring the incoming history prepares its actual native context once; direct
use without a restore prepares it on send. Normal conversation starts retain
their configured initialization policy. A rejected replacement checkpoint does
not evict the current native context merely by allocating the replacement.

Opt-in input-overflow recovery checks native admission again after summarizing.
If a pending tool result still does not fit, one stronger recovery may summarize
completed tool exchanges within the current turn. The original user request,
pending assistant call and incoming result stay verbatim. Recovery never
dispatches a host tool again and remains bounded; an oversized irreducible input
still returns an error. Runtime/model limits and available memory are distinct.

Text `exportHistory` and `restoreHistory` snapshots support application-owned
persistence. They are versioned history records, not portable KV caches.
Restore requires a fresh conversation and compatible settings. Unsupported
history formats and context overflow return errors rather than silently
discarding content.

LiteRT-LM checks the native KV-cache count after generation so reaching context
capacity is not silently accepted as a finished answer. Optional compaction can
summarize older text context and make up to two tool-free text continuations,
preserving the partial answer without replaying host actions. Compaction remains
disabled by default. Unrecoverable capacity limits are explicit errors. This
does not provide a general EOS/output-limit finish-reason API or estimate token
usage for arbitrary incoming media.

With compaction enabled, explicit LiteRT-LM history restoration attempts eager
prefill. A measured native count within `min(512, capacity / 8)` tokens of the
window triggers bounded summarization of older text exchanges while retaining
the latest complete exchange. The candidate replaces working context only after
native admission with a lower token count. Older unsupported media, insufficient
history or failed preparation keep the original transcript. If eager admission
fails, restoration retains the streaming recovery path for the next input;
it does not claim that deferred work is complete. This policy can increase
restoration time and does not reserve enough space for every possible next input.
No tool executor runs during preparation. Compaction remains disabled by default.

Structured event streams also carry `Progress(RecoveryPhase)` separately from
text and reasoning. The JSON bindings expose `kind: "progress"` with a phase in
`text`: `summarizingContext`, `restoringContext` or `resumingResponse`. Hosts can
display localized status while retaining cancellation. Text-only stream helpers
ignore these non-answer events. Recovery remains serialized on the native owner
thread; progress reporting does not make the runtime support concurrent decode.

## Media, embeddings and runtime settings

Compatible LiteRT-LM models can accept image and WAV audio input. Enable the
required encoders when loading the model. Media support depends on both the
model contents and adapter; the current llama.cpp adapter does not provide
image/audio input or tool parity with LiteRT-LM.

The optional embedding APIs support explicit embedding profiles and separate
document/query conventions. Select `embedding_engine: true` for the LiteRT-LM
embedding engine in the Dart build configuration. The Rust backend also offers
separate `litertlm-embedding-engine` and `litertlm-embeddings` features.

`cacheDirectory` selects an existing, absolute, host-owned LiteRT-LM optimized
cache directory. Omitting it keeps the runtime's native default. Core does not
treat this as a portable cache or migrate it between runtimes.

Sampling, output, context and accelerator controls are runtime-specific.
Unsupported combinations return explicit errors. CPU/GPU execution depends on
the chosen adapter and device; NPU support remains experimental.

## Installation and background transfers

Inference does not download a model implicitly. Enable Rust
`model-installation` or Dart `model_installation: true` to use
`OmnixModelInstaller` for verified imports, downloads and artifact registration.

The installer also supports host-managed transfers: reserve a durable destination,
write a completed download to that destination, then verify and publish it without
a second model copy. Your host supplies background scheduling and platform
download services. Check available space and retain an existing working model
until its replacement is verified.

## Native packaging

Windows x64 LiteRT-LM libraries are acquired and checksum-verified by the build
hook. Offline builds can supply the exact pinned archive. llama.cpp is compiled
into the selected bridge.

Android LiteRT-LM packaging targets ARM64 and API 31 or later. It requires a
verified archive and extracted native libraries. Configure extraction for both
direct APKs and bundle-generated APKs. GPU profiles require their matching
accelerator libraries and host manifest declarations; a CPU-only archive cannot
satisfy a GPU build.

A trusted `libraryPath` override is available for LiteRT-LM, not GGUF. Loading
native code from an arbitrary path can execute code or crash the process. Prefer
the pinned bundle and retain the [third-party notices](THIRD_PARTY_NOTICES.md)
when redistributing it.

Android LiteRT-LM and Windows native integrations have been exercised.
Availability is model- and adapter-specific; other native targets and browser
execution are not complete supported integrations. Inspect the selected
adapter's capabilities before offering a feature in your application.

## Development

Run Cargo from inside `modules/core/` so its local Cargo configuration
selects the checked-out Rust implementation for bridge tests. The Flutter
package excludes that configuration and pins the registry crate exactly.
For release verification, use an independent project outside the repository
and check the resolved crate source before testing.

From `modules/core/`:

```sh
cargo test --manifest-path rust/Cargo.toml --workspace --features litertlm,llamacpp
cd dart-api
flutter pub get
cargo test --manifest-path rust/Cargo.toml --features litertlm,llamacpp
```

The standalone Flutter application is in `dart-api/example/`. Real-model tests require
compatible local model and runtime inputs; tests without those inputs may skip.
Model files are not included.

The backend and bridge pin their build dependencies and toolchains in their
Cargo manifests and toolchain files. Source builds need Rust and the target
platform's compiler tools. Only maintainers changing bridge declarations need
`flutter_rust_bridge_codegen` version `2.13.0`.

Install [omnix-core](https://crates.io/crates/omnix-core) for Rust or
[omnix_core](https://pub.dev/packages/omnix_core) for Dart or Flutter. See the
[release record](../../releases/core/0.2.2/) for checksums and tested configurations.
