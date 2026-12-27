# Contributing to Omnix

Thank you for helping build Omnix.

Review the [module standard](MODULE_STANDARD.md) and [versioning policy](VERSIONING.md)
when changing a public SDK or adding a provider.

Before opening a change:

1. Keep public contracts independent of Flutter UI and generated bridge types.
2. Add or update tests for observable behavior.
3. Regenerate bridge files after changing Rust APIs.
4. Format and analyze both Dart and Rust code.
5. Keep extraction commits separate from refactoring commits.
6. Explain compatibility, privacy, and resource implications in the change.

Use the [language API layout](doc/ARCHITECTURE.md#language-api-layout) when adding
a binding. Run Dart dependency resolution and `flutter_rust_bridge_codegen
generate` from the package's own `dart-api/` directory. Its
`flutter_rust_bridge.yaml` specifies the Rust crate and generated Dart path.
Run a standalone module's Dart tests from its `dart-api/example/` directory
with `dart test ../test` so the build hooks receive the example's feature
selection.

Run checks from the module you changed. This Core example starts at the repository root.

~~~sh
cd modules/core/dart-api/example
flutter pub get
dart analyze ../lib ../test ../hook
dart test ../test
~~~

Run `flutter_rust_bridge_codegen generate` with version 2.13.0 after changing
bridge declarations. Native tests may require runtime and model paths.
See [integration validation](doc/history/MIGRATION_QUALIFICATION.md) for test scope and
[SDK builds](tool/sdk/README.md#build-the-sdk-artifacts) for packaging.

GitHub Actions runs the native and Dart Quality suite for code changes. Changes
limited to Markdown and the developer website skip that suite. The website
builds through Cloudflare Pages, and the SDK packaging workflow still checks
changes to the SDK tools and examples. Use **Run workflow** in Actions to run
either suite on demand.
