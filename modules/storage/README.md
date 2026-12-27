# Omnix Storage

Store application data locally without loading a model. The application owns
the schema and migrations. Choose the layer that fits your project.

| Layer | Start here | SQLite implementation |
| --- | --- | --- |
| Rust | [Crate](rust/README.md) | [Typed queries and transactions](rust/src/relational.rs) |
| C | [Preview contract](c-api/README.md) and [example](c-api/examples/sqlite.c) | [Relational](c-api/src/sqlite.rs) and [snapshots](c-api/src/snapshots.rs) |
| Dart | [Package](dart-api/README.md) | [Async database](dart-api/lib/src/sqlite_database.dart) and [transport](dart-api/lib/src/sqlite_transport.dart) |

The shipping Dart SDK uses Flutter Rust Bridge. The [FFI experiment](c-api/bindings/dart/README.md)
runs the same SQLite and vector store classes against separate C libraries.
The [bindings](c-api/bindings/dart/lib/) own native calls and worker isolates.
The [candidate package](../../tool/sdk/dart/storage_ffi/) adapts those bindings to the existing Dart contracts.
See the [vector ABI](c-api/include/omnix_vector.h) and its [Rust implementation](c-api/src/vector.rs).
The [tagged JSON codec](rust/src/relational/wire.rs) is shared by both paths.
The standalone Android SQLite adapter lives in `android/native/`.

## Select components

Dart and Flutter select SQLite by default. Starting with Storage 0.3.0,
the published SQLite profile uses verified native assets on Windows x64
and Android ARM64 (API 31+). To include Qdrant Edge, configure a source
build in the consuming application.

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

The package's Android library supplies the public Java/Kotlin API
`xyz.omniecosystem.omnix.storage.NativeSqlite`. No Flutter engine, activity or
plugin-registration callback is needed to call it. Flutter apps using this JVM library must follow the
[Android integration instructions](dart-api/README.md#android-java-and-kotlin-callbacks).
Native Assets separately bundles the Rust library. Enable
the `sqlite` engine using the configuration above. Without it, the JNI SQLite
entry point is not built. The JVM wrapper's minimum API does not override the
requirements of the selected native binaries and other application components.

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
import 'package:omnix_storage/omnix_storage.dart';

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

## Migrating to Storage 0.3.0

Dart SQLite clients can keep their existing database paths, SQL and engine
settings. Android hosts calling `NativeSqlite.request` directly must
[register the Java helper](dart-api/README.md#android-java-and-kotlin-callbacks).
Applications using only the Dart API can omit it.

## Migrating to Storage 0.2.0

Select the Rust feature snapshots for ConversationStore and graph for graph operations. Both include sqlite. Applications using rusqlite keep both adapters. The SQL wire format and on-disk schemas are unchanged.

For workflow checkpoints, enable sqlite on [Omnix Workflow](../workflow/) and replace WorkflowStore with SqliteJournal. Keep the original journal and its .owner sidecar together. See the [Rust API guide](rust/) for more details.

## Build and test

Run these commands from the repository root:

```sh
cargo test --manifest-path modules/storage/rust/Cargo.toml --no-default-features --features sqlite
cargo test --manifest-path modules/storage/rust/Cargo.toml --no-default-features --features qdrant
```

From `dart-api/`, resolve the Dart dependencies with
`dart pub get`. Flutter applications bundle their native library through the
build hook. The separate example is in `dart-api/example/`.

On Windows hosts, the Storage hook recovers once from the specific
Cargo error where a temporary SQLite build cache has lost `out/bindgen.rs`.
Recovery invalidates only SQLite compilation fingerprints and lets Cargo's build
script regenerate the bindings. It preserves application databases, downloaded
models and unrelated compiler outputs. Other compiler failures remain errors;
the recovery does not run a broad `flutter clean` or change the Rust toolchain.

The bridge pins its Rust toolchain in `dart-api/rust/rust-toolchain.toml`; Qdrant has
additional toolchain requirements compared with SQLite. Platform compiler tools
are required. Native examples have been exercised on Windows; verify each
selected backend on your target platform. The current native backends do not
provide browser storage.

Databases and checkpoints are not encrypted by this package. Your application
owns private-directory access, backups, retention and migrations. This package
is a source-only developer preview.
