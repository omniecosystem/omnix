package xyz.omniecosystem.omnix

import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import java.nio.file.Files
import java.util.concurrent.CompletableFuture

class NativeAgentStorageJniTest {
    @Before fun requireNativeLibrary() {
        assumeTrue(System.getProperty("omnix.native.library") != null)
    }

    @Test fun agentAndStorageCapabilitiesArePresent() {
        assertTrue(OmnixRuntime.hasAgentAndStorage())
    }

    @Test fun agentEntrypointsRejectInvalidHandlesAndLeaveJniUsable() {
        assertThrows(IllegalStateException::class.java) { NativeBindings.prepareAgent(-1) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.cancelAgent(Long.MAX_VALUE) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.agentCheckpoint(Long.MAX_VALUE, null) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.agentCheckpoint(Long.MAX_VALUE, "{}") }
        assertThrows(IllegalStateException::class.java) { NativeBindings.agentCompaction(Long.MAX_VALUE, true) }
        assertThrows(IllegalStateException::class.java) {
            NativeBindings.openAgent(0, "missing.litertlm", null, 128, null, false, "{}", NativeToolCallback { CompletableFuture.completedFuture("{}") })
        }
        assertThrows(IllegalStateException::class.java) {
            NativeBindings.streamAgent(Long.MAX_VALUE, "Écran 🦀", byteArrayOf(1), null, true, NativeAgentEventCallback { fail("Closed agent emitted an event"); true })
        }
        NativeBindings.closeAgent(Long.MAX_VALUE)
        assertEquals(1, NativeBindings.abiVersion())
    }

    @Test fun storagePreservesUnicodeBlobsAndRollsBackAnEntireFailedBatch() {
        val directory = Files.createTempDirectory("omnix-jni-storage")
        val path = directory.resolve("conversation.sqlite")
        try {
            OmnixRelationalStore(path.toString()).use { store ->
                store.request("batch", """[{"sql":"CREATE TABLE message(id INTEGER PRIMARY KEY,content TEXT,media BLOB)","parameters":[]}]""")
                store.request("batch", """[{"sql":"INSERT INTO message VALUES(?,?,?)","parameters":[{"type":"integer","value":"1"},{"type":"text","value":"Écran 🦀"},{"type":"blob","value":"AP8B"}]}]""")
                val before = store.request("query", """{"sql":"SELECT * FROM message","parameters":[],"query":true}""")
                assertTrue(before.contains("Écran 🦀"))
                assertTrue(before.contains("AP8B"))
                assertThrows(IllegalStateException::class.java) {
                    store.request("batch", """[{"sql":"DELETE FROM message","parameters":[]},{"sql":"INSERT INTO missing_table VALUES(2)","parameters":[]}]""")
                }
                assertEquals(before, store.request("query", """{"sql":"SELECT * FROM message","parameters":[],"query":true}"""))
                assertThrows(IllegalStateException::class.java) {
                    store.request("query", """{"sql":"DELETE FROM message","parameters":[],"query":true}""")
                }
            }
            val closed = OmnixRelationalStore(path.toString())
            closed.close()
            closed.close()
            assertThrows(IllegalStateException::class.java) { closed.request("query", "{}") }
        } finally {
            Files.list(directory).use { files -> files.forEach { Files.delete(it) } }
            Files.delete(directory)
        }
    }
}
