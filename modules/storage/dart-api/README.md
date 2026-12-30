# Omnix Storage for Dart and Flutter

Save structured data in SQLite and search vectors locally with Qdrant Edge.
Use either engine on its own or bundle both. Your app controls where data
lives and when to migrate it. Storage runs without a model or server.

## Get started

With Dart 3.12.2 or later, run `flutter pub add omnix_storage` in a Flutter
app or `dart pub add omnix_storage` in a Dart project.

SQLite is included by default. On the first build, the package downloads,
verifies and caches the prebuilt libraries for your target. You can run the
app offline without installing Rust or managing library paths.

| Target | Architecture | SQLite | Qdrant Edge |
| --- | --- | --- | --- |
| Android 12+ (API 31+) | ARM64 | Default | Optional |
| iOS | ARM64 device or simulator | Default | Optional |
| macOS | Apple silicon | Default | Optional |
| Windows | x64 | Default | Optional |

These are native targets. There is no browser backend.

## Save and read a note

Pass `saveNote` the absolute path of a database file in a writable app
directory. It creates the table if needed, saves one note and returns the
number of notes. Calling it twice on a new database returns 1, then 2.

```dart
import 'package:omnix_storage/omnix_storage.dart';

Future<int> saveNote(String databasePath, String text) async {
  final db = OmnixSqliteDatabase(path: databasePath);
  try {
    await db.batch([
      const OmnixSqliteStatement(
        'CREATE TABLE IF NOT EXISTS notes(body TEXT NOT NULL)',
      ),
      OmnixSqliteStatement(
        'INSERT INTO notes (body) VALUES (?)',
        parameters: [text],
      ),
    ]);
    final result = await db.query('SELECT count(*) FROM notes');
    return result.rows.single.single as int;
  } finally {
    await db.close();
  }
}
```

A batch commits together or rolls back on failure. Keep SQL in application
code and bind user input as parameters. For frequent writes, reuse one
connection and close it when the owner shuts down. SQLite files are
unencrypted. Back up the database before changing its schema.

## Add vector search

To keep SQLite and add Qdrant Edge, put this in the app's `pubspec.yaml`
and rebuild. For vector search alone, use `engines: [qdrant]`.

```yaml
hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite, qdrant]
```

Use a separate directory for each vector profile. This example stores one
point and finds its nearest match using sample numbers. In an app, supply
vectors from the same embedding model and preprocessing pipeline.

```dart
import 'package:omnix_storage/omnix_storage.dart';

Future<BigInt> findNote(String directory) async {
  final store = OmnixVectorStore(
    path: directory,
    profile: OmnixVectorProfile(id: 'notes-demo-v1', dimension: 3),
  );
  try {
    await store.upsert(id: BigInt.one, embedding: [0.8, 0.6, 0]);
    final hits = await store.searchSimilar(
      queryEmbedding: [1, 0, 0],
      topK: 1,
    );
    return hits.single.id;
  } finally {
    await store.close();
  }
}
```

Use a fresh directory for the example. It returns point ID 1. Reopening a
store requires the same profile ID and dimension. Call `await store.flush()`
to persist changes while keeping the store open. Closing also flushes.

## Optional SQLite adapters

Both adapters ship with SQLite. Existing `adapters` settings remain valid.

- **Graph**. Import `package:omnix_storage/graph.dart` and create
  `OmnixGraph(db, namespace: 'notes')` on your existing connection to project
  relationships and query neighborhoods. Your app still owns the connection.
- **Conversation snapshots**. Import `package:omnix_storage/snapshots.dart`
  and give `OmnixConversationSnapshotStore` its own database file. Use the
  regular SQLite API for tables in your app's existing schema.

## Upgrading from 0.4

Keep your existing database paths and remove the old `bridge` hook option.
If you use Android Java callbacks or the former Gradle subproject, integrate
the [separate Android adapter](https://github.com/omniecosystem/omnix/tree/main/modules/storage/android)
before upgrading. Dart-only apps need no Android adapter.

## Further reading

- [Flutter persistence demo](https://github.com/omniecosystem/omnix/tree/main/modules/storage/dart-api/example)
- [Storage APIs, backup and migration](https://github.com/omniecosystem/omnix/tree/main/modules/storage)
- [Integration skill for coding agents](https://github.com/omniecosystem/omnix/blob/main/modules/storage/dart-api/skills/omnix-storage-dart/SKILL.md).
  For versions that include the skill, run `dart run skills@ get` in the
  consuming project or give your agent the linked guide directly.

For offline builds, set `native_dir` to the directory containing the matching
release assets and set `offline: true` alongside `engines`. Missing or
damaged libraries fail the build.

Building from a repository checkout? Follow the [contributor setup](https://github.com/omniecosystem/omnix/tree/main/modules/storage#dart-contributor-setup) for local native inputs.
