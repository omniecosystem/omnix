---
name: omnix-storage-dart
description: Integrate omnix_storage into Dart or Flutter apps. Use for SQLite schemas, parameterized queries, backups, graph or snapshot adapters, local Qdrant Edge similarity search and native asset configuration.
---

# Integrate Omnix Storage

## Choose the smallest configuration

Check the app's SDK constraint, resolved package version in `pubspec.lock`,
target architecture and existing hook settings. Read the matching package
README via `.dart_tool/package_config.json`. Use `flutter pub add omnix_storage`
or `dart pub add omnix_storage` if missing.

- Start with default SQLite for application tables. The app owns schema
  versions, paths, backups and migrations. Use `package:omnix_storage/omnix_storage.dart`.
- Add `engines: [sqlite, qdrant]` under `hooks.user_defines.omnix_storage`
  in the app's pubspec for vector search. Select `[qdrant]` for vectors alone
  and remove SQLite adapter flags in that case. Rebuild after changing engines.
- Check the release matrix before diagnosing a native build. Version 0.5.0
  supports Windows x64, Android ARM64 API 31+, Apple silicon macOS and
  ARM64 iOS device or simulator. Use the published prebuilt libraries.
  Check asset access and checksums before proposing toolchain changes.

## Preserve application data

- Resolve existing app-private paths before creating storage. Preserve paths
  across upgrades. Keep fixture data separate. SQLite files are unencrypted.
- Reuse an `OmnixSqliteDatabase` per database owner. Keep SQL app-controlled,
  bind values through `parameters` and group related writes with `batch`.
  Paginate queries. Await writes and handle failures before reporting success.
- Before migration, use `backup` to a fresh destination. Test a restored copy.
  Never delete or recreate a user database to recover from an open error.
- For graph operations import `package:omnix_storage/graph.dart` and use the
  existing connection. For versioned conversation snapshots import
  `package:omnix_storage/snapshots.dart` and reserve a dedicated file.
- Close all handles during teardown. Keep database contents out of logs.

## Use vector search

Provide embeddings from the app. Use a dedicated directory per profile.
Record the model and preprocessing version in the profile ID. Keep dimension
fixed and reject nonfinite or all-zero vectors. Use nonnegative `BigInt`
point IDs through 2^63 - 1. Rebuild into a new directory for a new profile.

Await `upsert` before acknowledging an indexed point. SQLite and Qdrant writes
are separate operations. Make retries idempotent. Flush before relying on
durability or close the store. Test filters with a closer excluded point.

## Verify

Run the app's analyzer and tests. In a temporary profile, write, close,
reopen and query. Exercise failed-batch rollback or incompatible vector
profiles as applicable. Report which target and engines ran with real native
libraries and which paths were only mocked.
