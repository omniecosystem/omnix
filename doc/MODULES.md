# Omnix modules

Choose modules by the task your application needs to perform.

## Responsibilities

| Component | Responsibility |
| --- | --- |
| Core | Model execution, inference resources, streaming, cancellation, embeddings and model installation |
| Storage | SQLite snapshots and checkpoints, vector persistence through Qdrant Edge |
| Knowledge | Profile-bound indexing, retrieval and source attribution |
| Workflow | Sequential execution, checkpoints, saved results and recovery |
| Agent | Model/tool rounds, skills, agent events and host-supplied policy enforcement |
| Nexus | Authenticated protocol exchanges and device connectivity |

See [using modules together](MODULE_COMPOSITION.md) for integration choices.

## Agents, tools and skills

The optional agent loop belongs to the independent Agent module, not Core or Workflow.
Core produces model responses; the agent coordinates tools and results.
Workflow adds durable execution when work must survive beyond one interaction.

Developers supply tool definitions, execution callbacks, skill instructions
and access policies. A skill describes how to use capabilities; naming a tool
does not supply its operating-system implementation. Host callbacks perform
application or device actions and return explicit results.
Nexus can provide permitted remote capabilities.

## Persistence and retrieval

SQLite conversation snapshots and Qdrant vector indexes serve different
purposes. Storage components can be selected independently. Knowledge
coordinates retrieval over a selected storage adapter and embedding provider.
Matching vector dimensions alone do not establish embedding compatibility.

## Host boundary

Applications provide navigation, localization, accounts, entitlements, media
capture, platform permission prompts and background-service integration.
Each Flutter example demonstrates the adapters for its module.

Module and runtime coverage varies by target. Refer to the module READMEs
before selecting a deployment configuration; a portable contract does not
guarantee that every native backend runs on every platform.
