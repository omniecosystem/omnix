# Omnix Core 0.2.0

[Source tag](https://github.com/omniecosystem/omnix/tree/core-v0.2.0) · commit `936aec7d300ee784e8e66b095058e2b6af9f6a07`

## Rust

[omnix-core on crates.io](https://crates.io/crates/omnix-core/0.2.0)
SHA-256 `71089266c2cb9c477e4f873d253b621861979b197c77e2a04f13c3ccd9d81453`

The downloaded registry archive matches the registry checksum and records
the source commit above. Use `cargo add omnix-core@0.2.0 --features litertlm`
to enable the LiteRT-LM adapter. The [Rust guide](../../../modules/core/rust/README.md)
covers loading a local model and selecting other features.

## Dart and Flutter

The Dart release is pending. The [distribution pipeline](../../../doc/SDK_DISTRIBUTION.md)
builds from the pinned registry crate in an isolated Cargo workspace.
The Android CPU runtime is a separate input while its redistribution
notices are under review.

## Verification scope

The pre-release source passed a local Gemma 4 E2B exercise with Dart on
Windows x64 and Flutter on physical Android ARM64. Two handles shared one
engine. After stream cancellation a new conversation answered a question.
A new process read the saved answer from SQLite. These tests used isolated
consumers and locally staged binaries. Hosted package verification and
store upgrades are separate tests.
