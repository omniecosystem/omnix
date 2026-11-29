package xyz.omniecosystem.omnix

import java.io.ByteArrayInputStream
import java.net.Proxy
import java.net.URI
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.Base64
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

/** Worker-thread bootstrap for a QR-authenticated receiver. The request carries no credentials. */
fun fetchNexusReceiverCa(httpsOrigin: String, leafSha256: ByteArray): ByteArray {
    require(leafSha256.size == 32) { "Invalid PC certificate fingerprint" }
    val pin = leafSha256.copyOf()
    val origin = URI.create(httpsOrigin)
    require(origin.scheme == "https" && origin.host != null && origin.userInfo == null &&
        origin.path in listOf("", "/") && origin.rawQuery == null && origin.rawFragment == null
    ) { "Invalid PC HTTPS address" }

    val trust = object : X509TrustManager {
        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()

        override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) {
            throw CertificateException("Client certificates are unavailable")
        }

        override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
            val leaf = chain.firstOrNull() ?: throw CertificateException("PC certificate is missing")
            val fingerprint = MessageDigest.getInstance("SHA-256").digest(leaf.encoded)
            if (!MessageDigest.isEqual(pin, fingerprint)) throw CertificateException("PC certificate does not match the QR code")
            leaf.checkValidity()
        }
    }
    val tls = SSLContext.getInstance("TLS").apply { init(null, arrayOf(trust), null) }
    val connection = origin.resolve("/nexus/ca").toURL().openConnection(Proxy.NO_PROXY) as HttpsURLConnection
    return try {
        connection.sslSocketFactory = tls.socketFactory
        connection.instanceFollowRedirects = false
        connection.connectTimeout = 5000
        connection.readTimeout = 5000
        check(connection.responseCode == 200) { "PC pairing certificate unavailable. Show a new QR code." }
        val leaf = connection.serverCertificates.first() as X509Certificate
        val der = connection.inputStream.use { input ->
            val buffer = ByteArray(4097)
            var length = 0
            while (length < buffer.size) {
                val count = input.read(buffer, length, buffer.size - length)
                if (count < 0) break
                length += count
            }
            check(length in 1..4096) { "Invalid PC pairing certificate" }
            buffer.copyOf(length)
        }
        val ca = CertificateFactory.getInstance("X.509").generateCertificate(ByteArrayInputStream(der)) as X509Certificate
        check(ca.basicConstraints >= 0 && ca.encoded.contentEquals(der) && ca.subjectX500Principal == leaf.issuerX500Principal) {
            "Invalid PC pairing certificate"
        }
        ca.checkValidity()
        leaf.verify(ca.publicKey)
        val body = Base64.getMimeEncoder(64, byteArrayOf(10)).encodeToString(der)
        "-----BEGIN CERTIFICATE-----\n$body\n-----END CERTIFICATE-----\n".toByteArray(Charsets.US_ASCII)
    } finally {
        connection.disconnect()
    }
}
