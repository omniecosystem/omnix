# Contributing to Omnix

Thank you for helping build Omnix.

## Find the smallest relevant check

Run commands from the repository root unless a directory is specified.
Use the toolchain file alongside the crate you change. When working from
the repository root, use `cargo +<toolchain>` to select that pin explicitly.

| Change | Start here |
| --- | --- |
| Rust composition | `cargo test --manifest-path rust/Cargo.toml --lib`. Add the features exercised by the change. |
| Core provider | From `modules/omnix_core/rust/backend`, run `cargo test --locked --features litertlm --lib` or select `llamacpp` when changing that provider. |
| Workflow engine | `cargo test --locked --manifest-path modules/omnix_workflow/rust/backend/Cargo.toml` exercises recovery with no model. |
| Agent, Knowledge, Storage, or Nexus | Open the module README. Run its backend tests from `modules/<module>/rust/backend` with the feature you changed. |
| C or Kotlin API | Build the adapter and use a sample from [examples/](examples/) or that adapter’s own example. Run the [SDK packaging checks](tool/sdk/README.md#build-the-sdk-artifacts) for binary changes. |
| Dart API | Run the package-local checks below. Regenerate bridge bindings when transport declarations change. |
| Developer website | In `website/`, run `pnpm lint`, `pnpm typecheck`, and `pnpm build`. |

## Before opening a change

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

To check the aggregate Dart package from the repository root:

```sh
cd dart-api
dart pub get
dart analyze lib test hook
dart test
```

Run `flutter_rust_bridge_codegen generate` with version 2.13.0 after changing
bridge declarations. Native tests may require runtime and model paths.
See [integration validation](doc/MIGRATION_QUALIFICATION.md) for test scope and
[SDK builds](tool/sdk/README.md#build-the-sdk-artifacts) for packaging.

GitHub Actions runs the native and Dart Quality suite for code changes. Changes
limited to Markdown and the developer website skip that suite. The website
builds through Cloudflare Pages, and the SDK packaging workflow still checks
changes to the SDK tools and examples. Use **Run workflow** in Actions to run
either suite on demand.
