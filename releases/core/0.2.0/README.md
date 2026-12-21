# Omnix Core 0.2.0

[Source tag](https://github.com/omniecosystem/omnix/tree/core-v0.2.0) at commit `936aec7d300ee784e8e66b095058e2b6af9f6a07`

## Rust

[omnix-core on crates.io](https://crates.io/crates/omnix-core/0.2.0)
SHA-256 `71089266c2cb9c477e4f873d253b621861979b197c77e2a04f13c3ccd9d81453`

The downloaded registry archive matches the registry checksum and records
the source commit above. Use `cargo add omnix-core@0.2.0 --features litertlm`
to enable the LiteRT-LM adapter. The [Rust guide](../../../modules/core/rust/README.md)
covers loading a local model and selecting other features.

## Dart and Flutter

[omnix_core on pub.dev](https://pub.dev/packages/omnix_core/versions/0.2.0)
SHA-256 `3cae88b9383afc3c7760b3b85b499ef91781878048a17b0f43d8f547fa306dea`

[Native bridges and notices](https://github.com/omniecosystem/omnix/releases/tag/dart-core-v0.2.0)
come from [distribution run 50742390343](https://github.com/omniecosystem/omnix/actions/runs/50742390343).
Its tested tree matches distribution commit `3efd4833e3e674af766893e56c851a723bfb83b9`.
All four hosted bridge digests match the manifest in the Dart package.
The [distribution guide](../../../doc/SDK_DISTRIBUTION.md) explains the
separate Android runtime requirement.

## Verification scope

On Windows x64 a standalone Dart project installed the public package with
no hook configuration and no Rust on PATH. The first run used the cached
release bridge and fetched the pinned runtime. A local Gemma 4 E2B model
streamed the answer to a text question. A separate test fetched the hosted
bridge with a local runtime archive, canceled one stream, completed another
and read the saved answer in a new process using a staged Storage package.

The pre-release source passed a local Gemma 4 E2B exercise with Dart on
Windows x64 and Flutter on physical Android ARM64. Two handles shared one
engine. After stream cancellation a new conversation answered a question.
A new process read the saved answer from SQLite. These tests used isolated
consumers and locally staged binaries.
The published Android package and store upgrades still need separate tests.
