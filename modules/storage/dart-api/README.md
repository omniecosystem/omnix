# Omnix Storage

Store application data in SQLite from Dart or Flutter. Your app chooses the database path, owns the schema and decides when to migrate it. No model or inference runtime is required.

## Start with SQLite

In a Dart 3.12.2+ project, add the published package with
`dart pub add omnix_storage`. For Flutter, use `flutter pub add omnix_storage`.

The 0.5.0 candidate uses Dart FFI. On the first build the hook acquires
the selected native libraries, verifies their SHA-256 digests and caches
them. The application bundles the libraries and can run offline. Applications
using a published package need no Rust installation. The release matrix
targets Windows x64, Android ARM64 (API 31+), Apple Silicon macOS and ARM64
iOS devices and simulators. No browser backend is included.

SQLite is the default. Select both engines in your application's pubspec
when you need vector search too.

```yaml
hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite, qdrant]
```

To build offline, add `native_dir` pointing to the extracted release assets
and `offline: true` alongside `engines`. A missing or damaged library fails
the build. Source checkouts need the contributor setup below.

## Save an answer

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

This example uses an unencrypted database. Browser storage is outside its scope.

## Choosing an engine

Use `engines: [sqlite]` for relational data such as conversations. Use `engines: [qdrant]` for Qdrant Edge vector persistence, or `engines: [sqlite, qdrant]` for both. The host supplies vectors. Storage needs no embedding model. Knowledge handles indexing, retrieval policy and source attribution when you need those capabilities.

## Migrating from 0.4

Existing application databases stay in their current locations. Back up
your data before upgrading. Remove the old `bridge` build option. Apps
that depended on the Android Gradle subproject or Java callbacks should
keep their previous version until they have integrated the separate native
Android SDK. This package supplies the Dart API only.

## Optional SQLite adapters

The SQLite library includes both adapters. Existing adapter selections
remain valid. Omitting an adapter does not shrink the SQLite binary.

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


## Contributor setup

From the Omnix repository root, build the native inputs once with Rust
1.98.1 and the host compiler. Use a fresh directory outside the repository.
For Windows x64, run these commands in PowerShell.

```powershell
$inputs = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
python tool/sdk/dart/storage_ffi.py windows-x64 $inputs --engine sqlite
python tool/sdk/dart/storage_ffi.py windows-x64 $inputs --engine qdrant
python tool/sdk/dart/storage_ffi.py local $inputs
Set-Location modules/storage/dart-api
dart pub get
$env:OMNIX_STORAGE_TEST_VECTOR = "1"
dart test
```

Repeat the native build after Rust or ABI changes. The local setup writes
only to `.dart_tool/omnix`. Generate bindings after changing the public
headers with `dart tool/ffigen.dart` and libclang. Never publish directly
from this checkout. Release staging supplies the reviewed asset manifest.
