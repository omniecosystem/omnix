# Omnix Storage

Store application data locally without loading a model. The application owns
the schema and migrations. Choose the layer that fits your project.

| Layer | Start here | SQLite implementation |
| --- | --- | --- |
| Rust | [Crate](rust/README.md) | [Typed queries and transactions](rust/src/relational.rs) |
| C | [Preview contract](c-api/README.md) and [example](c-api/examples/sqlite.c) | [Relational](c-api/src/sqlite.rs) and [snapshots](c-api/src/snapshots.rs) |
| Dart | [Package](dart-api/README.md) | [Async database](dart-api/lib/src/sqlite_database.dart) and [transport](dart-api/lib/src/sqlite_transport.dart) |

The Dart package uses the C API for SQLite and Qdrant Edge.
The [build hook](dart-api/hook/build.dart) bundles the selected engines.
[Workers](dart-api/lib/src/storage_worker.dart) serialize calls and keep
native handles off the UI isolate. Regenerate the bindings from the
[SQLite](c-api/include/omnix_storage.h) and [vector](c-api/include/omnix_vector.h)
headers using [ffigen](dart-api/tool/ffigen.dart).

## Select components

SQLite is the default for Dart and Flutter consumers. To include Qdrant
Edge, select both engines in your application.

```yaml
hooks:
  user_defines:
    omnix_storage:
      engines: [sqlite, qdrant]
```

Rust applications select `sqlite`, `qdrant` or both Cargo features with
`default-features = false`. The compatibility feature `rusqlite` enables both the
snapshot and graph adapters on top of SQLite. The Dart package uses native assets in both standalone Dart and Flutter.

## Relational SQLite

`OmnixSqliteDatabase` opens a host-defined SQLite database without creating tables
or resetting `user_version`. It supports parameterized read-only queries and
atomic batches of schema changes, writes and queries. The Rust `RelationalStore`
provides the same protocol without Flutter. No inference initialization is needed.

```dart
final database = OmnixSqliteDatabase(path: privateAbsoluteDatabasePath);
try {
  await database.batch([
    const OmnixSqliteStatement(
      'CREATE TABLE IF NOT EXISTS notes(id TEXT PRIMARY KEY, body TEXT)',
    ),
    const OmnixSqliteStatement(
      'INSERT INTO notes(id, body) VALUES(?1, ?2)',
      parameters: ['example', 'A private note'],
    ),
  ]);
  final result = await database.query(
    'SELECT body FROM notes WHERE id = ?1', parameters: ['example'],
  );
  print(result.rows);
} finally {
  await database.close();
}
```

Hosts own table definitions, schema compatibility checks and migration policy.
Use this API only with trusted host SQL, not as an unrestricted model-facing tool.
Transaction controls, attached databases and connection-setting pragmas are not
accepted in batches. A failed command rolls back the entire batch. Queries have
explicit row limits; exceeding a limit fails rather than returning partial data.
Use `LIMIT` and pagination for large histories. Integer values retain signed
64-bit precision; blobs retain byte values. Result rows preserve duplicate column
names by keeping columns and ordered values separate. The bridge encodes blobs
as base64, accepts legacy byte-array input, and moves large Dart serialization
work to a background isolate. Media still incurs serialization memory.

`backup` creates a consistent SQLite copy, including committed WAL contents,
without overwriting an existing destination. Application migrations can require
that backup to succeed before changing the source schema. A failed backup may
leave an incomplete destination; it is not a valid recovery copy.

This API does not automatically migrate another library's schema or support
SQLCipher. Close the previous database owner before switching adapters, and test
the application's supported schema versions and backup/restore path first.

### Android hosts without a Flutter engine

Use the separate [Android adapter](android/) for Java or Kotlin.
The 0.5.0 Dart package no longer includes a Gradle subproject.

```kotlin
import xyz.omniecosystem.omnix.storage.NativeSqlite

// Run on a host-owned worker thread, not Android's main thread.
val result = NativeSqlite.request(privateDatabasePath, "query", queryJson)
```

The protocol matches `RelationalStore`: `query`, `batch`, `memory-init`,
`memory-project`, `memory-neighborhood`, `memory-delete` and `memory-index`.
Each call opens and closes a connection; batches provide atomic multi-statement
operations. The library includes consumer rules preserving the JNI class name.
It declares no permissions, listeners, services, notification schema or product
policy. Android applications own event interpretation and scheduling. Standalone
Android builds outside Flutter must supply both this JVM API and matching Rust
binaries themselves; a separate Maven artifact is not currently published.

## Conversation snapshots

`OmnixConversationSnapshotStore` provides serialized snapshot reads, writes,
listing and deletion. It accepts version-1 JSON envelopes containing
`schemaVersion`, `record` and ordered `messages`. Records include a stable
`id` and RFC3339 `updatedAt` timestamp.

```dart
import 'package:omnix_storage/snapshots.dart';

Future<String?> saveAndRead(
  String privateAbsoluteDatabasePath,
  String snapshotJson,
  String conversationId,
) async {
  final store = OmnixConversationSnapshotStore(
    path: privateAbsoluteDatabasePath,
  );
  try {
    await store.writeSerializedSnapshot(snapshotJson);
    return await store.readSerializedSnapshot(conversationId);
  } finally {
    await store.close();
  }
}
```

Writes replace metadata and ordered messages in one transaction. Operations are
serialized; closing drains accepted operations and rejects new work. Use a
dedicated private database. Foreign or unsupported databases are rejected rather
than reset. This API does not expose arbitrary SQL or migrate an existing
application database.

## Vectors

`OmnixVectorStore` stores numeric point IDs, vectors and JSON metadata. It
supports upsert, cosine-similarity search, top-level string metadata filters,
metadata lookup, removal, clearing and explicit flush.

An `OmnixVectorProfile` identifies the embedding model and preprocessing as
well as the vector dimension. Reopening with a different profile fails.
The Dart API accepts nonnegative IDs up to the signed 64-bit maximum as
`BigInt`; the Rust backend supports `u64` IDs.

Storage does not generate embeddings, parse documents or construct RAG answers.
Use Core for embedding execution and Knowledge for document-level indexing and
attributed retrieval. Flush accepted vector changes before relying on their
durability; closing the Dart vector store also flushes the shard.

## Migrating to Storage 0.2.0

Select the Rust feature snapshots for ConversationStore and graph for graph operations. Both include sqlite. Applications using rusqlite keep both adapters. The SQL wire format and on-disk schemas are unchanged.

For workflow checkpoints, enable sqlite on [Omnix Workflow](../workflow/) and replace WorkflowStore with SqliteJournal. Keep the original journal and its .owner sidecar together. See the [Rust API guide](rust/) for more details.

## Build and test

See the [Dart contributor setup](#dart-contributor-setup)
and the [C ABI guide](c-api/README.md). Test release packages using the
[distribution guide](../../doc/SDK_DISTRIBUTION.md).

## Dart contributor setup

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
