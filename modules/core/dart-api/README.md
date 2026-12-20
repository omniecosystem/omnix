# Omnix Core for Dart and Flutter

Build a local conversation around a model your app supplies. Core reads the
model header, selects a compiled runtime and manages native handles. Your app
controls the UI, model acquisition and where conversation history is stored.
No OmniAsk installation or account is required.

The published 0.1.0 package builds from source. The forthcoming prebuilt
packages support standalone Dart on Windows x64. See the
[distribution guide](https://github.com/omniecosystem/omnix/blob/main/doc/SDK_DISTRIBUTION.md)
for build modes and runtime requirements.

## Windows x64 prebuilt candidate

In a Dart 3.12.2+ project add the extracted candidate with
`dart pub add omnix_core --path path/to/omnix_core`. Use `flutter pub add`
for a Flutter app. For unpublished candidates point `hooks.user_defines.omnix_core.native_dir`
at the extracted assets folder. For hosted releases the package manifest
selects the matching bridge automatically. The first build downloads and verifies
the separate Windows runtime archive (about 98 MB). Supply your own compatible
model. For a CLI, save the conversation example below in `bin/chat.dart`
and run `dart run bin/chat.dart "C:\models\gemma.litertlm"`.

## Published 0.1.0 on Windows x64

Use Flutter 3.44.6 or later with Dart 3.12.2 or later, Rust 1.93.1 via rustup,
and the Visual Studio C++ desktop tools. Add these entries to the application
pubspec and run `flutter pub get`.

```yaml
dependencies:
  omnix_core: 0.1.0

hooks:
  user_defines:
    omnix_core:
      runtimes: [litertlm]
```

The build downloads and verifies the pinned Windows CPU runtime. Supply an
absolute path to a trusted, compatible LiteRT-LM model. Weights are separate.
Once the model and runtime are installed, a text conversation works offline.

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
- **Android arm64** requires API 31+, the Android NDK, extracted native
  libraries and the [pinned CPU archive](https://github.com/omniecosystem/omnix/blob/main/tool/LITERTLM_ANDROID_BUILD.md).
  Select `runtimes: [litertlm]`, set `embeddings: false` and supply
  `litertlm_android_archive` under `hooks.user_defines.omnix_core`.
  The archive is a separate build input.
- Other platforms are outside this release. Optional features depend on
  the model and native runtime.

See the [module guide](https://github.com/omniecosystem/omnix/tree/main/modules/core)
and [runtime notices](https://github.com/omniecosystem/omnix/blob/main/modules/core/THIRD_PARTY_NOTICES.md).
