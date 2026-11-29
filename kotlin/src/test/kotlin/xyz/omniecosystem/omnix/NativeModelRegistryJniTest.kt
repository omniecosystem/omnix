package xyz.omniecosystem.omnix

import java.nio.file.Files
import java.security.MessageDigest
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

class NativeModelRegistryJniTest {
    @Before fun requireNative() = assumeTrue(System.getProperty("omnix.native.library") != null)

    @Test fun adoptsVerifiedLegacyArtifactInPlaceAndListsItWithoutInference() {
        val directory = Files.createTempDirectory("native-models").toFile()
        try {
            val source = directory.resolve("legacy.litertlm")
            val bytes = "LITERTLMfixture".toByteArray()
            source.writeBytes(bytes)
            val root = directory.resolve("models").absolutePath
            assertEquals("[]", OmnixModelRegistry.list(root))
            val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
            val spec = """{"filename":"legacy.litertlm","sha256":"$digest","bytes":${bytes.size},"role":"chat"}"""
            val adopted = OmnixModelRegistry.adopt(root, spec, source.absolutePath)
            assertTrue(adopted.contains(digest))
            assertTrue(OmnixModelRegistry.list(root).contains(digest))
            assertArrayEquals(bytes, source.readBytes())
            assertThrows(IllegalStateException::class.java) { OmnixModelRegistry.adopt(root, spec.replace(digest, "0".repeat(64)), source.absolutePath) }
            assertTrue(OmnixModelRegistry.list(root).contains(digest))
            source.writeBytes(bytes + byteArrayOf(0))
            assertEquals("[]", OmnixModelRegistry.list(root))
        } finally { directory.deleteRecursively() }
    }
}
