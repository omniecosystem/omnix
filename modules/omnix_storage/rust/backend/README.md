# omnix-storage

Independent native persistence for Omnix. The crate has no Flutter or model
runtime dependency. It provides dedicated SQLite stores and an optional
Qdrant Edge vector backend.

~~~toml
[dependencies]
omnix-storage = { version = "=0.2.0", default-features = false, features = ["sqlite"] }
~~~

## Features

No storage engine is enabled by default. The manifest declares Rust 1.89
for the base crate. Optional vector dependencies can require newer Rust.
The Windows x64 and Android ARM64 Qdrant dependency graphs include
sysinfo requiring Rust 1.95. Use Rust 1.98.1 to match the checked build.

| Cargo feature | Public API |
| --- | --- |
| `sqlite` | `RelationalStore`, `SqlStatement`, `SqlValue`, `SqlResult`, `SqlError` |
| `snapshots` | Dedicated versioned `ConversationStore` plus SQLite |
| `graph` | SQLite with graph operations for language bindings |
| `rusqlite` | Compatibility selection for both SQLite adapters |
| `qdrant` | `QdrantStore`, `VectorProfile`, `VectorHit` |

Select either backend or both using `default-features = false`.
Qdrant Edge is a native dependency and is not available on `wasm32`.

## SQLite

Keep the schema in your application. Supply an absolute path in an existing
directory. Bind untrusted input as data. Use `batch` for atomic writes and
`read_batch` for a consistent read snapshot. Queries fail on excess rows
instead of silently truncating results.

```rust
use omnix_storage::{RelationalStore, SqlError, SqlStatement, SqlValue};
use std::path::Path;

fn save(path: &Path, answer: String) -> Result<(), SqlError> {
    let mut db = RelationalStore::open(path)?;
    db.batch(&[
        SqlStatement::execute("CREATE TABLE IF NOT EXISTS answers(body TEXT NOT NULL)", vec![]),
        SqlStatement::execute("INSERT INTO answers VALUES (?)", vec![SqlValue::Text(answer)]),
    ])?;
    let result = db.query("SELECT count(*) FROM answers", &[])?;
    println!("{:?}", result.rows);
    db.close()
}
```

## Optional dedicated databases

The snapshot store requires its own file. Do not reuse an application
database path. Applications with their own history schema can use SQLite alone.

`ConversationStore` opens a dedicated database for versioned conversation
snapshots. It validates each JSON envelope and replaces metadata and ordered
messages in one transaction. Read, list and delete operations do not alter model
context. Foreign and unsupported databases are rejected without resetting them.

Workflow journals are available from Omnix Workflow with its optional `sqlite` feature.

## Vectors

`QdrantStore` accepts vectors and JSON metadata. It supports cosine search,
top-level string metadata filters, score thresholds, metadata reads, deletion,
clearing and explicit flush.

Every store is bound to a `VectorProfile` identifying an embedding space and
its dimensions. Reopening with an incompatible profile fails. The store also
rejects unknown formats and foreign directories rather than adopting them
silently. Call `flush` to make accepted vector mutations durable.

This crate does not embed text, parse documents or generate answers.

## Test

From the repository root:

```sh
cargo test --manifest-path modules/omnix_storage/rust/backend/Cargo.toml --no-default-features --features sqlite
cargo test --manifest-path modules/omnix_storage/rust/backend/Cargo.toml --no-default-features --features qdrant
```

Tests use disposable paths. Applications should test their own storage locations,
access policies and recovery behavior. SQLite and Qdrant have different build
requirements; consult the manifest and the binding's pinned toolchain when
building either backend.

## Data handling

Choose dedicated private paths and provide your own backup and retention policy.
Snapshots and metadata are not encrypted by this crate. Checkpoints can contain
sensitive tool arguments and results. Errors do not authorize deleting or
recreating an existing store.

See the [module README](https://github.com/omniecosystem/omnix/blob/main/modules/omnix_storage/README.md) for the Dart binding and build settings.
