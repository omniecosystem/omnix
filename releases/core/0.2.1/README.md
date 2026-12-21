# Core 0.2.1 for Dart and Flutter

[omnix_core 0.2.1 on pub.dev](https://pub.dev/packages/omnix_core/versions/0.2.1)
adds automatic LiteRT-LM CPU runtime delivery for Android ARM64.
The [public Rust crate](../0.2.0/#rust) remains at 0.2.0.

## Install

Run `flutter pub add omnix_core` in a Flutter app or `dart pub add omnix_core`
in a Dart project. The first supported build downloads and verifies the
native libraries. Supply your own compatible model. On Android, target
ARM64 with minSdk 31 or higher and enable extracted native libraries.
See the [distribution guide](../../../doc/SDK_DISTRIBUTION.md) for the
runtime pin, offline builds and the optional patched prefill extension.

## Release evidence

- pub.dev archive SHA-256 `b3a0deafbe4915044245424c194c66c5506e42f406870b27e6a1ead0602cadd1`
- [Native bridges and notices](https://github.com/omniecosystem/omnix/releases/tag/dart-core-v0.2.1)
- [Distribution run 50795486019](https://github.com/omniecosystem/omnix/actions/runs/50795486019) tested the same tree as [the merge commit](https://github.com/omniecosystem/omnix/commit/ee643b42a1edc9b9ce7fe8b557a92eb569c02744).

All four hosted bridges matched the package manifest. A clean Windows x64
Dart consumer installed Core 0.2.1 and Storage 0.3.0 from pub.dev without
Rust on PATH. It canceled a Gemma 4 E2B stream, generated another reply
and recovered that reply from SQLite in a new process.

An Android ARM64 debug APK built with the staged package contained the
verified default bridge and both CPU libraries. The physical Android API 33
test used the same runtime with the preceding 0.2.0 bridge and candidate
build hook. It covered streaming, cancellation and SQLite recovery after
force-stop. The final 0.2.1 bridge still needs a device run.
