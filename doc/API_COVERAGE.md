# API coverage

Choose the capability first, then check how it reaches your language. The
independent Rust crates define the contracts. A binding can expose a smaller
set of operations, and its binary distribution can enable fewer features than
its source supports.

| Module | Rust | Dart source | Kotlin/JNI source | C ABI |
| --- | --- | --- | --- | --- |
| Core | Provider registry, conversations, embeddings, model installation | Standalone Core and aggregate sessions | Aggregate runtime, conversations and model registry | Published Windows x64 SDK for LiteRT-LM conversations |
| Agent | General host tools, skills, policy and session loop | Aggregate Agent API | Agent sessions and host callbacks with `agent` | Source preview with a retrieval callback |
| Knowledge | Profile-bound indexing and attributed retrieval | Standalone index and aggregate integration | Semantic index with `knowledge-local` | Windows source preview for UTF-8 text indexing and search |
| Storage | SQLite records and Qdrant Edge vectors | Standalone storage package | Relational store with `storage-rusqlite` | Source preview for SQLite conversation snapshots |
| Workflow | Durable execution, journals and recovery | Aggregate Workflow API | Local workflows with `workflow-local` | Source preview for SQLite-backed execution and reconciliation |
| Nexus | Paired A2A and experimental Matter adapters | Standalone Nexus package | A2A with `nexus-android-jni`, plus a separate experimental Android Matter host | General module binding unavailable |

The published Android ARM64 AAR qualifies Core CPU text conversations with
LiteRT-LM. The table’s Kotlin source entries describe optional extensions that
require the corresponding native build. The published Windows x64 SDK also
qualifies Core CPU text conversations with LiteRT-LM. Media, embeddings,
accelerators and additional runtimes have their own support boundaries.
See the [SDK guide](../tool/sdk/README.md) for the released artifacts and
[platform coverage](PLATFORMS.md) for target scope.

## Contract checks for new binding operations

- Document what the host owns and when a callback or handle is valid.
- Use the module’s existing success, cancellation and failure semantics.
- Report unsupported capability or missing build features explicitly.
- Exercise the public entry point with a consumer outside the adapter’s own
  source tree when packaging or ABI compatibility changes.

See the [language API layout](ARCHITECTURE.md#language-api-layout) for where
to implement or extend a binding.
