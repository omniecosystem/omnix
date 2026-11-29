# Omnix Agent C API

This source-based preview exposes a streaming Agent turn with a read-only
retrieval callback. The host chooses what evidence the callback may return.
The Agent decides whether to request it during the turn. The preview exposes
this one tool contract. The Rust Agent API also supports general host tools,
skills and longer-lived sessions.

```sh
cargo build --locked --release --manifest-path modules/omnix_agent/c-api/Cargo.toml
```

Include [`omnix_agent.h`](include/omnix_agent.h) and add both the Agent and
[Core](../../omnix_core/c-api/include/) include directories. On Windows x64,
link `omnix_agent_c.dll.lib` and package `omnix_agent_c.dll` with the pinned
[LiteRT-LM runtime DLLs](../../omnix_core/rust/backend/build_support/litertlm_windows_cpu.txt).
The Agent library exports the Core conversation, model, cancellation, and
string functions too, so chat and Agent turns can use a model loaded once.
Create, use and free handles through those exports in the same library.

Call `omnix_knowledge_agent_run` off the UI thread. `delta` receives streamed
text and `final_answer` receives the complete answer. Use a per-turn
cancellation handle. The callbacks and their `user` context must remain valid
until the call returns. Free error strings through `omnix_string_free` in the
Agent library. See the header for the evidence buffer's lifetime.
