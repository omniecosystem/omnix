# Omnix Core for Dart and Flutter

Build a local conversation around a model your app supplies. Core reads the
model header, selects a compiled runtime and manages native handles. Your app
controls the UI, model acquisition and where conversation history is stored.
No OmniAsk installation or account is required.

## Start on Windows x64

Use Dart 3.12.2 or later. For a published release, run `dart pub add omnix_core`
or `flutter pub add omnix_core`. The first build of the default LiteRT-LM CPU
profile fetches the matching prebuilt bridge and verifies the pinned Windows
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
- **Android arm64** requires API 31+, the Android NDK, extracted native
  libraries and the [pinned CPU archive](https://github.com/omniecosystem/omnix/blob/main/tool/LITERTLM_ANDROID_BUILD.md).
  Select `runtimes: [litertlm]`, set `embeddings: false` and supply
  `litertlm_android_archive` under `hooks.user_defines.omnix_core`.
  The archive is a separate build input.
- Other platforms are outside this release. Optional features depend on
  the model and native runtime.

See the [module guide](https://github.com/omniecosystem/omnix/tree/main/modules/core)
and [runtime notices](https://github.com/omniecosystem/omnix/blob/main/modules/core/THIRD_PARTY_NOTICES.md).
