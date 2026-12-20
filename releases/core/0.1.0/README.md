# Omnix Core 0.1.0

[Source tag](https://github.com/omniecosystem/omnix/tree/core-v0.1.0) · Commit `b1a9aeacb1777d7d8fdd14852eb2e42c48f77b18`

## Registry archives

| Package | SHA-256 |
| --- | --- |
| [omnix-core on crates.io](https://crates.io/crates/omnix-core/0.1.0) | `1875c5ce82a2c257394f126bfa6408689169011d2719372edd85d25e6d6a6eeb` |
| [omnix_core on pub.dev](https://pub.dev/packages/omnix_core/versions/0.1.0) | `fc72b281c64183c22844933a1c7ac3bb97dd9bdc3a1c43e16e9fcbf250751df5` |

The Flutter bridge pins `omnix-core = "=0.1.0"`. Follow the
[Rust guide](../../../modules/core/rust/README.md) or
[Flutter guide](../../../modules/core/dart-api/README.md) to select a runtime.
Model weights are supplied separately.

## Windows verification

Independent consumers used the published Rust crate with LiteRT-LM and a local
Gemma 4 E2B model. The Rust example completed two turns. The Windows Flutter
app streamed a response, stopped a second turn and recalled a detail from
the first turn. Both used the pinned Windows CPU runtime archive from local disk.

For a standalone Windows `dart run` test, the generated bridge DLL may need
the application's `.dart_tool/lib` directory on the process search path.
Flutter desktop bundles the native libraries with the app.
