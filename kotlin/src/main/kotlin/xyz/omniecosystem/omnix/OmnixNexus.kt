package xyz.omniecosystem.omnix

import java.io.File

data class NexusTextReply(val taskId: String?, val texts: List<String>)
data class NexusPairingStatus(val code: String, val approved: Boolean)

/** Worker-thread client for a paired Nexus receiver. Use an app-private identity directory. */
class OmnixNexus(private val identityDirectory: File) {
    init {
        require(identityDirectory.isAbsolute) { "Nexus identity directory must be absolute" }
        check(isAvailable()) { "Omnix was built without Nexus JNI" }
    }

    /** Creates a new signing identity once and returns only the public key. */
    fun createIdentity(): String = NativeBindings.nexusIdentity(identityDirectory.path, create = true)

    fun publicKey(): String = NativeBindings.nexusIdentity(identityDirectory.path, create = false)

    /** Requests or checks enrollment using the short-lived secret from the receiver's QR. */
    fun requestPairing(httpsOrigin: String, invite: String, trustedCaPem: ByteArray): NexusPairingStatus {
        val (code, approved) = NativeBindings.nexusPair(identityDirectory.path, httpsOrigin, invite, trustedCaPem).split(':')
        return NexusPairingStatus(code, approved.toBooleanStrict())
    }

    /** The host must authenticate the receiver CA out of band before calling this method. */
    fun sendText(httpsOrigin: String, question: String, trustedCaPem: ByteArray): NexusTextReply {
        return send(httpsOrigin, question, trustedCaPem, null)
    }

    /** Receives model text on the calling worker thread. Return false to stop receiving updates. */
    fun streamText(httpsOrigin: String, question: String, trustedCaPem: ByteArray, update: (String) -> Boolean): NexusTextReply {
        return send(httpsOrigin, question, trustedCaPem, NativeEventCallback { _, text -> update(checkNotNull(text)) })
    }

    private fun send(httpsOrigin: String, question: String, trustedCaPem: ByteArray, callback: NativeEventCallback?): NexusTextReply {
        val reply = NativeBindings.nexusSendText(identityDirectory.path, httpsOrigin, question, trustedCaPem, callback)
        return NexusTextReply(reply.first(), reply.drop(1).map { checkNotNull(it) })
    }

    companion object {
        fun isAvailable(): Boolean = NativeBindings.capabilities() and 8 != 0

        /** Loads the native host and checks whether it supports the durable Matter journal. */
        fun hasMatterPairingStore(): Boolean = NativeBindings.capabilities() and 16 != 0
    }
}
