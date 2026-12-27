# Changelog

## Unreleased

- Retire the repository-level Rust and Dart previews. See the [migration notes](doc/MODULE_COMPOSITION.md#migration).
- The Kotlin SDK links directly to module crates and loads its own JNI library.

## Storage 0.2.0

- Use SQLite and Qdrant Edge independently. Keep snapshot and graph support
  optional for hosts that only need relational queries and transactions.
- Enable `snapshots` for `ConversationStore` or `graph` for projections.
  The compatibility feature `rusqlite` selects both.
- Migrate from Storage's `WorkflowStore` to Workflow's `SqliteJournal` with
  the `sqlite` feature. Reuse the existing journal and owner sidecar.
- Preserve Qdrant metadata traversal for the Knowledge SDK.

## 0.1.0

- Name the root Cargo package `omnix-system` and its native library
  `omnix_system`; Cargo consumers can retain the `omnix` dependency alias.
- Extract the Rust Agent loop, registry and approval contracts into
  `omnix-agent`, retaining root composition and the integrated Dart API.
- Replace plugin-backed execution with independently usable Rust Core,
  Storage, Knowledge, Nexus and Workflow modules.
- Add root Rust composition with a headless Dart session/agent API.
- Integrate explicitly selected LiteRT-LM and llama.cpp native C interfaces.
- Add streaming, cancellation, logical conversation isolation, history/checkpoint
  restoration and supported runtime controls.
- Add host-supplied tools, skill instructions, policy enforcement and execution
  outcome events.
- Add SQLite snapshots/workflow journals and profile-bound Qdrant retrieval.
- Add native embedding execution and supported mixed text/image/audio inputs.
- Add verified model installation with host-managed OS transfer adapters.
- Add Android ARM64 and Windows native delivery configurations.
- Add experimental Matter host adapters and authenticated A2A exchanges.
- Reorganize the Flutter example around a shared Home and module features.
- Retire the legacy reference application and obsolete aggregate Dart adapters.
- Refresh developer documentation and publication exclusions.

- Publish the Windows x64 Core C SDK and Android ARM64 Core Kotlin AAR.
- Add optional build-time staging of pinned, SHA-256-verified LiteRT-LM
  runtimes in the standalone SDK samples.
- Reject the versioned LiteRT-LM C API before it can be called through legacy
  bindings.

This is the first regular pre-1.0 release. Module APIs and storage formats
can still evolve. See the SDK guide for the tested runtime and model scope.

## Historical development checkpoints

The entries below describe earlier implementations, including retired APIs.
They are not the current integration guide.

## 0.1.0-dev.3

- Add provider-neutral Knowledge documents, chunks, access labels, sources,
  citations, embedding-space identities, and local or transport-ready semantic
  query contracts.
- Add a Knowledge coordinator for validated indexing, durable flushes,
  deterministic access-filtered retrieval, semantic-space compatibility, and
  token-budgeted RAG context assembly.
- Add a strict versioned codec for transporting semantic queries and attributed
  retrieval matches across future node boundaries.
- Add a Flutter Gemma Knowledge backend that preserves source attribution and
  access labels, uses provider-correct document/query embedding tasks, flushes
  durable writes, and remains independent of the host-selected vector store.
- Add transport-neutral node authentication evidence, verified principals,
  replaceable authenticators, and Knowledge authorization policies suitable
  for server-mediated or direct peer-to-peer deployments.
- Add a node Knowledge service that fails closed, rejects expired principals,
  intersects access grants, and clamps retrieval limits before semantic search.
- Let authenticated node Knowledge requests carry either natural-language text
  or a precomputed embedding under the same policy boundary, keeping future
  query modalities extensible without coupling authentication to transport.
- Add a versioned, discriminated node-query encoding for transporting text and
  embedding requests without provider types.

## 0.1.0-dev.2

- Add provider-neutral context budgets, token-estimator contracts, and a recent
  history policy that preserves mandatory system information.
- Allow conversations and agents to replay context-policy-selected history when
  a session opens.
- Add durable conversation snapshot and repository contracts plus a strict,
  versioned JSON codec with multimodal message support.
- Add a durable conversation coordinator that restores bounded active context,
  serializes context restoration with inference, and atomically stores complete
  successful turns without deleting trimmed history.
- Serialize native conversation and agent-session creation, history replay, and
  standalone history replacement through the shared inference scheduler.
- Allow hosts to supply an application-owned inference scheduler and retain its
  lifecycle ownership.
- Allow augmented model input to retain a separate durable user-visible prompt.

## 0.1.0-dev.1

- Establish the Omnix Flutter and Rust package foundation.
- Add a headless engine lifecycle contract and native bridge handshake.
- Add a framework-neutral, non-preemptive inference scheduler with priority,
  FIFO, streaming, lifecycle, and immutable state snapshot guarantees.
- Add portable model-manifest contracts and strict validation for the Omnies
  registry and pinned public LiteRT-LM downloads.
- Add the first thin inference boundary: a plugin-independent conversation API
  and a Flutter Gemma adapter for streamed text, thinking, and tool calls.
- Add an application runtime that owns engine initialization and deterministic
  conversation cleanup.
- Add neutral model-source, installation, progress, cancellation, storage, and
  integrity contracts with a LiteRT-LM-backed Flutter Gemma implementation.
- Add a one-call `FlutterGemmaOmnix.createRuntime()` composition and a runnable
  model-installation and streaming-conversation example.
- Add provider-neutral skill and tool contracts, a runtime-owned shared
  capability registry, observable enablement state, host permission policy,
  and structured tool execution outcomes.
- Validate tool arguments against a documented JSON Schema subset before
  permission evaluation and execution.
- Add a Flutter Gemma Agent skill-catalog adapter that makes Omnix enablement
  authoritative while preserving provider execution metadata.
- Add provider-neutral agent sessions, orchestration events, structured tool
  outputs, runtime lifecycle ownership, and a Flutter Gemma Agent backend.
- Add a typed, temporary native-chat bridge to support incremental migration of
  existing history and voice integrations.
- Document the provider-neutral audio and speech boundary without making a
  dedicated speech-model package mandatory.
- Define capability-oriented module boundaries for Core, Workflow, Knowledge,
  Nexus, skills, and tools without prematurely splitting packages.
- Add a durable Workflow runtime with atomic task/event transitions, executor
  ports, retries, cooperative cancellation, restart recovery, and shared
  inference-scheduler arbitration.
- Make `OmnixRuntime` own one scheduler for conversation and agent turns, expose
  it to workflows, and drain active inference safely during shutdown.
- Add a strict, versioned JSON-compatible Workflow codec for portable durable
  storage adapters.
- Add architecture, contribution, security, and CI foundations.
