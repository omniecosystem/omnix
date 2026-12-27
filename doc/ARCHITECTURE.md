# Omnix architecture

## Extended Mind

Omnix is software that extends what a person can do through a device.
An application can interpret a request locally, retrieve information the
person has chosen to use and call tools within explicit permissions.
A device can do useful work on its own. Connecting it is a separate decision.

In the longer-term vision, an AI instance on a device is a node. Omnixus,
**The Collective Mind**, is the network through which independent agents can
discover and consult one another. Its Index helps discover agents. It does
not hold every participant's private state. **Omni, the Superorganism**, is
the wider vision of people, devices and agents working together. These terms
describe the vision. Availability is documented per module and platform.

## Dependency direction

An application imports the module SDKs it needs. Each SDK calls its Rust
implementation, which uses a selected provider where appropriate. For example,
an app can use Core with LiteRT-LM to stream text and independently save
messages with Storage and SQLite. Neither part requires a network of agents.

## Language API layout

| Surface | Location | Purpose |
| --- | --- | --- |
| Rust | modules/{core,storage}/rust/ or modules/omnix_NAME/rust/backend/ | Public contracts and implementation |
| Dart | modules/NAME/dart-api/ | Package, build hook and Rust bridge for one module |
| C | modules/NAME/c-api/ | Module-specific ABI and handle ownership |
| Kotlin | kotlin/ | Android SDK with a JNI adapter that selects modules directly |

Keep provider-specific code behind its owning module. Keep UI, permission
prompts and application schemas in the consumer. Create and free opaque
handles through the same library. Never share handles between SDKs.

See [module responsibilities](MODULES.md) and [using modules together](MODULE_COMPOSITION.md).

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

See [historical integration validation](history/MIGRATION_QUALIFICATION.md).

## Optional context compaction

Conversations report native context-limit failures by default. Summarization is
an explicit opt-in, independently of recent-turn selection or token accounting:

```rust,ignore
conversation.configure_compaction(true)?;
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
