package it.lucamaiolini.aicharaplay.companion.security

import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.X509TrustManager

/** Il certificato presentato non è quello del PC collegato. */
class WrongPcException : CertificateException("Impronta del certificato diversa da quella del PC collegato.")

/**
 * Il PC di casa firma da sé il proprio certificato, quindi nessuna autorità lo garantisce:
 * vale solo quello la cui impronta è arrivata dal QR o è stata confrontata a mano.
 */
class PinnedTrustManager(private val expected: String) : X509TrustManager {
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val leaf = chain?.firstOrNull() ?: throw CertificateException("Nessun certificato ricevuto.")
        if (!MessageDigest.isEqual(fingerprintOf(leaf).toByteArray(), expected.toByteArray())) throw WrongPcException()
    }

    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
        throw CertificateException("Non previsto.")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

fun fingerprintOf(certificate: X509Certificate): String =
    MessageDigest.getInstance("SHA-256").digest(certificate.encoded).joinToString("") { "%02x".format(it) }

fun socketFactoryFor(manager: X509TrustManager): SSLSocketFactory =
    SSLContext.getInstance("TLSv1.3").apply { init(null, arrayOf(manager), null) }.socketFactory

/**
 * Chiede al PC il certificato e chiude subito, senza inviare nulla.
 * L'impronta va poi confrontata a mano con il codice che il PC mostra.
 */
@Throws(IOException::class)
fun readFingerprint(endpoint: LanEndpoint, timeoutMs: Int = 6000): String {
    var seen = ""
    val listener = object : X509TrustManager {
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
            seen = chain?.firstOrNull()?.let(::fingerprintOf) ?: throw CertificateException("Nessun certificato ricevuto.")
        }

        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
            throw CertificateException("Non previsto.")

        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
    }
    Socket().use { plain ->
        plain.connect(InetSocketAddress(endpoint.host, endpoint.port), timeoutMs)
        plain.soTimeout = timeoutMs
        (socketFactoryFor(listener).createSocket(plain, endpoint.host, endpoint.port, true) as SSLSocket).use { it.startHandshake() }
    }
    return seen
}
