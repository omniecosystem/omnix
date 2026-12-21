# Storage 0.3.0

## Rust

- [Published crate](https://crates.io/crates/omnix-storage/0.3.0)
- [Source tag](https://github.com/omniecosystem/omnix/tree/storage-v0.3.0) at commit `1a3e986ade4cca9ac39d7e817504a10a5689779e`
- Archive SHA-256 `88db05174392e5e0f8966f271b8dfd2c18548686ecc0370ef0800711ed7817af`

The downloaded registry archive matched the crates.io checksum and recorded the
source commit above. Use `cargo add omnix-storage@0.3.0 --features sqlite` for
the relational API. Rust still requires explicit feature selection.

## Dart and Flutter

- [Published package](https://pub.dev/packages/omnix_storage/versions/0.3.0)
- [Native assets, checksums and notices](https://github.com/omniecosystem/omnix/releases/tag/dart-storage-v0.3.0)
- [Build run](https://github.com/omniecosystem/omnix/actions/runs/50788281832) and [merged distribution changes](https://github.com/omniecosystem/omnix/pull/25)
- pub.dev archive SHA-256 `d484e7cfa37e76c3c8a0692e526f4ade5540615cf62846bfadd3be53cdd0de65`

Run `dart pub add omnix_storage:0.3.0`. At build time the
[build hook](../../../doc/SDK_DISTRIBUTION.md) fetches and verifies the
SQLite bridge for Windows x64 or Android ARM64 (API 31+). Other engines
and adapters require source builds. Android hosts calling `NativeSqlite`
directly must [register the optional Java helper](../../../modules/storage/dart-api/README.md#android-java-and-kotlin-callbacks).

## Verification scope

Both hosted bridges matched the package manifest. A clean Windows Dart
project installed Core 0.2.0 and Storage 0.3.0 from pub.dev without overrides
or Rust on PATH. It canceled a streaming Gemma response, saved a subsequent
reply and recovered it from SQLite in a new process.

A separate Flutter app on physical Android used the staged Dart package
with the hosted SQLite bridge. It wrote a parameterized value and recovered
it after a forced process restart. Both tests used fresh profiles.
