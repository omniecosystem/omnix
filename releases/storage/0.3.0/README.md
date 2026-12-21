# Storage 0.3.0

## Rust

- [Published crate](https://crates.io/crates/omnix-storage/0.3.0)
- [Source tag](https://github.com/omniecosystem/omnix/tree/storage-v0.3.0) at commit `1a3e986ade4cca9ac39d7e817504a10a5689779e`
- Archive SHA-256 `88db05174392e5e0f8966f271b8dfd2c18548686ecc0370ef0800711ed7817af`

The downloaded registry archive matched the crates.io checksum and recorded the
source commit above. Use `cargo add omnix-storage@0.3.0 --features sqlite` for
the relational API. Rust still requires explicit feature selection.

## Dart and Flutter

Publication is pending. The [distribution workflow](../../../doc/SDK_DISTRIBUTION.md)
builds the SQLite profile from the pinned registry crate for Windows x64
and Android ARM64 (API 31+). Other engines and adapters require source builds.
Android hosts calling `NativeSqlite` directly must [register the optional
Java helper](../../../modules/storage/dart-api/README.md#android-java-and-kotlin-callbacks).

## Verification scope

Before publication, a standalone Windows Dart app used locally staged
SQLite with published Core 0.2.0 and recovered a Gemma reply in a new
process. A separate Flutter app on physical Android wrote a parameterized
value and recovered it after a forced process restart. Neither test used
an existing OmniAsk profile. Hosted Dart delivery requires separate verification.
