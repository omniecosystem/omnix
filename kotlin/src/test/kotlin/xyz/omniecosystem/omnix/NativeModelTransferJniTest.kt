package xyz.omniecosystem.omnix

import java.nio.file.Files
import java.security.MessageDigest
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test

class NativeModelTransferJniTest {
    @Test fun scopedReservationsVerifyAndPublishWhileLegacyRecoveryStaysCompatible() {
        assumeTrue(System.getProperty("omnix.native.library") != null)
        val directory = Files.createTempDirectory("native-transfers").toFile()
        try {
            val bytes = "LITERTLMfixture".toByteArray()
            val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
            val spec = """{"filename":"fixture.litertlm","sha256":"$digest","bytes":${bytes.size},"role":"chat"}"""
            val legacy = OmnixModelRegistry.reserve(directory.path, spec)
            val reservation = OmnixModelRegistry.reserve(directory.path, spec, "android-worker")
            val id = Regex("\"id\":\"([a-f0-9-]+)\"").find(reservation)!!.groupValues[1]
            assertFalse(OmnixModelRegistry.pending(directory.path).contains(id))
            assertTrue(OmnixModelRegistry.pending(directory.path, "android-worker").contains(id))
            assertFalse(OmnixModelRegistry.pending(directory.path, "another-host").contains(id))
            assertThrows(IllegalStateException::class.java) { OmnixModelRegistry.complete(directory.path, id) }
            assertTrue(OmnixModelRegistry.pending(directory.path, "android-worker").contains(id))
            directory.resolve(".transfer-$id").resolve("fixture.litertlm").writeBytes(bytes)
            assertTrue(OmnixModelRegistry.complete(directory.path, id).contains(digest))
            assertTrue(OmnixModelRegistry.list(directory.path).contains(digest))
            assertEquals("[]", OmnixModelRegistry.pending(directory.path, "android-worker"))
            assertTrue(legacy.contains("fixture.litertlm"))
        } finally { directory.deleteRecursively() }
    }
}
