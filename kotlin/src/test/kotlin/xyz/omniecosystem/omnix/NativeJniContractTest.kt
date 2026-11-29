package xyz.omniecosystem.omnix

import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test

/** Opt-in JVM checks against the actual Rust DLL, with no model or device. */
class NativeJniContractTest {
    @Before fun requireNativeLibrary() { assumeTrue(System.getProperty("omnix.native.library") != null) }
    @Test fun loadsTheActualNativeAbi() { assertEquals(1, OmnixRuntime.verifyAbi()) }
    @Test fun rejectsInvalidRuntimeConfigurationThroughJni() {
        assertThrows(IllegalStateException::class.java) { NativeBindings.create(arrayOf("litertlm"), null, 1, null, null) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.create(emptyArray(), null, 8192, null, null) }
    }
    @Test fun rejectsClosedAndMalformedHandlesThroughEveryControlEntrypoint() {
        assertThrows(IllegalStateException::class.java) { NativeBindings.prepare(-1) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.cancel(Long.MAX_VALUE) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.history(Long.MAX_VALUE) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.restore(Long.MAX_VALUE, "{}") }
        assertThrows(IllegalStateException::class.java) { NativeBindings.open(0, "missing.litertlm", null, 128, false, false, null, false) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.conversationCompaction(Long.MAX_VALUE, true) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.conversationThinking(Long.MAX_VALUE, false) }
        assertThrows(IllegalStateException::class.java) { NativeBindings.streamOrdered(Long.MAX_VALUE, "test", null, null, true, NativeEventCallback { _, _ -> true }) }
        NativeBindings.closeSession(Long.MAX_VALUE)
        NativeBindings.closeEngine(Long.MAX_VALUE)
    }
    @Test fun streamFailurePropagatesAsAJavaExceptionAndLeavesJniUsable() {
        assertThrows(IllegalStateException::class.java) {
            NativeBindings.stream(Long.MAX_VALUE, "Écran 🦀", null, null, NativeEventCallback { _, _ -> fail("Closed session emitted a delta"); true })
        }
        assertEquals(1, NativeBindings.abiVersion())
    }
}
