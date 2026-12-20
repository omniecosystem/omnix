# Omnix architecture

Omnix is a modular, Rust-first Cognitive System.
Hosts provide interfaces and platform capabilities; native modules provide
reusable execution behavior.

## Dependency direction

```text
Host application
  -> Rust API directly, or a Dart, JNI or C adapter
  -> root Rust orchestration, when selected
  -> independently usable Rust modules
  -> native runtimes, storage engines and protocol adapters
```

Dart exposes native behavior through generated bindings and handwritten facades.
The root FRB adapter is built from `dart-api/`. The Rust composition and its
host API build without FRB. The existing `package:omnix` entry points delegate
through the adapter.
It does not maintain a competing agent loop or workflow engine.
Flutter widgets, account SDKs and generated bridge types are not engine contracts.

## Language API layout

Place an adapter next to the Rust scope it exposes. A standalone module API
lives under that module and depends on its backend. An aggregate API lives at
the repository level and depends on the Rust composition or the module APIs
it delivers. Use the language's usual package conventions inside each adapter.

| Integration | Package location | Ownership |
| --- | --- | --- |
| Rust composition | [`rust/`](../rust/Cargo.toml) | Engine and shared host lifecycle |
| Independent Rust modules | `modules/{core,storage}/rust/` or `modules/<other>/rust/backend/` | Module implementation and Rust API |
| Aggregate Dart | [`dart-api/`](../dart-api/README.md) | Dart package, FRB transport and examples |
| Module Dart | `modules/<module>/dart-api/` | Core, Storage, Knowledge and Nexus each own a Dart package and an FRB transport |
| Module C | `modules/<module>/c-api/` | Core, Agent, Storage, Knowledge and Workflow each own a header and a library |
| Aggregate Kotlin/JNI | [`kotlin/`](../kotlin/README.md) | Kotlin API and its native crate in `kotlin/native/` |
| Module Android | `modules/<module>/android/` | Storage SQLite adapter and Nexus Matter host integration |

For a new binding, use the module layout when developers should be able to
consume that module on its own. Use the aggregate layout for cross-module
sessions and shared host lifecycle. Engine behavior stays in Rust in both cases.

A binding can compose an already public capability when its API requires it.
For example, the [Agent C library](../modules/omnix_agent/c-api/README.md) embeds
Core so one loaded model can serve both chat and Agent turns. The default Core C
build depends only on inference. Build and free opaque C handles through the same
library. The Dart Android builds can embed Kotlin JNI entry points alongside FRB
so both transports share one native handle registry in a mixed host.

Adding Swift or .NET bindings can start by wrapping the C ABI appropriate to the
module. The location of an adapter describes its scope. The supported operations
and platforms are documented by each adapter.

## Modules

- Core executes models and owns inference resources.
- Storage provides structured and vector persistence.
- Knowledge coordinates indexing and retrieval.
- Workflow persists execution progress and recovery.
- Agent runs model/tool rounds, skills and host-selected execution policy.
- Nexus provides protocol and device connectivity.
- Root Omnix coordinates selected modules, sessions and agents.

See [module responsibilities](MODULES.md) and
[composition](MODULE_COMPOSITION.md).

## Host boundary

Hosts supply media capture/playback, file-format decoding, permissions,
OS background services, tool executors and product policy.
A callback is trusted application code, not a sandbox for arbitrary downloads.

Model requests, retrieved text and skill instructions do not grant authority.
Execution policy is supplied by the host and enforced at the native boundary.

## Lifecycle and compatibility

Native owners must outlive callbacks and outstanding work.
Cancellation is cooperative and cannot undo accepted external effects.
A logical history checkpoint is not necessarily a serialized KV cache.

Persisted formats and native bindings require compatibility validation.
API changes, generated bindings and relevant tests belong in one reviewed change.
Source integrations should pin a release tag or an exact revision.

See [integration validation](MIGRATION_QUALIFICATION.md).

## Optional context compaction

Conversations report native context-limit failures by default. Summarization is
an explicit opt-in, independently of recent-turn selection or token accounting:

```rust,ignore
conversation.configure_compaction(true)?;
// Also available on AgentSession and the root Session API.
```

```dart
await session.configureCompaction(enabled: true);
// Also available on OmnixAgentSession.
```

The LiteRT-LM adapter supports bounded, reactive recovery after its recognized
native input-token-limit error. It does not estimate prompt tokens or predict
when the limit will be reached. The pinned bindings still do not expose verified
multimodal token accounting. Other providers reject enabling compaction until
they implement it; disabling it remains valid.

Recovery keeps the latest complete turn unchanged and summarizes older complete
exchanges, including recorded tool outcomes as data, in a tool-free conversation
on the same loaded model. It never invokes executors during summarization or
replays historical actions. It does not retry an active tool round, a cancelled
request, a request with delivered output, or unrelated backend failures.

The adapter makes at most eight summary requests and retries the original input
once. Summary requests that exceed the native limit are divided only at complete
user-turn boundaries. Older media turns, individual turns too large to summarize,
oversized current inputs and replay/setup failures can still return errors.
Older image/audio summarization is explicitly unsupported, not silently replaced
with attachment names or guessed descriptions. A summary can lose detail.

Replacement working history is committed only after summary creation and the
native retry succeed. Hosts must retain their full display transcript and prior
persisted checkpoint until saving the replacement succeeds. Checkpoints contain
the resulting working summary, but do not grant compaction permission: each new
session requires explicit host opt-in. Disabling prevents future summaries; it
does not reconstruct details already summarized in working context.
