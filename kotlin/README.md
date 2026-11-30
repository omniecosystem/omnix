# Omnix Kotlin host

The Kotlin host calls the Omnix system through the JNI crate in `native/`. It has no Flutter
or Android framework dependency. Android applications can use it from a native
Activity, service or worker. The application supplies worker threads and UI
dispatch.

## Build and packaging

Build the JNI crate with the Android NDK configured for `aarch64-linux-android`.

```sh
cargo build --locked --release --manifest-path kotlin/native/Cargo.toml --target aarch64-linux-android --features core-litertlm
```

Add `agent,storage-rusqlite` for Agent tools and relational storage. Query
`OmnixRuntime.hasAgentAndStorage()` before selecting that application host.
The Flutter adapter can embed the JNI transport when both APIs need to share a
native handle registry in the same process.

Select `nexus-android-jni` to call a paired A2A receiver with `OmnixNexus`.
A source build can select this feature on its own without LiteRT-LM. Add
LiteRT-LM only for inference. The v0.1.0 prebuilt Android SDK targets inference
and must be rebuilt to enable A2A. For Android Matter, use the separate
[Nexus Matter host helper](../modules/omnix_nexus/android/README.md).
Add `matter-android-journal` for the optional
[durable pairing catalogue](../modules/omnix_nexus/android/PAIRING.md).
Create an identity once in an app-private absolute directory, and give the
receiver only `publicKey()`. After authenticating the receiver's CA out of
band, call `sendText` on a worker thread with the paired HTTPS origin and CA
PEM. The result includes the task ID when available and the returned text
parts. Use `streamText` for incremental updates. Pairing UX, connection
discovery and the receiver's access decisions
belong to the host. Check `OmnixNexus.isAvailable()` when the feature is optional.
For a short-lived invitation, `requestPairing` sends a signed enrollment request
to the same trusted HTTPS origin and returns the matching display code and
approval status. Approval is made by the receiver host before a task can run.

The application must supply its Android NDK toolchain and package
`libomnix_kotlin.so`. When using inference, also package the qualified LiteRT-LM
runtime and its dependencies. The existing
Omnix Dart native-assets hook includes these JNI entrypoints in
`libomnix_dart.so` when a root runtime is selected for a Flutter Android host.
Android build systems that consume this SDK directly must
provide their own native-library build and packaging integration.

Include this directory as a Gradle JVM library subproject. Keep the following
JNI names in release builds.

```proguard
-keep class xyz.omniecosystem.omnix.NativeBindings { *; }
-keep interface xyz.omniecosystem.omnix.NativeEventCallback { *; }
-keep interface xyz.omniecosystem.omnix.NativeAgentEventCallback { *; }
-keep interface xyz.omniecosystem.omnix.NativeToolCallback { *; }
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeEventCallback {
    public boolean onEvent(java.lang.String, java.lang.String);
}
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeAgentEventCallback {
    public boolean onAgentEvent(java.lang.String);
}
-keepclassmembers class * implements xyz.omniecosystem.omnix.NativeToolCallback {
    public java.util.concurrent.CompletableFuture onTool(java.lang.String);
}
```

## Conversation ownership

Run model opening, sending, history operations and closing on application worker
threads. Events arrive on the inference callback thread. A native application
can dispatch those events to its main thread for rendering.

```kotlin
val runtime = OmnixRuntime(RuntimeConfiguration(
    libraryPath = liteRtLmLibraryPath,
    contextTokens = 8192,
    runtimeOptionsJson = """{"backend":"cpu","prefillOnInit":true}""",
))
runtime.use {
    runtime.openConversation(ConversationConfiguration(
        modelPath = installedModelPath,
        systemPrompt = systemInstructions,
        images = true,
    )).use { conversation ->
        conversation.send(question, image = screenshot) { event ->
            publishToUi(event)
            true
        }
        saveConversationHistory(conversation.exportHistory())
    }
}
```

`cancel()` may be called from another thread while a send is running. Returning
false from an event callback also requests cancellation. `close()` requests
cancellation and waits for native work to drain. Concurrent runtime closers wait
for that drain. Event callbacks may request cancellation and return promptly.
Open, close, history and nested send operations from a callback are rejected to
avoid re-entering a locked native session.

Cancelled or failed plain-chat turns invalidate the current Core conversation.
The host can open another conversation and restore previously saved history.
History envelopes use the same versioned representation as the Flutter adapter,
including native checkpoints for multimodal context. Persistence of that history
is the application's responsibility.

## Agent hosting and storage

`openAgent` uses the same Rust registration, schema validation, grants, approval
policy and Agent loop as the Flutter adapter. The host supplies the registration
JSON and an asynchronous tool callback returning `CompletableFuture<String>`.
Requests contain `requestId`, `callId`, `toolName` and `arguments`. Complete the
future with `{"requestId":"<received-id>","result":<tool-evidence>}`. Correlation,
result size, cancellation and the registered tool deadline are checked in Rust.
Timeout evidence retains an unconfirmed execution outcome. The host checks its
current request ownership, entitlements and OS authority before external actions.

```kotlin
runtime.openAgent(configuration, registrationJson, imageBeforeText = true) { request ->
    dispatchForegroundTool(request) // CompletableFuture<String>
}.use { agent ->
    agent.configureCompaction(true)
    agent.send(question, image = screenshot) { jsonEvent ->
        publishAgentEvent(jsonEvent)
        true
    }
    persistCheckpoint(agent.exportCheckpoint())
}
```

Structured events retain `turnStarted`, text, reasoning, progress, tool activity,
authoritative completed replies and cancellation recovery metadata. Follow
`recoverable` and `interruptionRetained` when deciding which context to save or
restore. Agent checkpoints use the root adapter's existing versioned model/context
envelope. A product can wrap them with its own transcript/configuration identity.
`imageBeforeText` lets the host select the input ordering its model requires.
Agent media support comes from the registration's `images` and `audio` flags.

Tool and event callbacks may run on native worker threads. Dispatch platform/UI
work asynchronously and return promptly. Callback reentry into send, checkpoint,
compaction, opening or closing is rejected. Cancellation can be requested from
another thread. Runtime close drains Agent children through the existing ownership
guards before releasing the engine.

`OmnixRelationalStore` exposes Omnix Storage's parameterized JSON `query` and atomic
`batch` protocol. The host owns its database path and schema. Tagged values retain
64-bit integers and Base64 blobs. Close serializes with accepted requests.
Entitlements, OS adapters and product conversation coordination belong to the
application. Workflow and additional platform-tool hosting remain separate work.

## Host verification

The Kotlin ownership tests use a deterministic native transport double. The
JNI contract tests additionally run against a real host Rust DLL when
`-Domnix.native.library=<absolute-library-path>` is passed to Gradle. They verify
loading, ABI signatures, malformed handles, error propagation and actual SQLite
Unicode/blob transactions and rollback without a model.
Rust tests exercise streaming, history, cancellation and concurrent native close
through a deterministic Core provider. Real Android inference needs device
qualification.
