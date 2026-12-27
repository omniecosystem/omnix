# Using modules together

Select independent dependencies in your application. Start with the smallest
working combination and add a module when a user task requires it.

| Task | Modules | What the application supplies |
| --- | --- | --- |
| Chat offline | Core | Compatible model, cache directory and conversation lifecycle |
| Resume a saved chat | Core and Storage | Message schema, history selection and replay policy |
| Cite a document | Knowledge with an embedding provider and store | Document access, indexing scope and citations |
| Execute a tool | Agent and a model provider | Tool definitions, approvals and execution |
| Resume interrupted work | Workflow | Journal, recovery decisions and scheduling |
| Serve an A2A endpoint | Nexus | Request handler, authentication and network policy |

## Dart and Flutter

Run either command in a Flutter project. Install both for local chat with history.

~~~sh
flutter pub add omnix_core
flutter pub add omnix_storage
~~~

See the [Core example](../modules/core/dart-api/README.md) and
[Storage guide](../modules/storage/dart-api/README.md). Native components
are chosen at build time. A Dart import cannot enable a missing native backend.

## Rust

Use the [Core crate](../modules/core/rust/README.md) and
[Storage crate](../modules/storage/rust/README.md) directly. Choose features
in each dependency declaration. SDK and platform availability vary by module.

## Migration

The former repository-level Rust and Dart previews were removed. Existing
source integrations can consult the [last combined source tree](https://github.com/omniecosystem/omnix/tree/11a91d92bfe9d47cf5616a01c4274b38ee2d1fb8)
while migrating. The published Core and Storage packages keep their existing
names. Agent and Workflow have no independent Dart equivalents yet.
