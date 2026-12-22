package it.lucamaiolini.aicharaplay.companion.security

import java.io.IOException
import java.net.InetAddress
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class PinnedPcTest {

    private val certificato = HeldCertificate.Builder().commonName("AI Chara-Play").build()
    private val pc = MockWebServer()

    @Before
    fun accendi() {
        pc.useHttps(HandshakeCertificates.Builder().heldCertificate(certificato).build().sslSocketFactory(), false)
        pc.start(InetAddress.getByName("127.0.0.1"), 0)
    }

    @After
    fun spegni() = pc.shutdown()

    private fun chiedi(impronta: String): String {
        val fiducia = PinnedTrustManager(impronta)
        val client = OkHttpClient.Builder().sslSocketFactory(socketFactoryFor(fiducia), fiducia).hostnameVerifier { _, _ -> true }.build()
        val richiesta = Request.Builder().url("https://127.0.0.1:${pc.port}/").header("Authorization", "Bearer segreto").build()
        return client.newCall(richiesta).execute().use { it.body!!.string() }
    }

    @Test
    fun talksOnlyToThePairedPc() {
        pc.enqueue(MockResponse().setBody("ok"))
        assertEquals("ok", chiedi(fingerprintOf(certificato.certificate)))
    }

    @Test
    fun neverSendsAnythingToAnotherPc() {
        pc.enqueue(MockResponse().setBody("impostore"))
        val e = assertThrows(IOException::class.java) { chiedi("00".repeat(32)) }
        assertTrue(generateSequence<Throwable>(e) { it.cause }.any { it is WrongPcException })
        assertEquals(0, pc.requestCount)
    }

    @Test
    fun readsTheFingerprintWithoutSendingRequests() {
        assertEquals(fingerprintOf(certificato.certificate), readFingerprint(LanEndpoint("127.0.0.1", pc.port)))
        assertEquals(0, pc.requestCount)
    }
}
