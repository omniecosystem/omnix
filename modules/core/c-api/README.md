# Omnix Core C API

This source-based preview exposes the independent Rust Core crate to C and C++
hosts. Build it with Cargo. The build has no Flutter, Dart or FRB dependency.

```sh
cargo build --locked --release --manifest-path modules/core/c-api/Cargo.toml
```

On Windows x64, link the generated `omnix_core_c.dll.lib` import library and
include [omnix_core.h](include/omnix_core.h). Deploy `omnix_core_c.dll` and the
[pinned CPU runtime DLLs](../rust/build_support/litertlm_windows_cpu.txt)
from the same Cargo profile directory beside the host executable. Cargo verifies
the runtime archive during the build. Supply an absolute path to a trusted,
compatible `.litertlm` model at runtime. No model file is bundled.

## Selecting a runtime

The default build includes LiteRT-LM. For Windows x64, add `--features llamacpp`
to include the GGUF v3 text provider as well. Use `--no-default-features --features llamacpp`
for a GGUF-only build. The latter needs no LiteRT-LM DLLs.

`omnix_model_open` uses the same Rust loader as the Dart SDK. It reads the
container header even when a file has been renamed. A missing provider,
unsupported input or invalid container fails at open. For GGUF pass a null
cache directory and disable images and audio. On Windows, LiteRT-LM skips
caching when the directory is null. Pass an existing writable directory to
reuse optimized files on subsequent loads. Use the same conversation,
streaming and cancellation functions with either provider.

Open a model once, then open a conversation for each session. Pass the text,
JPEG/PNG and PCM WAV parts in prompt order after enabling the corresponding
encoders on the model. Follow up on the same conversation handle to retain
context. Use a new cancellation handle for each send. Run model opening,
conversation opening and sending off the UI thread. The send drains native work
before returning. Close the conversation and free the cancellation handle only
after the send returns, then close the model when it is no longer needed.

Use `omnix_conversation_open_with_sampling` to pass explicit temperature,
Top K, Top P, and seed. Hosts can keep the original open function for
provider-defined defaults.

Windows x64 CPU is the first exercised C host configuration. The ABI is a
preview and currently covers streamed conversation turns. Apple packaging
remains to be qualified.

For document-aware Agent turns, use the [Agent C API](../../agent/c-api/README.md).
Existing hosts that need the previous Core export can rebuild with
`--features legacy-knowledge-agent` and compile with
`OMNIX_CORE_ENABLE_LEGACY_KNOWLEDGE_AGENT` defined. New Core builds use the
inference API by default.

## Optional model installation

Enable Cargo feature `model-installation` and define
`OMNIX_CORE_ENABLE_MODEL_INSTALLATION` before including the header.
These blocking calls belong on a worker thread. Use a private absolute root,
and supply a trusted model specification such as the following test fixture.

```json
{"filename":"probe.gguf","bytes":8,"role":"chat","sha256":"527ee9a8eac07fc69af277c264ea5bf5c0f037c442b5c3336c18aa10d2096bd6"}
```

The fixture contains only a header. A successful integrity check does not
establish inference compatibility. Get the digest and size for a real model
from a trusted manifest.

- `omnix_install_model` copies an absolute local path or downloads from HTTPS
  when explicitly requested. The optional bearer token is for downloads only.
  Use a fresh cancellation handle per operation. Progress is borrowed for
  the duration of each synchronous callback. Verified reuse may skip progress.
- `omnix_list_models` returns the installed records as JSON.
- `omnix_remove_model` removes the managed copy or unregisters an adopted
  external file. Release all handles to the model first.

Release output strings with `omnix_string_free`. The caller owns the store
and coordinates access. No generation call initiates a download.

Call `omnix_validate_installation` to check the absolute root and model
specification before starting a worker. File integrity is checked during
installation.

Use `omnix_adopt_model` to register an immutable file in place. The host
retains ownership. To schedule a transfer with the OS, call
`omnix_reserve_transfer`, write only to the returned staging path and close
the writer. After a restart, recover reservations with
`omnix_pending_transfers` and the same scheduler label. Call
`omnix_complete_transfer` with the reservation ID to verify and activate.
For the complete installed record as JSON instead of just the path, use
`omnix_complete_transfer_record` in its place. Free either result with
`omnix_string_free`. An incomplete file stays pending. Labels filter listings within a trusted
store. Keep separate trust domains in separate roots.

