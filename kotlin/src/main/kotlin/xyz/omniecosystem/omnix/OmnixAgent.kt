package xyz.omniecosystem.omnix

/** Structured Agent events retain tool progress, authoritative replies and recovery metadata. */
class OmnixAgent internal constructor(
    private val session: OmnixConversation,
) : AutoCloseable {
    fun send(text: String, image: ByteArray? = null, audio: ByteArray? = null,
             onEvent: (String) -> Boolean) = session.send(text, image, audio) {
        check(it.kind == ConversationEvent.Kind.AGENT)
        onEvent(checkNotNull(it.text))
    }
    fun configureCompaction(enabled: Boolean) = session.configureAgentCompaction(enabled)
    fun exportCheckpoint(): String = session.exportHistory()
    fun restoreCheckpoint(checkpoint: String) = session.restoreHistory(checkpoint)
    fun cancel() = session.cancel()
    override fun close() = session.close()
}
