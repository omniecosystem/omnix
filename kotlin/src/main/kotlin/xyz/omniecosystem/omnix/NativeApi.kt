package xyz.omniecosystem.omnix

/** Internal transport seam for testing ownership and cancellation without a model. */
internal interface NativeApi {
    fun create(runtimes: Array<String>, library: String?, tokens: Int, execution: String?, options: String?): Long
    fun open(engine: Long, path: String, prompt: String?, limit: Int, images: Boolean, audio: Boolean, sampling: String?, thinking: Boolean): Long
    fun conversationThinking(session: Long, enabled: Boolean) { error("Thinking configuration unavailable") }
    fun conversationCompaction(session: Long, enabled: Boolean) { error("Compaction unavailable") }
    fun orderedTransport(imageBeforeText: Boolean): NativeApi = this
    fun prepare(session: Long)
    fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback)
    fun cancel(session: Long)
    fun history(session: Long): String
    fun restore(session: Long, history: String)
    fun closeSession(session: Long)
    fun closeEngine(engine: Long)
    fun openAgent(engine: Long, configuration: ConversationConfiguration, registration: String, tools: NativeToolCallback): Long = error("Agent transport unavailable")
    fun agentTransport(imageBeforeText: Boolean): NativeApi = error("Agent transport unavailable")
    fun agentCompaction(agent: Long, enabled: Boolean) { error("Agent transport unavailable") }
}

internal object JniApi : NativeApi {
    override fun create(runtimes: Array<String>, library: String?, tokens: Int, execution: String?, options: String?) = NativeBindings.create(runtimes, library, tokens, execution, options)
    override fun open(engine: Long, path: String, prompt: String?, limit: Int, images: Boolean, audio: Boolean, sampling: String?, thinking: Boolean) = NativeBindings.open(engine, path, prompt, limit, images, audio, sampling, thinking)
    override fun conversationThinking(session: Long, enabled: Boolean) = NativeBindings.conversationThinking(session, enabled)
    override fun conversationCompaction(session: Long, enabled: Boolean) = NativeBindings.conversationCompaction(session, enabled)
    override fun orderedTransport(imageBeforeText: Boolean): NativeApi = OrderedTransport(imageBeforeText)
    override fun prepare(session: Long) = NativeBindings.prepare(session)
    override fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback) = NativeBindings.stream(session, text, image, audio, callback)
    override fun cancel(session: Long) = NativeBindings.cancel(session)
    override fun history(session: Long) = NativeBindings.history(session)
    override fun restore(session: Long, history: String) = NativeBindings.restore(session, history)
    override fun closeSession(session: Long) = NativeBindings.closeSession(session)
    override fun closeEngine(engine: Long) = NativeBindings.closeEngine(engine)
    override fun openAgent(engine: Long, configuration: ConversationConfiguration, registration: String, tools: NativeToolCallback) = NativeBindings.openAgent(engine, configuration.modelPath, configuration.systemPrompt, configuration.outputTokens, configuration.samplingJson, configuration.thinking, registration, tools)
    override fun agentTransport(imageBeforeText: Boolean): NativeApi = AgentTransport(imageBeforeText)
    override fun agentCompaction(agent: Long, enabled: Boolean) = NativeBindings.agentCompaction(agent, enabled)
}

private class AgentTransport(private val imageBeforeText: Boolean) : NativeApi by JniApi {
    override fun prepare(session: Long) = NativeBindings.prepareAgent(session)
    override fun cancel(session: Long) = NativeBindings.cancelAgent(session)
    override fun closeSession(session: Long) = NativeBindings.closeAgent(session)
    override fun history(session: Long) = NativeBindings.agentCheckpoint(session, null)
    override fun restore(session: Long, history: String) { NativeBindings.agentCheckpoint(session, history) }
    override fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback) = NativeBindings.streamAgent(session, text, image, audio, imageBeforeText, NativeAgentEventCallback { callback.onEvent("agent", it) })
}

private class OrderedTransport(private val imageBeforeText: Boolean) : NativeApi by JniApi {
    override fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback) = NativeBindings.streamOrdered(session, text, image, audio, imageBeforeText, callback)
}
