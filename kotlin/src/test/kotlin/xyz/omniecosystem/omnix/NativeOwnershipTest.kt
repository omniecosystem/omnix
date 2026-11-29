package xyz.omniecosystem.omnix

import org.junit.Assert.*
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicBoolean

class NativeOwnershipTest {
    @Test fun conversationPolicyChangesRespectCallbackAndClosedState() {
        assertNotNull(OmnixRuntime::class.java.getMethod("openConversation", ConversationConfiguration::class.java))
        val native = FakeNative()
        val runtime = OmnixRuntime(RuntimeConfiguration(), native)
        val session = runtime.openConversation(ConversationConfiguration("model"), imageBeforeText = true)
        session.configureThinking(true)
        session.configureCompaction(true)
        assertTrue(native.calls.containsAll(listOf("thinking=true", "core-compaction=true")))
        session.send("request") { _ ->
            assertThrows(IllegalStateException::class.java) { session.configureThinking(false) }
            assertThrows(IllegalStateException::class.java) { session.configureCompaction(false) }
            true
        }
        session.close()
        assertThrows(IllegalStateException::class.java) { session.configureThinking(false) }
        assertThrows(IllegalStateException::class.java) { session.configureCompaction(false) }
        runtime.close()
    }
    @Test fun sharedHandleIsAvailableOnlyWhileRuntimeIsOwned() {
        val runtime = OmnixRuntime(RuntimeConfiguration(), FakeNative())
        assertEquals(1L, runtime.sharedHandle())
        runtime.close()
        assertThrows(IllegalStateException::class.java) { runtime.sharedHandle() }
    }
    private class FakeNative : NativeApi {
        val calls = CopyOnWriteArrayList<String>()
        val cancelled = AtomicBoolean(false)
        val cancellationSeen = CountDownLatch(1)
        var prepareHook: () -> Unit = {}
        var streamHook: () -> Unit = {}
        var failClose = false
        var agent = false
        var hostTools: NativeToolCallback? = null
        var deliver: (NativeEventCallback, String, String?) -> Boolean = { callback, kind, text -> callback.onEvent(kind, text) }
        override fun create(runtimes: Array<String>, library: String?, tokens: Int, execution: String?, options: String?) = 1L
        override fun open(engine: Long, path: String, prompt: String?, limit: Int, images: Boolean, audio: Boolean, sampling: String?, thinking: Boolean) = 2L
        override fun openAgent(engine: Long, configuration: ConversationConfiguration, registration: String, tools: NativeToolCallback): Long {
            agent = true
            hostTools = tools
            return 3L
        }
        override fun agentTransport(imageBeforeText: Boolean): NativeApi = this
        override fun agentCompaction(agent: Long, enabled: Boolean) { calls.add("compaction=$enabled") }
        override fun conversationThinking(session: Long, enabled: Boolean) { calls.add("thinking=$enabled") }
        override fun conversationCompaction(session: Long, enabled: Boolean) { calls.add("core-compaction=$enabled") }
        override fun prepare(session: Long) { prepareHook(); cancelled.set(false) }
        override fun cancel(session: Long) { calls.add("cancel"); cancelled.set(true); cancellationSeen.countDown() }
        override fun stream(session: Long, text: String, image: ByteArray?, audio: ByteArray?, callback: NativeEventCallback) {
            calls.add("stream")
            streamHook()
            if (agent) {
                val event = if (cancelled.get()) """{"kind":"cancelled","recoverable":true,"interruptionRetained":false}"""
                    else """{"kind":"completed","reply":{"text":"READY"}}"""
                deliver(callback, "agent", event)
                calls.add("drained")
                return
            }
            if (cancelled.get() || !deliver(callback, "text", "Réponse 🦀")) deliver(callback, "cancelled", null)
            else deliver(callback, "completed", null)
            calls.add("drained")
        }
        override fun history(session: Long) = "saved-history"
        override fun restore(session: Long, history: String) { calls.add(history) }
        override fun closeSession(session: Long) { calls.add("close-session") }
        override fun closeEngine(engine: Long) {
            if (failClose) { failClose = false; error("retry") }
            calls.add("close-engine")
        }
    }
    private fun runtime(native: FakeNative) = OmnixRuntime(RuntimeConfiguration(), native)
    private fun open(runtime: OmnixRuntime) = runtime.openConversation(ConversationConfiguration("model.litertlm"))

