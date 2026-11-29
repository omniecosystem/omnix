# Omnix Storage C API preview

Use this API to save, reopen, list and remove conversation snapshots in the
same SQLite store used by Omnix hosts. It links SQLite into the library and
requires neither a model runtime nor Flutter.

Build with Rust 1.89 or newer from this directory using
`cargo build --locked --release`. On Windows x64, copy
`target/release/omnix_storage_c.dll` alongside your executable. C and C++
hosts can include `include/omnix_storage.h` and link
`target/release/omnix_storage_c.dll.lib`. C# hosts can load the same DLL
with P/Invoke.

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

This preview covers the conversation snapshot store. Relational tables,
vector indexes, and the durable Workflow journal have separate contracts.