## Optional embeddings

Enable Cargo feature `litertlm-embedding-engine` and define
`OMNIX_CORE_ENABLE_EMBEDDINGS`. On Windows x64 stage the pinned v0.18
`litert-lm.dll` beside Core in addition to the chat runtime. See the
[SDK bundle recipe](../dart-api/tool/src/embedding_engine_bundle.dart).

1. Open a trusted EmbeddingGemma 2 file with `omnix_encoder_open`.
   Use the mode matching the bundle. Use a worker for all blocking calls.
2. Read the profile ID and vector dimension with `omnix_encoder_profile`.
   Persist the ID alongside your index. Only compare compatible profiles.
3. Allocate a buffer of that many floats. Pass ordered parts for one item
   to `omnix_encoder_embed`. Use the document task for stored items and the
   query task for retrieval. Copy results before reusing the buffer.
4. Free the profile ID and close the encoder with `omnix_encoder_close`.

## Errors

For a failed operation, call `omnix_error_code(error)` on the original
non-null error pointer before releasing it with `omnix_string_free`.
The category remains valid across other calls until release. Use the text
for diagnostics. Individual installer and runtime failures currently share
the backend failure category. Stream cancellation has its own return status.

## Sharing loaded models

Use `omnix_model_open` for an independent load. To share compatible loads
within one process, create an `omnix_model_pool_new` pool per host or profile.
Call `omnix_model_pool_open` for each client. Rust matches the model artifact,
runtime and engine settings. Conversations keep their own history and hold
the engine alive even after you close the original model handles.

`omnix_model_pool_count` counts live engines. Release each conversation and
model handle once. Call `omnix_model_pool_close` after the last pool operation.
The pool does not coordinate separate processes or browsers.

## Between turns

Use `omnix_conversation_export` to obtain owned JSON and release it with
`omnix_string_free`. To resume, open a fresh conversation with the original
system prompt and call `omnix_conversation_restore` with thinking set to -1.
The host decides where to persist the snapshot. Only restore trusted input.

| Format | Purpose | Limit |
| --- | --- | --- |
| v1 | Validated pairs of user and assistant text | 2 MiB encoded |
| v2 | Runtime checkpoint for media, requiring a compatible provider | 20 MiB encoded |
| v3 | Import a portable transcript using the current thinking setting | 20 MiB encoded |

Change the output limit and sampler with `omnix_conversation_reconfigure`.
Use `omnix_conversation_set_thinking` only on providers supporting the transition.
Check each return value and release any error string.

For separate text, reasoning and progress channels, use
`omnix_conversation_send_events_on_caller`. Only append text events to the
answer. A provider may emit text alone. All three event kinds follow the
same callback lifetime and stop rules.

## Testing direct Dart FFI

Read the selected provider with `omnix_model_provider_id` and release the
string with `omnix_string_free`. The original `omnix_conversation_send` may
invoke callbacks from runtime threads. For a thread-bound callback such as
Dart's `NativeCallable.isolateLocal`, use `omnix_conversation_send_on_caller`
on a worker isolate. Copy borrowed text before returning. Returning false
requests cancellation. Another isolate may call `omnix_cancel` while the
send blocks. Keep the token alive until the send returns.

Run the contributor probe from `tests/dart` with absolute paths. Use the
dual-provider build above for both commands. Place runtime DLLs beside it.

```sh
dart pub get
# Requires the installation feature. Uses a temporary store.
dart run bin/install.dart <library>
# Optional live download of a pinned GGUF vocabulary fixture.
dart run bin/install.dart <library> --network
# Requires the embedding engine feature and text weights.
dart run bin/embedding.dart <library> <embeddinggemma-2-model>
# Requires both providers. Replays a completed exchange using a new engine.
dart run bin/handoff.dart <library> <gguf-model> <litertlm-model> <cache-directory>
dart run bin/pool.dart <library> <gguf-model>
dart run bin/pool.dart <library> <litertlm-model> <cache-directory>
dart run bin/probe.dart <library> <gguf-model> llamacpp-cpu
dart run bin/probe.dart <library> <litertlm-model> litertlm-cpu <cache-directory>
```

After a header change, run `dart run tool/ffigen.dart` with libclang available
and review the generated diff. Set `LIBCLANG_DLL` and `CLANG_INCLUDE` if
discovery requires explicit paths.