    @Test fun agentRetainsStructuredEventsCheckpointsAndCallbackOwnership() {
        val native = FakeNative()
        runtime(native).use { runtime ->
            val agent = runtime.openAgent(ConversationConfiguration("model.litertlm"), "{}") { java.util.concurrent.CompletableFuture.completedFuture("{}") }
            agent.configureCompaction(true)
            agent.send("question") { raw ->
                assertTrue(raw.contains("READY"))
                assertThrows(IllegalStateException::class.java) { agent.exportCheckpoint() }
                assertThrows(IllegalStateException::class.java) { agent.configureCompaction(false) }
                assertThrows(IllegalStateException::class.java) { runtime.close() }
                true
            }
            assertEquals("saved-history", agent.exportCheckpoint())
            agent.restoreCheckpoint("restored-agent")
            assertTrue(native.calls.contains("restored-agent"))
            agent.close()
            assertThrows(IllegalStateException::class.java) { agent.configureCompaction(true) }
        }
        assertTrue(native.calls.indexOf("drained") < native.calls.indexOf("close-session"))
    }

    @Test fun cancellationDuringAgentPreparationKeepsStructuredRecoveryMetadata() {
        val native = FakeNative()
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        native.prepareHook = { entered.countDown(); check(release.await(5, TimeUnit.SECONDS)) }
        val workers = Executors.newSingleThreadExecutor()
        try {
            runtime(native).use { runtime ->
                val agent = runtime.openAgent(ConversationConfiguration("model.litertlm"), "{}") { java.util.concurrent.CompletableFuture.completedFuture("{}") }
                val events = CopyOnWriteArrayList<String>()
                val sending = workers.submit { agent.send("question") { events.add(it); true } }
                assertTrue(entered.await(5, TimeUnit.SECONDS))
                agent.cancel()
                release.countDown()
                sending.get(5, TimeUnit.SECONDS)
                assertTrue(events.single().contains("\"kind\":\"cancelled\""))
                assertTrue(events.single().contains("\"recoverable\":true"))
            }
        } finally { release.countDown(); workers.shutdownNow() }
    }

    @Test fun hostToolCallbacksOnAnotherThreadCannotReenterTheAgent() {
        val native = FakeNative()
        val callbacks = Executors.newSingleThreadExecutor()
        try {
            runtime(native).use { runtime ->
                lateinit var agent: OmnixAgent
                agent = runtime.openAgent(ConversationConfiguration("model.litertlm"), "{}") {
                    assertThrows(IllegalStateException::class.java) { agent.exportCheckpoint() }
                    assertThrows(IllegalStateException::class.java) { agent.configureCompaction(true) }
                    assertThrows(IllegalStateException::class.java) { runtime.close() }
                    java.util.concurrent.CompletableFuture.completedFuture("correlated-result")
                }
                native.streamHook = {
                    val result = callbacks.submit<String> { native.hostTools!!.onTool("request").get() }.get(5, TimeUnit.SECONDS)
                    assertEquals("correlated-result", result)
                }
                agent.send("question") { true }
            }
        } finally { callbacks.shutdownNow() }
    }

