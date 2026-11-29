# Omnix Dart API

This package exposes Omnix's Rust host through Flutter Rust Bridge. Its public
imports use `package:omnix/...`.

For a local checkout, set the dependency path to `../omnix/dart-api` relative
to your app. For a Git dependency, set `path: dart-api` in the `git` map.
See the [integration guide](../README.md) for runtime configuration.

For a single module, use its package at `modules/<module>/dart-api/`. For
example, use `modules/omnix_core/dart-api` as the Git dependency path for
`omnix_core`. Module imports such as `package:omnix_core/omnix_core.dart`
stay the same.

Run `dart pub get`, `dart test`, and `flutter_rust_bridge_codegen generate`
from this directory. The [Flutter example](example/README.md) demonstrates
sessions, agents, workflows, and the standalone module APIs.
