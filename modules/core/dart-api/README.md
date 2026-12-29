# Omnix Core for Dart and Flutter

Build a local conversation around a model your app supplies. Core reads the
model header, selects a compiled runtime and manages native handles. Your app
controls the UI, model acquisition and where conversation history is stored.
No OmniAsk installation or account is required.

## How the package works

Dart calls the public Omnix Core C ABI through `dart:ffi`. The build hook
selects a library for your target and runtime features. Supported prebuilt
profiles need no Rust installation or manual library paths. Model weights
are separate and remain under your app's control.

## Flutter on Apple Silicon

Run `flutter pub add omnix_core` and use the text conversation API below.
The default ARM64 Flutter build retrieves the verified Core library and LiteRT-LM
CPU runtime. Supply a trusted local model and a writable cache directory.
Use macOS 14+ or an ARM64 iOS target with deployment target 13.0 or higher
(and the minimum required by your Flutter SDK). Test on a physical iPhone
before shipping. The simulator cannot establish a phone's memory budget.

The Apple profile supports CPU text chat. Leave installation, embeddings,
custom backend selection and llama.cpp disabled. The build hook requires
a prebuilt Core library. For offline builds, the native mirror must include
the Core library and the matching `litertlm-macos_arm64.tar.gz`,
`litertlm-ios_arm64.tar.gz` or `litertlm-ios_sim_arm64.tar.gz` archive.

## Start on Windows x64

Use Dart 3.12.2 or later. For a published release, run `dart pub add omnix_core`
or `flutter pub add omnix_core`. The first build of the default LiteRT-LM CPU
profile fetches the matching prebuilt Core library and verifies the pinned Windows
runtime archive (about 98 MB). The app supplies a trusted model file.
Once installed, chat works offline.

For a source checkout or an unpublished candidate, follow the
[distribution guide](https://github.com/omniecosystem/omnix/blob/main/doc/SDK_DISTRIBUTION.md).
Source builds require the Rust toolchain. When migrating from 0.1.0, existing
explicit runtime selections still apply. Omitting the selection now chooses
LiteRT-LM. To keep compiling locally set `bridge: source` under
`hooks.user_defines.omnix_core`.

Save this example as `bin/chat.dart` and run
`dart run bin/chat.dart "C:\models\gemma.litertlm"`.

```dart
import 'dart:io';
import 'package:omnix_core/omnix_core.dart';

Future<void> main(List<String> args) async {
  if (args.length != 1) throw ArgumentError('Supply a .litertlm model path.');
  await for (final token in ask(File(args.single).absolute.path, 'Say hello.')) {
    stdout.write(token);
  }
  stdout.writeln();
}

Stream<String> ask(String modelPath, String question) async* {
  final model = await OmnixCore().loadModel(modelPath: modelPath);
  try {
    final chat = await model.startConversation();
    try {
      yield* chat.sendStream(question);
    } finally {
      await chat.close();
    }
  } finally {
    await model.close();
  }
}
```

For follow-up questions keep the same conversation open. Call
`cancelGeneration()` to stop a reply. Handle load and stream errors in your
UI and close both handles when finished. Use `exportHistory()` to capture a
snapshot for storage by your app.

## Runtime choices

- **Windows x64** supports LiteRT-LM and optional llama.cpp CPU text inference.
  For GGUF use `runtimes: [llamacpp]` or select both engines. Install CMake
  and a C++ compiler for the llama.cpp build. An incompatible file or missing
  engine produces an error.
- **Android ARM64** requires API 31+, the Android NDK and extracted native
  libraries. In your app's `android/app/build.gradle.kts`, set
  `packaging.jniLibs.useLegacyPackaging = true` inside `android { ... }`.
  The first CPU build downloads the [pinned Flutter Edge AI runtime](https://github.com/DenisovAV/flutter_edge_ai/releases/tag/native-v0.18.0-h)
  (about 21 MB). Core verifies the archive and packages only LiteRT-LM and
  its Gemma constraint provider. Supply your own model. An explicit
  `litertlm_android_archive` still overrides the download. GPU builds need
  a separately qualified local archive.
- Other platforms are outside this release. Optional features depend on
  the model and native runtime.

See the [module guide](https://github.com/omniecosystem/omnix/tree/main/modules/core)
and [runtime notices](https://github.com/omniecosystem/omnix/blob/main/modules/core/THIRD_PARTY_NOTICES.md).
