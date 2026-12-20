# Core runtime routing

Core selects explicitly registered runtime providers using artifact format,
target, required capabilities and host preference.
An unavailable preference fails; loading must not silently choose a provider
that drops requested functionality.

## Route a local text model

Build a request with `ModelRequest::for_text_file(path, target)` and pass it
to `RuntimeRegistry::select` to inspect the choice before loading. The registry
filters by format, target, capabilities and any explicit provider preference.
Highest priority wins, with registration order breaking ties. A failed load
returns the provider error. The caller decides whether to try another engine.

The Dart bridge currently dispatches the detected format directly to a compiled
loader. GGUF selects llama.cpp and LiteRT-LM selects LiteRT-LM. Priority only
applies to providers registered with the Rust registry.

## Add a provider

1. Implement the [runtime contract](../modules/core/rust/src/runtime/mod.rs)
   under [providers](../modules/core/rust/src/providers/) behind a Cargo feature.
2. Extend [header detection](../modules/core/rust/src/model/mod.rs) for a new
   container. Test misleading filenames, incompatible targets, missing features
   and explicit preferences in the [registry tests](../modules/core/rust/src/runtime/tests.rs).
3. Test loading, cancellation and teardown. For Dart support, update the
   [build hook](../modules/core/dart-api/hook/build.dart) and
   [native loader](../modules/core/dart-api/rust/src/native/models.rs).

## Explicit inclusion

Select `litertlm`, `llamacpp` or both for standalone Core.
Root Omnix exposes corresponding `core-litertlm` and `core-llamacpp` features.

Dart consumers select runtimes through native build-hook configuration.
At least one runtime is required for a Core execution build; neither is a
default. Selection during inference cannot add a compiled-out backend.

## Artifact validation

`probe_model_format` inspects container headers rather than trusting file
extensions. Unknown, truncated or unsupported containers fail explicitly.
A recognized header does not establish trustworthy provenance, valid tensors
or support for every advertised modality.

Model acquisition is separate from loading.
Inference does not download executable dependencies or model files implicitly.

## LiteRT-LM

Rust calls the pinned native C interface.
Windows build-time delivery verifies archive checksums and stages required
libraries. Offline input must satisfy the same digest.
Android uses its separate pinned C-API distribution.

Runtime loading uses owned trusted paths and compatible sibling libraries,
not an arbitrary working-directory executable.
Native dependency closure and distribution notices remain required.

## llama.cpp

The opt-in adapter directly uses generated upstream C bindings.
Its pinned source is under `modules/core/rust/vendor/llama.cpp`;
see [source provenance](../modules/core/rust/vendor/LLAMA_UPSTREAM.md).

The CPU source build requires CMake and a C++ compiler.
libclang/bindgen are maintainer binding-generation tools, not consumer-time
runtime dependencies.

The adapter owns native model, context, batch and sampler resources.
Container routing does not establish chat-template, tool or media support.
The current text path replays recorded history into a per-turn context;
it does not claim incremental KV reuse across turns.

## Shared behavior and target differences

Both providers expose the Core lifecycle and conversation contracts.
Capabilities and accelerator coverage still differ by runtime, model and target.
Unsupported requests must remain visible rather than silently changing operation.

Logical session isolation, stop/recovery, output delivery, overflow and closure
need tests for each adapter. A passing host executable is not proof of packaged
Flutter delivery or clean-machine runtime dependencies.

## Native packaging

Configure one compatible asset owner for each runtime library when root and
standalone bridges coexist. Asset sharing does not merge handle registries
or loaded model instances across libraries.

Keep source revisions, archive checksums and redistribution notices with the
build configuration. A compiler installation or prefilled local path is not a
consumer runtime dependency contract.

See [Core compatibility](CORE_PARITY.md),
[optional components](OPTIONAL_COMPONENTS.md), and
[platform coverage](PLATFORMS.md).
