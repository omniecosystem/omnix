# Omnix Storage

Store application data in SQLite from Dart or Flutter. Your app chooses the database path, owns the schema and decides when to migrate it. No model or inference runtime is required.

## Start with SQLite

In a Dart 3.12.2+ project, add the published package with
`dart pub add omnix_storage`. For Flutter, use `flutter pub add omnix_storage`.

Starting with 0.3.0, the default SQLite profile uses a precompiled native
bridge on Windows x64 and Android ARM64 (API 31+). Version 0.4.0 adds
Flutter builds for Apple Silicon macOS and ARM64 iOS devices and simulators.
The first build fetches
the matching library, verifies its SHA-256 digest and caches it. No Rust
toolchain is needed for this profile. Your application supplies the database
path and schema. The package does not import or migrate existing data.

Qdrant Edge, graph and snapshot adapters require a source build with Rust
1.98.1 and native build tools. To require prebuilt libraries, set
`bridge: prebuilt` under `hooks.user_defines.omnix_storage`. An unavailable
profile then fails immediately. See the [distribution guide](https://github.com/omniecosystem/omnix/blob/main/doc/SDK_DISTRIBUTION.md)
for local candidates, offline builds and source selection.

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

### Android Java and Kotlin callbacks

The Dart SQLite API needs no Gradle changes. Starting with 0.3.0, Flutter no longer registers the optional Java helper automatically.
Apps using `NativeSqlite.request` from Android code must explicitly include
the wrapper when upgrading from 0.2.0. Keep the SQLite engine enabled.

After running `flutter pub get`, add this to `android/settings.gradle.kts`.

```kotlin
val packagesFile = file("../.dart_tool/package_config.json")
val config = groovy.json.JsonSlurper().parse(packagesFile) as Map<*, *>
val storage = (config["packages"] as List<*>).map { it as Map<*, *> }
    .single { it["name"] == "omnix_storage" }
include(":omnix_storage_jni")
project(":omnix_storage_jni").projectDir =
    File(File(packagesFile.toURI().resolve(storage["rootUri"] as String)), "android")
```

Add the dependency in `android/app/build.gradle.kts`.

```kotlin
dependencies { implementation(project(":omnix_storage_jni")) }
```

This uses the package location resolved by pub and includes the JNI consumer
rules. The bridge itself still comes from Dart native assets.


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
