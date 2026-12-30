---
name: omnix-core-dart
description: Integrate omnix_core in Dart or Flutter. Use for loading local models, streaming or stopping replies, restoring conversations, selecting LiteRT-LM or llama.cpp, and diagnosing native asset builds on Android, iOS, macOS or Windows.
---

# Integrate Omnix Core

## Check the consumer

Inspect the SDK constraint, resolved `omnix_core` version in `pubspec.lock`,
hook settings and target architectures. Follow the README for that version
via `.dart_tool/package_config.json` or the package's version page on pub.dev.
Use `flutter pub add omnix_core` for Flutter or `dart pub add omnix_core`
for a Windows console project if missing. Import the public
`package:omnix_core/omnix_core.dart` library.

## Select a build

- Start with the default prebuilt CPU profile. The build fetches libraries.
  The app supplies a trusted local `.litertlm` file by absolute path. If
  setting `cacheDirectory`, create a writable app-owned directory first.
- Check Android ARM64 API 31+, NDK and native library extraction. For Apple
  Flutter apps use ARM64, macOS 14+ or iOS 13+ and respect higher Flutter
  minimums. Keep Apple builds on the default text profile.
- Scope optional `model_installation` to Android or Windows x64 under
  `hooks.user_defines.omnix_core`. For GGUF add `llamacpp` to
  `windows.runtimes` and check the source toolchain.
- Distinguish hook failures from file access, format or memory errors.
  Check the model header and bundled engines before changing settings.
  Avoid hardcoded library overrides and edits to the package cache.

## Manage conversations

- Call `OmnixCore().loadModel` outside widget builds. Reuse the model and
  start one conversation per thread. Serialize turns within a conversation.
- Forward `sendStream` chunks to the UI. Route Stop to `cancelGeneration()`
  and await stream completion. Handle errors and late updates after disposal.
  Close conversations and then the model during cleanup.
- Save `exportHistory()` in app storage after a completed turn. Restore with
  `restoreHistory(snapshot)` on a fresh conversation with the matching model.
  Keep model files and private snapshots out of Git and diagnostic logs.

## Verify

Run the app's analyzer and tests. Cover load errors, streaming, cancellation
and disposal. With a trusted model, ask a follow-up after stopping a reply,
then restart and verify restoration. Report the target, model, SDK version
and which checks used real inference.