    @Test fun streamsTypedEventsAndRetainsHistoryThroughTheNativeTransport() {
        val native = FakeNative()
        runtime(native).use { runtime ->
            val session = open(runtime)
            val events = mutableListOf<ConversationEvent>()
            session.send("question") { events.add(it); true }
            assertEquals(listOf(ConversationEvent.Kind.TEXT, ConversationEvent.Kind.COMPLETED), events.map { it.kind })
            assertEquals("Réponse 🦀", events.first().text)
            assertEquals("saved-history", session.exportHistory())
            session.restoreHistory("restored-history")
            assertTrue(native.calls.contains("restored-history"))
        }
        assertTrue(native.calls.indexOf("drained") < native.calls.indexOf("close-session"))
        assertTrue(native.calls.indexOf("close-session") < native.calls.indexOf("close-engine"))
    }
    @Test fun returningFalseFromTheConsumerRequestsCancellation() {
        runtime(FakeNative()).use { runtime ->
            val events = mutableListOf<ConversationEvent.Kind>()
            open(runtime).send("question") { events.add(it.kind); false }
            assertEquals(listOf(ConversationEvent.Kind.TEXT, ConversationEvent.Kind.CANCELLED), events)
        }
    }
    @Test fun cancellationDuringPreparationSurvivesNativeReset() {
        val native = FakeNative()
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        native.prepareHook = { entered.countDown(); check(release.await(5, TimeUnit.SECONDS)) }
        val workers = Executors.newSingleThreadExecutor()
        try {
            runtime(native).use { runtime ->
                val session = open(runtime)
                val events = CopyOnWriteArrayList<ConversationEvent.Kind>()
                val sending = workers.submit { session.send("question") { events.add(it.kind); true } }
                assertTrue(entered.await(5, TimeUnit.SECONDS))
                session.cancel()
                release.countDown()
                sending.get(5, TimeUnit.SECONDS)
                assertEquals(listOf(ConversationEvent.Kind.CANCELLED), events)
            }
        } finally { release.countDown(); workers.shutdownNow() }
    }
    @Test fun bothConcurrentRuntimeClosersWaitForCancellationDrain() {
        val native = FakeNative()
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        native.streamHook = { entered.countDown(); check(release.await(5, TimeUnit.SECONDS)) }
        val workers = Executors.newFixedThreadPool(3)
        try {
            val runtime = runtime(native)
            val session = open(runtime)
            val sending = workers.submit { session.send("question") { true } }
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            val first = workers.submit { runtime.close() }
            val second = workers.submit { runtime.close() }
            // The native worker remains blocked until this test explicitly releases it.
            assertTrue(native.cancellationSeen.await(5, TimeUnit.SECONDS))
            assertThrows(TimeoutException::class.java) { first.get(30, TimeUnit.MILLISECONDS) }
            assertThrows(TimeoutException::class.java) { second.get(30, TimeUnit.MILLISECONDS) }
            release.countDown()
            sending.get(5, TimeUnit.SECONDS)
            first.get(5, TimeUnit.SECONDS)
            second.get(5, TimeUnit.SECONDS)
            assertEquals(1, native.calls.count { it == "close-engine" })
            assertTrue(native.calls.indexOf("drained") < native.calls.indexOf("close-session"))
            assertThrows(IllegalStateException::class.java) { open(runtime) }
        } finally { release.countDown(); workers.shutdownNow() }
    }
    @Test fun callbackReentryCannotDeadlockNativeHistoryOrClose() {
        runtime(FakeNative()).use { runtime ->
            val session = open(runtime)
            session.send("question") {
                assertThrows(IllegalStateException::class.java) { session.exportHistory() }
                assertThrows(IllegalStateException::class.java) { session.restoreHistory("history") }
                assertThrows(IllegalStateException::class.java) { session.close() }
                assertThrows(IllegalStateException::class.java) { runtime.close() }
                assertThrows(IllegalStateException::class.java) { open(runtime) }
                assertThrows(IllegalStateException::class.java) { session.send("nested") { true } }
                true
            }
            assertEquals("saved-history", session.exportHistory())
        }
    }
    @Test fun failedRuntimeCleanupCanBeRetriedWithoutReopening() {
        val native = FakeNative()
        val runtime = runtime(native)
        open(runtime)
        native.failClose = true
        assertThrows(IllegalStateException::class.java) { runtime.close() }
        assertThrows(IllegalStateException::class.java) { open(runtime) }
        runtime.close()
        runtime.close()
        assertEquals(1, native.calls.count { it == "close-session" })
        assertEquals(1, native.calls.count { it == "close-engine" })
    }
    @Test fun callbacksOnAnotherNativeThreadCannotReenterLockedSessions() {
        val native = FakeNative()
        val callbacks = Executors.newSingleThreadExecutor()
        native.deliver = { callback, kind, text -> callbacks.submit<Boolean> { callback.onEvent(kind, text) }.get(5, TimeUnit.SECONDS) }
        try {
            runtime(native).use { runtime ->
                val session = open(runtime)
                session.send("question") {
                    assertThrows(IllegalStateException::class.java) { session.exportHistory() }
                    assertThrows(IllegalStateException::class.java) { session.close() }
                    assertThrows(IllegalStateException::class.java) { runtime.close() }
                    assertThrows(IllegalStateException::class.java) { open(runtime) }
                    true
                }
                assertEquals("saved-history", session.exportHistory())
            }
        } finally { callbacks.shutdownNow() }
    }
}
