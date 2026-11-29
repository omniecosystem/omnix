package xyz.omniecosystem.omnix

import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

class OmnixConversation internal constructor(
    id: Long,
    private val native: NativeApi,
    private val onClosed: (OmnixConversation) -> Unit,
) : AutoCloseable {
    private val lock = ReentrantLock()
    private val closing = AtomicBoolean(false)
    private val cancellation = AtomicLong()
    private val inCallback = ThreadLocal.withInitial { false }
    @Volatile private var handle = id
    internal val runningOnCurrentThread: Boolean get() = lock.isHeldByCurrentThread || inCallback.get()

    /** Emits events on this worker thread. Returning false requests cancellation. */
    fun send(text: String, image: ByteArray? = null, audio: ByteArray? = null,
             onEvent: (ConversationEvent) -> Boolean) {
        check(!runningOnCurrentThread && lock.tryLock()) { "Conversation is busy" }
        try {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            val revision = cancellation.get()
            native.prepare(handle)
            if (cancellation.get() != revision || closing.get()) native.cancel(handle)
            native.stream(handle, text, image, audio, NativeEventCallback { kind, content ->
                val event = ConversationEvent(when (kind) {
                    "text" -> ConversationEvent.Kind.TEXT
                    "reasoning" -> ConversationEvent.Kind.REASONING
                    "progress" -> ConversationEvent.Kind.PROGRESS
                    "completed" -> ConversationEvent.Kind.COMPLETED
                    "cancelled" -> ConversationEvent.Kind.CANCELLED
                    "agent" -> ConversationEvent.Kind.AGENT
                    else -> error("Unsupported native event")
                }, content)
                dispatchCallback { onEvent(event) }
            })
        } finally { lock.unlock() }
    }

    internal fun <T> dispatchCallback(callback: () -> T): T {
        inCallback.set(true)
        return try { callback() } finally { inCallback.remove() }
    }

    fun cancel() {
        cancellation.incrementAndGet()
        val id = handle
        if (id == 0L) return
        try { native.cancel(id) }
        catch (error: IllegalStateException) { if (handle == id && !closing.get()) throw error }
    }

    fun configureThinking(enabled: Boolean) {
        check(!runningOnCurrentThread) { "Configure thinking after the event callback returns" }
        lock.withLock {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            native.conversationThinking(handle, enabled)
        }
    }

    fun configureCompaction(enabled: Boolean) {
        check(!runningOnCurrentThread) { "Configure compaction after the event callback returns" }
        lock.withLock {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            native.conversationCompaction(handle, enabled)
        }
    }

    fun exportHistory(): String {
        check(!runningOnCurrentThread) { "Export history after the event callback returns" }
        return lock.withLock {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            native.history(handle)
        }
    }

    fun restoreHistory(history: String) {
        check(!runningOnCurrentThread) { "Restore history after the event callback returns" }
        lock.withLock {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            native.restore(handle, history)
        }
    }

    internal fun configureAgentCompaction(enabled: Boolean) {
        check(!runningOnCurrentThread) { "Configure compaction after the event callback returns" }
        lock.withLock {
            check(!closing.get() && handle != 0L) { "Conversation is closed" }
            native.agentCompaction(handle, enabled)
        }
    }

    override fun close() {
        check(!runningOnCurrentThread) { "Close the conversation after the event callback returns" }
        requestClose()
        lock.withLock {
            val id = handle
            if (id == 0L) return
            native.closeSession(id)
            handle = 0
        }
        onClosed(this)
    }

    internal fun requestClose() {
        closing.set(true)
        cancel()
    }
}
