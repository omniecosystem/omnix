package xyz.omniecosystem.omnix

data class RuntimeConfiguration(
    val runtimes: List<String> = listOf("litertlm"),
    val libraryPath: String? = null,
    val contextTokens: Int = 8192,
    val executionJson: String? = null,
    val runtimeOptionsJson: String? = null,
)

data class ConversationConfiguration(
    val modelPath: String,
    val systemPrompt: String? = null,
    val outputTokens: Int = 4096,
    val images: Boolean = false,
    val audio: Boolean = false,
    val samplingJson: String? = null,
    val thinking: Boolean = false,
)

data class ConversationEvent(val kind: Kind, val text: String?) {
    enum class Kind { TEXT, REASONING, PROGRESS, COMPLETED, CANCELLED, AGENT }
}

/** Blocking native runtime. The application supplies its worker and UI dispatch. */
class OmnixRuntime internal constructor(configuration: RuntimeConfiguration, private val native: NativeApi) : AutoCloseable {
    constructor(configuration: RuntimeConfiguration) : this(configuration, JniApi)
    companion object {
        fun verifyAbi(): Int = NativeBindings.abiVersion()
        fun hasAgentAndStorage(): Boolean = NativeBindings.capabilities() and 6 == 6
    }
    private val lock = Any()
    private val closeLock = Any()
    private var closing = false
    private val sessions = mutableSetOf<OmnixConversation>()
    private var handle = native.create(
        configuration.runtimes.toTypedArray(), configuration.libraryPath,
        configuration.contextTokens, configuration.executionJson, configuration.runtimeOptionsJson,
    )

    /** Interoperates with another transport backed by the same loaded root library. */
    fun sharedHandle(): Long = synchronized(lock) {
        check(!closing && handle != 0L) { "Runtime is closed" }
        handle
    }

    @JvmOverloads
    fun openConversation(configuration: ConversationConfiguration, imageBeforeText: Boolean = false): OmnixConversation = synchronized(lock) {
        check(!closing && handle != 0L) { "Runtime is closed" }
        check(sessions.none { it.runningOnCurrentThread }) { "Open conversations after the event callback returns" }
        val id = native.open(handle, configuration.modelPath, configuration.systemPrompt,
            configuration.outputTokens, configuration.images, configuration.audio,
            configuration.samplingJson, configuration.thinking)
        OmnixConversation(id, if (imageBeforeText) native.orderedTransport(true) else native) { session -> synchronized(lock) { sessions.remove(session) } }
            .also { sessions.add(it) }
    }

    fun openAgent(configuration: ConversationConfiguration, registration: String, imageBeforeText: Boolean = false,
                  tools: (String) -> java.util.concurrent.CompletableFuture<String>): OmnixAgent = synchronized(lock) {
        check(!closing && handle != 0L) { "Runtime is closed" }
        check(sessions.none { it.runningOnCurrentThread }) { "Open agents after the event callback returns" }
        val session = java.util.concurrent.atomic.AtomicReference<OmnixConversation>()
        val callback = NativeToolCallback { request ->
            checkNotNull(session.get()) { "Agent is still opening" }.dispatchCallback { tools(request) }
        }
        val id = native.openAgent(handle, configuration, registration, callback)
        val opened = OmnixConversation(id, native.agentTransport(imageBeforeText)) { child -> synchronized(lock) { sessions.remove(child) } }
        session.set(opened)
        sessions.add(opened)
        OmnixAgent(opened)
    }

    override fun close() {
        synchronized(lock) {
            check(sessions.none { it.runningOnCurrentThread }) { "Close the runtime after the event callback returns" }
        }
        synchronized(closeLock) {
            val children: List<OmnixConversation>
            val id: Long
            synchronized(lock) {
                if (handle == 0L) return
                closing = true
                id = handle
                children = sessions.toList()
            }
            // Cancellation is sent to every child before waiting for any one child.
            children.forEach { it.requestClose() }
            children.forEach { it.close() }
            native.closeEngine(id)
            synchronized(lock) { handle = 0 }
        }
    }
}
