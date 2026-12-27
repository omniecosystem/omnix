# Omnix Storage C API preview

Use the [header](include/omnix_storage.h) to work with host-defined tables
or versioned conversation snapshots. Both APIs are synchronous and include
SQLite. Use a trusted application schema and an absolute, private database
path. Files are unencrypted. Keep SQL away from untrusted model output.

Build with Rust 1.89 or newer from this directory using
`cargo build --locked --release`. On Windows x64, copy
`target/release/omnix_storage_c.dll` alongside your executable. C and C++
hosts can include `include/omnix_storage.h` and link
`target/release/omnix_storage_c.dll.lib`. C# hosts can load the same DLL
with P/Invoke.

## Relational SQLite

See the [standalone C example](examples/sqlite.c). Open with `omnix_sqlite_open`,
serialize requests per handle and close once with `omnix_sqlite_close`.
Use mode 0 to create or open a file and mode 1 for an existing read-only file.

`omnix_sqlite_request` takes an operation name and UTF-8 JSON payload.

| Operation | Payload | Success result |
| --- | --- | --- |
| `query` | One read-only command with `query: true` | Result object |
| `batch` | Array of commands, committed together or rolled back on error | Result array in command order |
| `read-batch` | Array of queries in one read transaction | Result array |
| `backup` | JSON string with a new absolute destination path | JSON `null` |

A command requires `sql`. Optional fields are `parameters` (positional array),
`query` (default false) and `row_limit` (default 10,000, maximum 100,000).
A result has `changed`, ordered `columns` and `rows` of tagged values.
For example, this query preserves a signed 64-bit integer across languages.

```json
{"sql":"SELECT ? AS id","query":true,"parameters":[{"type":"integer","value":"9223372036854775807"}]}
```

Other tags are `real` (finite number), `text` (string), `blob` (base64 string)
and `null` (omit `value`). An exceeded row limit fails the entire request.
A nonzero status distinguishes invalid input, row limit, database, I/O and
internal failures. Branch on the [status constants](include/omnix_storage.h).
Free both result and optional diagnostic strings with `omnix_sqlite_free`.
The [Dart consumer](bindings/dart/README.md) demonstrates ownership and queuing.

## Conversation snapshots

A minimal snapshot is
`{"schemaVersion":1,"record":{"id":"example","updatedAt":"2026-11-27T00:00:00Z"},"messages":[]}`.
The host supplies its message codec and a private database path. SQLite
storage here is unencrypted. Calls are synchronous and the C header describes
handle, error, and callback ownership.

From a Visual Studio Developer Command Prompt on Windows, compile the
standalone example after building the DLL:

```bat
cl /nologo /Iinclude examples\smoke.c /Fe:target\release\storage-smoke.exe /link target\release\omnix_storage_c.dll.lib
target\release\storage-smoke.exe "%TEMP%\omnix-storage-smoke.sqlite"
```

## Qdrant Edge

Build with `cargo build --release --locked --no-default-features --features qdrant`.
The [vector header](include/omnix_vector.h) describes the four exports.
Use a private directory and a JSON profile with the embedding model ID and
dimension, such as `{"id":"example","dimension":3}`. Supply your own vectors. No model is loaded by Storage.

| Request | JSON object fields |
| --- | --- |
| upsert | id (u64), vector (numbers), metadata (object) |
| search | vector, limit, optional filter with field and value strings |
| metadata, delete | id |
| flush, clear | empty object |

Serialize requests per handle. Free every returned string with
`omnix_vector_free`. Closing flushes the index and consumes the handle.
See the [wire contract](../rust/src/qdrant/wire.rs) for validation.
Graph requests use the SQLite handle. The operations are `memory-init`,
`memory-project`, `memory-neighborhood`, `memory-delete` and `memory-index`.
See the [Rust graph handler](../rust/src/graph.rs) for their payloads.
Workflow journals have no dedicated C exports.
