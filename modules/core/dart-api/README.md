# Omnix Core for Dart and Flutter

Stream replies from a language model running on the user's device. Load the
model once, start a conversation and reuse it for follow-up questions. Each
conversation keeps its own context.

## Get started

With Dart 3.12.2 or later, run `flutter pub add omnix_core` in a Flutter app
or `dart pub add omnix_core` in a Windows Dart project.

The first build fetches and verifies prebuilt native libraries for your target.
The default setup uses LiteRT-LM on CPU and requires no Rust installation.
Supply a compatible `.litertlm` model separately. Once the model is on the
device, chat works offline.

### Platform support

All four targets support streaming text, stopping a reply and saving or
restoring conversation history.

| Target | Requirements | LiteRT-LM chat | Model installer | llama.cpp (GGUF) |
| --- | --- | --- | --- | --- |
| Android | ARM64, API 31+, Flutter | Included | Optional | No |
| iOS | ARM64 device or simulator, iOS 13+, Flutter | Included | No | No |
| macOS | Apple silicon, macOS 14+, Flutter | Included | No | No |
| Windows | x64, Dart or Flutter | Included | Optional | Optional |

- **Android**. Install the Android NDK. In `android/app/build.gradle.kts`,
  set `minSdk` to at least 31 and add `packaging.jniLibs.useLegacyPackaging = true`
  inside `android { ... }` so the runtime can load its native libraries.
- **iOS**. Use the higher of iOS 13 and your Flutter SDK's minimum target.
  Check model memory use on a physical iPhone before shipping.
- **macOS**. Set the deployment target to at least 14.0. For sandboxed apps,
  use a model file the app can read after restart.
- **Windows**. Use an x64 build. For a quick test, pass an absolute path
  such as `C:\models\gemma.litertlm` to the example below.

## Stream your first reply

The `ask` function below works on all four platforms. Pass an absolute path
to a trusted model file. In Flutter, call it from your app and append each
chunk to the current reply as it arrives. The `main` function shows how to
consume the same stream in a Windows console.

```dart
import 'dart:io';

import 'package:omnix_core/omnix_core.dart';

Future<void> main(List<String> args) async {
  final path = File(args.single).absolute.path;
  await for (final chunk in ask(path, 'Say hello.')) {
    stdout.write(chunk);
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

To run this as a Windows console app, save it as `bin/chat.dart` and run
`dart run bin/chat.dart "C:\models\gemma.litertlm"` with your model path.
In Flutter, reuse `ask` from your app's own entry point.

### Keep a conversation going

The example releases both handles after one reply. For a chat screen, keep
the model loaded across turns and start a new conversation for each thread.

- **Follow up** with `chat.sendStream(question)` on the same conversation
  after the previous stream finishes. Use `await chat.send(question)` for a
  single complete answer.
- **Stop** an active reply with `await chat.cancelGeneration()`. Wait for
  the stream to finish before sending another message.
- **Resume later** by saving the string from `await chat.exportHistory()`
  in your app's storage. Call `await freshChat.restoreHistory(snapshot)` on
  a new conversation before sending the next question.
- **Release resources** with `await chat.close()` when leaving a thread and
  `await model.close()` when finished with the model. Handle load and stream
  errors even if the user leaves the screen.

## Optional features

Core checks the model header to choose among the runtimes included at build
time. For GGUF on Windows, enable llama.cpp alongside LiteRT-LM in your app's
`pubspec.yaml`. This configuration builds from source and needs Rust, CMake
and a C++ compiler.

```yaml
hooks:
  user_defines:
    omnix_core:
      windows:
        runtimes: [litertlm, llamacpp]
```

To use `OmnixModelInstaller`, set `model_installation: true` under
`hooks.user_defines.omnix_core.android` or `hooks.user_defines.omnix_core.windows`.
Your app decides which models to offer and when to download them.

## Working with a coding agent

The [Omnix Core skill](https://github.com/omniecosystem/omnix/blob/main/modules/core/dart-api/skills/omnix-core-dart/SKILL.md)
covers target setup, model lifetimes and testing. For package versions that
include it, run `dart run skills@ get` in the consuming project and select
`omnix-core-dart`. You can also give your agent the linked guide directly.

## Further reading

- [Flutter example](https://github.com/omniecosystem/omnix/tree/main/modules/core/dart-api/example) with streaming, cancellation and follow-up recall
- [Core API and model installation](https://github.com/omniecosystem/omnix/tree/main/modules/core)
- [Source builds and offline mirrors](https://github.com/omniecosystem/omnix/blob/main/doc/SDK_DISTRIBUTION.md)
- [Runtime notices](https://github.com/omniecosystem/omnix/blob/main/modules/core/THIRD_PARTY_NOTICES.md)
