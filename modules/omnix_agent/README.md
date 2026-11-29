# Omnix Agent

The independent `omnix-agent` Rust crate runs model/tool rounds, streams agent
events and executes host-registered tools under explicit grants. It owns the
skill registry, approval contracts and agent-session cancellation and history.
It does not require root Omnix, a database, a knowledge index or Flutter.

The [Agent C API preview](c-api/README.md) exposes a streaming turn with a
host-provided retrieval callback.

Select a Core runtime explicitly with `litertlm` or `llamacpp`; neither is a
default. Runtime selection does not imply tool support: an adapter that cannot
create a tool conversation returns an unsupported-operation error.

```toml
[dependencies]
omnix-agent = { path = "path/to/omnix/modules/omnix_agent/rust/backend", features = ["litertlm"] }
```

Register `ToolDefinition` values and `ToolExecutor` implementations through
`registry::ToolRegistry`, then call `start` with a loaded Core model and explicit
tool grants. Add host-selected instructions through `registry::SkillCatalog`.

Skill-dependent tools require loading their guidance by default. A host can
select `registry.set_require_skill_loading(false)` when its tools' schemas and
instructions support direct calls. This policy does not grant tools or skip
argument checks, cancellation or approval. Skill discovery remains available.
The registered `load_skill` description and root prompt follow this policy:
direct mode recommends loading playbooks or missing guidance, not an extra
instruction-loading turn before every schema-complete action.
Root Dart exposes the same choice as `OmnixAgentExtensions.requireSkillLoading`.
Tools, skill guidance and saved history never grant their own execution rights.

`registry.set_require_final_answer(true)` optionally requests final prose when a
tool continuation ends silently. Root Dart exposes `requireFinalAnswer`; both
default to false. Agent makes one model-only request on the current conversation,
retaining tool declarations and cached context. There is no executor dispatch
in this path; a returned tool call is rejected and invalidates the conversation
through the normal failed-round contract. Runtime empty-response recovery may
retry the model-only request once. An empty answer remains empty for the host
to present appropriately; this policy does not guarantee prose. It avoids
declaration-switch reconstruction but does not eliminate inference or compaction
latency.

`AgentSession` provides synchronous and streaming turns, cancellation,
checkpoint import/export, thinking controls and runtime-provided context usage.
Context selection accepts Core's `SharedContextPolicy` interface rather than
depending on a root Omnix policy implementation.

For session switching, `replace_checkpoint` and `replace_chat_history` create a
fresh conversation on the same loaded model before importing context. They
retain the current host executor and policy and never execute saved tool calls.
If validation or restoration fails, the previous logical context remains
available. Providers without conversation restart support report an error.
The lower-level `restore_checkpoint` operation still requires a fresh
conversation. Root Omnix's Dart agent restore/import APIs use the replacement
operations, so applications can switch saved sessions on the same agent handle.

Optional knowledge helpers accept a host implementation of `ContextProvider`.
The host supplies authorized `ContextSource` values; Agent does not open indexes
or choose data access scope. The email-intent helper only prepares a validated
draft and never sends mail or invokes the operating system.

Root `omnix-system` composes this crate with model ownership, Knowledge,
Workflow and host integration. Its `omnix::agent` facade preserves the existing
session and registry types. Applications using root Omnix need not integrate
Agent separately. Dart currently exposes Agent through root Omnix; an independent
Agent Dart package is not yet provided.

Root Dart host tools accept an optional `timeoutSeconds` callback budget from
1 to 300 seconds (default 30). A bridge timeout returns an `interrupted` tool
result with an unconfirmed execution outcome, rather than an opaque fatal
execution error. This does not cancel a running host handler or prove that an
external effect did not happen. Hosts must expire their own foreground dialogs
and prevent late dispatch; uncertain effects require checking before retrying.

`ToolExecutor::completion_feedback` can request one corrective model turn before
accepting a tool-free answer, within the existing round limit. The registry's
optional `set_verify_skill_completion(true)` checks for unattempted dependencies
of skills loaded in the current request. Root Dart exposes this as
`verifySkillCompletion` (default false). The correction permits clarification,
blocked outcomes and planning-only answers; it neither proves success nor grants
tools. Already attempted actions, including refused or uncertain ones, are not
requested again by this check. Application-specific task interpretation remains
in the host; no device-specific workflow is embedded in Agent.

The crate is a source-only developer preview (`publish = false`). Its backend
is in `rust/backend`. Existing loop, skills, approval and cancellation regression
tests are located with that implementation. The repository license applies.

For immediate history restoration, `ToolRegistry::set_prepare_for_restore(true)`
opens a logical conversation without first prefilling an empty transcript.
Root Dart exposes this as `OmnixAgentExtensions.prepareForRestore` (default false).
Core providers must implement `start_tool_conversation_for_restore`; unsupported
providers fail explicitly. Restore/import the history before declaring readiness.
Ordinary new sessions keep eager preparation. This changes initial preparation
only, without adding execution grants or replaying recorded tool actions.

`ToolRegistry::set_prevent_repeated_failures(true)` opts into per-turn suppression
of a third identical call after two consecutive results with status `failed`,
`unavailable` or `repeat_blocked`. Root Dart exposes `preventRepeatedFailures`
(default false). Rust supplies correlated `repeat_blocked` evidence without
calling the executor. Changed arguments or an intervening successful result break
the streak; correlation IDs do not. Uncertain outcomes are not assumed failed.
This policy does not detect all stalled tasks, retry actions, grant permissions
or replace the existing round budget. Custom executors can opt in through
`ToolExecutor::prevent_repeated_failures`.

`ToolRegistry::set_continue_after_silent_tool_result(true)` optionally requests
task continuation before the final-prose fallback when the preceding tool batch
succeeded but the model returned neither text nor calls. Root Dart exposes
`continueAfterSilentToolResult` (default false). Each new batch permits at most
one such review. Further calls follow ordinary grants, schema checks, approvals
and call limits. Failed, refused, uncertain or unclassified results do not opt
into this path. Reviews have a separate iteration bound and do not consume an
executable tool round. A still-silent model reaches the existing executor-free
fallback when configured. This does not detect a premature nonempty answer or
prove task completion.
