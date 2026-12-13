package it.lucamaiolini.aicharaplay.companion.security

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PrivateLanPolicyTest {

    @Test
    fun acceptsOnlyPrivateLanAndEmulatorBridgeAddresses() {
        assertTrue(PrivateLanPolicy.isPrivateLanHost("192.168.1.42"))
        assertTrue(PrivateLanPolicy.isPrivateLanHost("10.0.2.2"))
        assertTrue(PrivateLanPolicy.isPrivateLanHost("172.16.0.10"))
        assertTrue(PrivateLanPolicy.isPrivateLanHost("172.31.255.254"))
        assertTrue(PrivateLanPolicy.isPrivateLanHost("fd00::1"))

        assertFalse(PrivateLanPolicy.isPrivateLanHost("8.8.8.8"))
        assertFalse(PrivateLanPolicy.isPrivateLanHost("172.32.0.1"))
        assertFalse(PrivateLanPolicy.isPrivateLanHost("169.254.1.10"))
        assertFalse(PrivateLanPolicy.isPrivateLanHost("127.0.0.1"))
        assertFalse(PrivateLanPolicy.isPrivateLanHost("example.com"))
    }

    @Test
    fun parsesQrUriAndManualEndpointWithoutPin() {
        val fromQr = PrivateLanPolicy.parseEndpointInput("aicp://pair?host=192.168.1.50&port=8780&v=2")
        assertNotNull(fromQr)
        assertEquals("192.168.1.50", fromQr?.host)
        assertEquals(8780, fromQr?.port)

        val fromEmulator = PrivateLanPolicy.parseEndpointInput("10.0.2.2:18780")
        assertNotNull(fromEmulator)
        assertEquals("http://10.0.2.2:18780", fromEmulator?.baseUrl)

        assertNull(PrivateLanPolicy.parseEndpointInput("https://example.com:8780"))
        assertNull(PrivateLanPolicy.parseEndpointInput("aicp://pair?host=8.8.8.8&port=8780"))
        assertNull(PrivateLanPolicy.parseEndpointInput("192.168.1.50:80"))
    }
}
