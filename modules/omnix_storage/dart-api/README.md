# Omnix Storage

Store application data in SQLite from Flutter. Your app chooses the database path, owns the schema and decides when to migrate it. No model or inference runtime is required.

The native bridge uses Rust 1.98.1. This release requires the matching omnix-storage crate on crates.io.

## Save an answer

Select only SQLite in your application manifest.

~~~yaml
dependencies:
  omnix_storage: 0.2.0

hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite]
~~~

Pass a writable database path inside your app's data directory. The example binds text as a parameter and returns the number of saved answers.

~~~dart
import 'package:omnix_storage/omnix_storage.dart';

Future<int> saveAnswer(String databasePath, String answer) async {
  final db = OmnixSqliteDatabase(path: databasePath);
  try {
    await db.batch([
      const OmnixSqliteStatement(
        'CREATE TABLE IF NOT EXISTS answers(body TEXT NOT NULL)',
      ),
      OmnixSqliteStatement(
        'INSERT INTO answers (body) VALUES (?)',
        parameters: [answer],
      ),
    ]);
    final result = await db.query('SELECT count(*) FROM answers');
    return result.rows.single.single as int;
  } finally {
    await db.close();
  }
}
~~~

For a busy app, reuse one connection and close it when the owner shuts down. Keep SQL under application control. Bind user and model text as parameters. Handle storage errors before showing a successful save.

This example uses an unencrypted database. Browser storage is outside its scope. The release check requires a clean registry install.

## Choosing an engine

Use `engines: [sqlite]` for relational data such as conversations. Use `engines: [qdrant]` for Qdrant Edge vector persistence, or `engines: [sqlite, qdrant]` for both. The host supplies vectors. Storage needs no embedding model. Knowledge handles indexing, retrieval policy and source attribution when you need those capabilities.

The Android package includes the SQLite Java entry point, JNI implementation and consumer shrinker rules. The staging process copies them from the shared native sources so the installed SDK can build without a sibling Android directory.

## Optional SQLite adapters

Applications with their own schema need only `engines: [sqlite]`. To migrate
from the old combined API, add only the adapters you use to your app manifest.

~~~yaml
hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite]
      adapters: [graph, snapshots]
~~~

- Import `package:omnix_storage/graph.dart` alongside the main library for graph
  operations on the same serialized connection. Create an `OmnixGraph(db, namespace: 'notes')`
  and use `project`, `neighborhood` and `deleteSource`. The caller owns the database.
  Call `graph.index('profile-v1')` to track pending and stale vector receipts.
  Acknowledge a point only after its external vector write succeeds.
- Import `package:omnix_storage/snapshots.dart` to use the versioned conversation
  snapshot format. Give it a dedicated file separate from your app database.

Workflow checkpoints belong to Omnix Workflow. Neither SQLite adapter requires a model.
