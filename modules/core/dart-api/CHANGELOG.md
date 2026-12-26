## 0.3.0

- Run local LiteRT-LM CPU text conversations on Apple Silicon with macOS 14 or later and on ARM64 iOS targets. Apple builds require the prebuilt Flutter profile.
- Select separate verified iOS device and simulator binaries automatically. Physical iPhone inference is pending hardware validation.
- Keep model installation and alternative runtimes on their existing supported platforms.

## 0.2.2

- Re-import an external model from its new location when the original
  file is missing. You can also download a replacement. If the original
  file still exists but has changed, its registration stays protected.
- Update the native bridges to omnix-core 0.2.1.

## 0.2.1

- Fetch and verify the Android ARM64 LiteRT-LM CPU runtime during the build.
  Existing local archive settings take precedence. The public Rust dependency
  remains at 0.2.0.

## 0.2.0

- Support standalone Dart and Flutter with a shared native loader.
- Select LiteRT-LM CPU when no runtime is configured. Existing explicit runtime selections still apply.
- Use verified native assets for matching release profiles. Set `bridge: source` to compile a custom bridge.
- Check model headers and requested input types in Rust before dispatch. Shared engines remain opt-in.

## 0.1.0

- Load local LiteRT-LM models or opt into GGUF text inference with llama.cpp.
- Start conversations, stream replies, cancel generation and export history.
- Support Windows x64 and an Android arm64 LiteRT-LM configuration requiring a separate runtime archive.
