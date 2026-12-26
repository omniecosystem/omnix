# Core 0.2.2 for Dart and Flutter

[omnix_core 0.2.2](https://pub.dev/packages/omnix_core/versions/0.2.2) uses
[omnix-core 0.2.1](https://crates.io/crates/omnix-core/0.2.1). If a linked
model moves, select it again at the new location or download a replacement.
Core protects the registration if the original file still exists and has
changed.

## Install

Run `dart pub add omnix_core` or `flutter pub add omnix_core`. Rust callers
can use `cargo add omnix-core@0.2.1`. See the [distribution guide](../../../doc/SDK_DISTRIBUTION.md)
for supported profiles, runtime downloads and offline builds. Model weights
are supplied separately.

## Release evidence

- pub.dev archive SHA-256 `c247380cfbdb01c7f911e3871bba954475fa82fd0921273b97a31a18cf345bfc`
- crates.io archive SHA-256 `13598e5ff33886d012b7ef2d427d35436f62a1cb3c5c405e221d33fbd8f221d7`
- [Native bridges and notices](https://github.com/omniecosystem/omnix/releases/tag/dart-core-v0.2.2)
- [Distribution run 51871128165](https://github.com/omniecosystem/omnix/actions/runs/51871128165) tested the same tree as [the merge commit](https://github.com/omniecosystem/omnix/commit/87b4331add334f6e70566012be2cf2435bda977f).

All four release bridge hashes matched the package manifest.

A Windows x64 Flutter consumer installed Core 0.2.2 and Storage 0.3.0
from pub.dev without Rust on PATH. It re-linked a moved model, streamed
and canceled Gemma 4 E2B replies, then reopened the conversation in a
new process. An Android ARM64 debug APK contained the expected bridges
after stripping. This release check did not run the APK on hardware.
