# Omnix Dart API

This package exposes Omnix's Rust host through Flutter Rust Bridge. Its public
imports use `package:omnix/...`.

For a local checkout, set the dependency path to `../omnix/dart-api` relative
to your app. For a Git dependency, set `path: dart-api` in the `git` map.
Pin the Git dependency to a release tag or exact revision.

For a single module, use its package at `modules/<module>/dart-api/`. For
example, use `modules/omnix_core/dart-api` as the Git dependency path for
`omnix_core`. Module imports such as `package:omnix_core/omnix_core.dart`
stay the same.

## Start a local conversation

Select the runtime for the target when building your application. For example,
add this to the host's `pubspec.yaml` for LiteRT-LM on Windows:

```yaml
hooks:
  user_defines:
    omnix:
      windows:
        runtimes: [litertlm]
```

Supply an absolute path to a compatible local model as the first argument:

```dart
import 'package:omnix/omnix.dart';

Future<void> main(List<String> arguments) async {
  if (arguments.length != 1) {
    throw ArgumentError('Supply an absolute path to a compatible model.');
  }

  final engine = await OmnixCognitiveEngine.open(runtimes: ['litertlm']);
  try {
    final session = await engine.startSession(modelPath: arguments.single);
    try {
      await for (final delta in session.sendStream('Say hello.')) {
        print(delta);
      }
    } finally {
      await session.close();
    }
  } finally {
    await engine.close();
  }
}
```

The runtime requested in Dart must be included in the native build.
Use trusted model and library files. See the [Flutter example](example/README.md)
for a complete host with sessions, agents, and workflows.

For package tests and bridge regeneration, see [Contributing](../CONTRIBUTING.md).
