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
cache directory and disable images and audio. Use the same conversation,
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
