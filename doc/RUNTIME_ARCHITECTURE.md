# Omnix runtime architecture and rollout

Review baseline — [Flutter Edge AI at 1eb0bc932](https://github.com/DenisovAV/flutter_edge_ai/tree/1eb0bc932). The reference is a source of design lessons. Its platform matrix is evidence about that project alone.

## Core as a meta-runtime

**Omnix is the Extended Mind. Omnix Core is its meta-runtime.**

An application opens a model, creates a conversation, streams a turn, can
stop that turn and releases its handles. The model chooses the provider at
load time. The loaded model and its conversations keep that provider for
their lifetime. Never reroute an active conversation during cancellation.

Keep this lifecycle in Rust. Native language bindings translate arguments,
ownership, callbacks and errors. They do not choose a provider. Each provider
maps Core operations to its runtime and reports unsupported capabilities
explicitly. Cancellation is cooperative. A stop request and a confirmed
cancelled outcome are separate events.

A new inference runtime, including one developed in-house, should pass the
same load, unsupported-input, streaming, cancellation and cleanup tests.
Embedding-only models need their own operation contract. They need not
implement a conversation to participate.

### What gets compiled

The [Rust crate](../modules/core/rust/Cargo.toml) owns routing and the
provider adapters. The [C library](../modules/core/c-api/Cargo.toml) forwards
Cargo features to that crate. Its default enables LiteRT-LM. Adding
`--features llamacpp` keeps that default and builds both adapters.
Use `--no-default-features --features llamacpp` for llama.cpp alone.

On Windows, [build.rs](../modules/core/rust/build.rs) builds the vendored
llama.cpp and ggml static libraries. They link into `omnix_core_c.dll`.
LiteRT-LM uses separate native runtime files. Model weights stay outside
both. At open time the container header selects a compiled provider.
A missing provider requires a compatible build.

### Qualifying Dart model ownership

The [model worker tests](../modules/core/dart-api/test/ffi_model_worker_test.dart)
exercise an internal C ABI adapter. Each worker owns a separate pool.
Compatible shared opens get independent handles. A live conversation
retains its engine after its model handles close. This worker serializes
operations and does not yet replace the public conversation transport.

Set `OMNIX_GGUF_MODEL` and `OMNIX_LITERT_MODEL` to absolute paths to
trusted local text models, and optionally set `OMNIX_TEST_CACHE` to an
existing cache directory. From `modules/core/dart-api` run against a
dual-provider Windows build with its LiteRT-LM dependencies.

```powershell
dart --packages=.dart_tool/package_config.json -DOMNIX_CORE_FFI_LIBRARY=C:/staged/omnix_core_c.dll test/ffi_model_worker_test.dart
```

### Optional C features and remaining Dart parity

- The [installation probe](../modules/core/c-api/tests/dart/bin/install.dart)
  covers verified import, optional HTTPS, adoption, inventory and external
  scheduler handoff. The opt-in Dart installer forwards progress and
  cancellation through the existing single-use stream. Real OS background jobs need
  device tests across process restarts.
- The [embedding probe](../modules/core/c-api/tests/dart/bin/embedding.dart)
  exercises EmbeddingGemma 2 text on Windows x64 CPU. Qualify media bundles
  separately. The legacy LiteRT model plus tokenizer path remains in FRB.
- Use the original error pointer to read its category before freeing it.
  Preserve operation-specific diagnostics. Installer failures still use a
  common backend category until Rust exposes typed installer errors.

### Qualifying the Dart installer

Build a trusted local Core C library with `model-installation`. From
`modules/core/dart-api` after `dart pub get`, run the public API tests
against the staged library. Leave out the network flag for offline tests.

```powershell
dart --packages=.dart_tool/package_config.json -DOMNIX_CORE_FFI_LIBRARY=C:/staged/omnix_core_c.dll -DOMNIX_TEST_NETWORK=true test/ffi_installation_test.dart
```

With an unoptimized native build, add `-DOMNIX_TEST_SLOW_IMPORT=true`
to exercise cancellation during a 128 MiB import. The probe needs a
transfer longer than the 200 ms polling interval. Workers retain one
progress snapshot per job. Each host isolate allows 32 concurrent jobs.
Cancelling a subscription waits for native cleanup. A fresh installer
can recover pending reservations in the same store.

### Qualifying the Dart encoder

The public `OmnixEmbeddingModel` API can exercise the direct ABI in a
maintainer build. The default path still uses FRB. The compile-time override
selects the installer and EmbeddingGemma 2. It must point to a trusted local Core
library built with `litertlm-embedding-engine` and its runtime dependencies.
Keep machine paths out of published build settings.

From `modules/core/dart-api` on Windows, after `dart pub get`, set
`OMNIX_EMBEDDING_MODEL` to an absolute text bundle path and run the following
against a locally staged DLL. This exercises the package API separately
from the Native Assets hook.

```powershell
dart --packages=.dart_tool/package_config.json -DOMNIX_CORE_FFI_LIBRARY=C:/staged/omnix_core_c.dll test/ffi_embedding_test.dart
```

The [worker](../modules/core/dart-api/lib/src/ffi/encoder_worker.dart) keeps
the native handle on one isolate. The model serializes requests, drains
accepted work before close and rejects subsequent calls. Before release,
replace the override with verified asset resolution and qualify the legacy
tokenizer and media paths.

## Changing models in an application

A host may keep one visible thread while switching models. Finish or stop
the current turn, export completed text pairs or prepare a portable transcript,
and create a fresh session with the target model. Keep native checkpoints
with their compatible runtime. Check context capacity, supported input types
and tool policy before replay. Preserve the original thread on failure.
Record the model on each new answer and change the active session only
after a successful restore. A new-chat default is a separate preference.

The [handoff probe](../modules/core/c-api/tests/dart/bin/handoff.dart)
checks transcript continuity across llama.cpp and LiteRT-LM. Model output
quality remains a separate concern.

## Decisions

Keep the short path through a single loadModel call. Separate five questions in the implementation.

| Question | Owner | Contract |
| --- | --- | --- |
| Which model should be offered? | OmniAsk | Product policy, onboarding, disk and memory guidance, consent |
| What was installed? | Omnix model management | Stable identity, validated files and provenance, activation and leases |
| Which runtime can load it? | Omnix Core in Rust | Probe the container, respect explicit pins, require all requested capabilities |
| Which accelerator can run it? | Runtime adapter with Core policy | Match model variant, device, drivers and packaged libraries. Report actual execution |
| Which native code should the app ship? | SDK packaging | Resolve by target and build profile. Pin and verify each release asset |

A default in OmniAsk is a product decision. It does not require enabling the same feature in every crate. Preserve the existing Dart candidate defaults and explicit Rust features pending a separate decision.

## Reference lessons

- [Provider registry](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/flutter_edge_ai/lib/src/registry/engine_registry.dart) and [catalog pins](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/flutter_edge_ai/lib/src/registry/provider_selection.dart). Providers advertise eligibility. Pinning and priority resolve overlaps deterministically. Omnix already has [RuntimeRegistry](../modules/core/rust/src/runtime/mod.rs), strict capability matching and stable registration order. Preserve [header detection](../modules/core/rust/src/model/mod.rs) for imports.
- [LiteRT-LM build hook](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/litertlm_dart/hook/build.dart) and [SQLite lessons](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/flutter_edge_ai_sqlite/hook/build.dart). Keep binaries out of pub archives. Key build caches by verified contents. Track actual files as hook dependencies. Separate compiler caches from private models, app databases and runtime-generated user data.
- [Backend fallback](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/flutter_edge_ai_litertlm/lib/src/adapter/backend_fallback.dart). Separate unavailable, skipped, failed and selected backends. The reference Flutter adapter can try GPU then CPU, or eligible NPU then GPU then CPU. The underlying LiteRT-LM binding can be strict. No hardware ranking works for every model. Require explicit fallback policy and release failed resources before another attempt.
- [Installation manifests](https://github.com/DenisovAV/flutter_edge_ai/blob/1eb0bc932/packages/flutter_edge_ai/lib/src/model_management/installation_manifest.dart). Support multi-file bundles, per-file roles, size, hashes, origins, provider pins, resumable transfers, transactional activation and restart recovery. Retain installed models independently of application upgrades.
- Use upstream integrations selectively. The reference delegates GGUF to llamadart and Qdrant to its UniFFI SDK. ONNX has separate native and browser implementations. MediaPipe uses platform packaging. OS-provided models require availability checks. Web needs its own WebAssembly, WebGPU or browser providers. Access to a paired native host is an explicit Nexus operation.

## Runtime comparison

The [reference packages](https://github.com/DenisovAV/flutter_edge_ai/tree/1eb0bc932/packages)
illustrate why support must be measured per operation, model, device and build.

| Runtime | Flutter Edge AI at the review revision | Omnix Core local conversation loader |
| --- | --- | --- |
| LiteRT-LM | Native FFI on Android, iOS, macOS, Windows and Linux. Web preview. NPU eligibility depends on vendor and model bundle. | Default provider for LiteRT-LM containers. CPU by default. The Rust adapter also has GPU and NPU configuration. |
| llama.cpp | GGUF via llamadart with a separate browser path. Generation and embedding acceleration differ. | Opt-in GGUF v3 text on Windows x64 CPU. Requires a supported chat template. |
| ONNX | Native GenAI for generation and ORT for embeddings. Separate browser implementations. Generation has narrower GPU coverage and no general NPU route. | Planned. Treat the model, external weights, tokenizer and generation configuration as one installation. |

The [local loader](../modules/core/rust/src/runtime/local/mod.rs) identifies
the container. The [registry](../modules/core/rust/src/runtime/mod.rs) checks
provider eligibility. A provider ID identifies the selected implementation.
Measure actual hardware use separately. Keep native FFI out of browser code.

## Binding migration

The [C contract](../modules/core/c-api/include/omnix_core.h) covers model and
conversation handles, sampling, multipart input, streamed events, cancellation,
[versioned snapshots](../modules/core/rust/src/conversation/snapshot.rs)
and between-turn settings.
The [Dart probe](../modules/core/c-api/tests/dart/bin/probe.dart) exercises
the ABI independently of the published SDK.

Before switching the SDK, compare history restoration, reconfiguration,
reasoning and progress events, shared loads, errors and cancellation with
the existing bridge. Account separately for embeddings, installation and
transfer operations. Retain the public Dart API and verify application
restart and Stop during generation on each target before retiring FRB.

## Delivery checklist

- [x] Build Core and Storage bridges from locked registry sources. Separate release assets from package metadata, verify checksums, test retries, offline mirrors and concurrent readers. See [distribution](SDK_DISTRIBUTION.md).
- [x] Allow the Android ARM64 CPU archive to be staged after checking the approved digest. Keep manual archive overrides.
- [ ] Qualify runtime redistribution and notices, publish assets on reviewed version tags and test clean hosted installations before public packages. Validate cancellation, restart and physical Android inference.
- [x] Move remaining format-specific dispatch in [the Dart bridge](../modules/core/dart-api/rust/src/native/models.rs) behind shared Rust provider loading. Preserve media, history, tool, cache and lifetime behavior. Test a [synthetic new provider](../modules/core/rust/tests/custom_provider.rs) through the same public interface with no binding edits.
- [ ] Add backend discovery, explicit preferences, strict mode, selection diagnostics and measured hardware qualification. Never retry a failed generation as a new operation silently.
- [ ] Extend installation to atomic multi-file manifests with interrupted transfer, corruption and restart tests.
- [ ] Qualify llama.cpp as a separately acquired prebuilt option. Use ONNX to test extensibility with a new provider. Add Linux x64 with real consumer tests. Track per-runtime, OS, ABI, accelerator and model evidence separately.
- [ ] Evaluate Apple, web, built-in AI, embedded and server paths independently. A package build alone establishes packaging, not inference or feature parity.
