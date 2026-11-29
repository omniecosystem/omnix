package xyz.omniecosystem.omnix

import java.security.MessageDigest

/** Exclusive local encoder and vector-store lease. Calls block on the host worker. */
class OmnixSemanticIndex(modelPath: String, directory: String, profile: String) : AutoCloseable {
    private var handle = NativeBindings.semanticOpen(modelPath, directory, profile)

    @Synchronized
    fun put(key: String, content: String, images: List<ByteArray>, metadata: String) {
        NativeBindings.semanticPut(active(), pointId(key), key, content, images.toTypedArray(), metadata)
    }

    @Synchronized
    fun remove(key: String) = NativeBindings.semanticRemove(active(), pointId(key), key)

    @Synchronized
    fun search(query: String, limit: Int): String = NativeBindings.semanticSearch(active(), query, limit)

    @Synchronized
    override fun close() {
        if (handle == 0L) return
        NativeBindings.semanticClose(handle)
        handle = 0
    }

    private fun active() = handle.also { check(it != 0L) }

    private fun pointId(key: String): Long {
        val hash = MessageDigest.getInstance("SHA-256").digest(key.toByteArray(Charsets.UTF_8))
        // The existing vector schema uses the leading 15 hex digits (60 bits).
        val prefix = hash.take(8).fold(0UL) { value, byte ->
            (value shl 8) or (byte.toInt() and 255).toULong()
        }
        return (prefix shr 4).toLong()
    }

    companion object {
        /** Opens the SHA-256 subdirectory for the encoder's own embedding profile. */
        fun forModelProfile(modelPath: String, baseDirectory: String): OmnixSemanticIndex =
            OmnixSemanticIndex(modelPath, baseDirectory, "")
    }
}
