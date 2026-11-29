package xyz.omniecosystem.omnix

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class NativeNexusJniTest {
    @get:Rule val temporary = TemporaryFolder()

    @Before fun requireNexusLibrary() {
        assumeTrue(System.getProperty("omnix.native.library") != null)
        assumeTrue(OmnixNexus.isAvailable())
    }

    @Test fun persistsIdentityAndRefusesReplacement() {
        val directory = temporary.newFolder("identity")
        val nexus = OmnixNexus(directory)
        assertThrows(IllegalStateException::class.java) { nexus.publicKey() }
        val publicKey = nexus.createIdentity()
        assertTrue(publicKey.matches(Regex("[0-9a-f]{64}")))
        assertThrows(IllegalStateException::class.java) { nexus.createIdentity() }
        assertEquals(publicKey, OmnixNexus(directory).publicKey())
    }

    @Test fun refusesPlainHttpAndInvalidCertificateThroughJni() {
        val nexus = OmnixNexus(temporary.newFolder("identity"))
        val invalidCa = "not a certificate".toByteArray()
        val plainHttp = assertThrows(IllegalStateException::class.java) {
            nexus.sendText("http://127.0.0.1", "Question", invalidCa)
        }
        assertEquals("a paired certificate requires HTTPS", plainHttp.message)
        val invalidPem = assertThrows(IllegalStateException::class.java) {
            nexus.sendText("https://127.0.0.1", "Question", invalidCa)
        }
        assertEquals("invalid paired certificate authority", invalidPem.message)
    }
}
