package it.lucamaiolini.aicharaplay.companion.security

import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress
import java.net.URI

/** Il PC di casa: indirizzo e impronta del suo certificato, che lo rende riconoscibile. */
data class LanEndpoint(
    val host: String,
    val port: Int,
    val fingerprint: String = ""
) {
    val baseUrl: String
        get() = if (host.contains(":")) "https://[$host]:$port" else "https://$host:$port"

    /** Le stesse cinque quartine che il PC mostra in Quinte, Telefono, Senza fotocamera. */
    val securityCode: String
        get() = fingerprint.take(20).uppercase().chunked(4).joinToString(" ")
}

/**
 * Policy di sicurezza: consente esclusivamente reti private locali RFC 1918 / IPv6 ULA
 * (incluso 10.0.2.2 dell'emulatore Android). Blocca qualsiasi host o dominio Internet pubblico.
 */
object PrivateLanPolicy {

    fun isPrivateLanHost(rawHost: String): Boolean {
        val host = rawHost.trim().trimStart('[').trimEnd(']')
        if (host.isEmpty()) return false

        // Non accettare nomi DNS esterni o ambigui: deve essere un IP letterale privato.
        if (!isLiteralIpAddress(host)) return false

        return try {
            val addr = InetAddress.getByName(host)
            when (addr) {
                is Inet4Address -> isPrivateLanIpv4(addr)
                is Inet6Address -> isPrivateLanIpv6(addr)
                else -> false
            }
        } catch (_: Exception) {
            false
        }
    }

    private fun isLiteralIpAddress(host: String): Boolean {
        val parts = host.split('.')
        if (parts.size == 4 && parts.all { p -> p.toIntOrNull()?.let { it in 0..255 } == true }) {
            return true
        }
        return host.contains(':') && host.all { ch -> ch.isDigit() || ch in 'a'..'f' || ch in 'A'..'F' || ch == ':' }
    }

    private fun isPrivateLanIpv4(addr: Inet4Address): Boolean {
        if (addr.isLoopbackAddress || addr.isLinkLocalAddress || addr.isMulticastAddress || addr.isAnyLocalAddress) {
            return false
        }
        val b = addr.address
        val first = b[0].toInt() and 0xFF
        val second = b[1].toInt() and 0xFF
        return first == 10 ||
            (first == 172 && second in 16..31) ||
            (first == 192 && second == 168)
    }

    private fun isPrivateLanIpv6(addr: Inet6Address): Boolean {
        if (addr.isLoopbackAddress || addr.isLinkLocalAddress || addr.isMulticastAddress || addr.isAnyLocalAddress) {
            return false
        }
        val first = addr.address[0].toInt() and 0xFF
        return (first and 0xFE) == 0xFC
    }

    fun isFingerprint(value: String): Boolean = value.length == 64 && value.all { it in '0'..'9' || it in 'a'..'f' }

    fun parseEndpointInput(rawInput: String): LanEndpoint? {
        val raw = rawInput.trim()
        if (raw.isEmpty()) return null

        // Formato QR ufficiale: aicp://pair?host=192.168.1.42&port=8780&v=3&k=<impronta SHA-256>
        if (raw.startsWith("aicp://", ignoreCase = true)) {
            return runCatching {
                val uri = URI(raw)
                val query = uri.rawQuery ?: return@runCatching null
                val params = query.split("&").mapNotNull { kv ->
                    val idx = kv.indexOf('=')
                    if (idx <= 0) null else kv.substring(0, idx) to kv.substring(idx + 1)
                }.toMap()
                val host = params["host"]?.trim().orEmpty()
                val port = params["port"]?.toIntOrNull() ?: return@runCatching null
                val key = params["k"]?.lowercase().orEmpty()
                if (key.isNotEmpty() && !isFingerprint(key)) return@runCatching null
                if (port !in 1024..65535 || !isPrivateLanHost(host)) null else LanEndpoint(host, port, key)
            }.getOrNull()
        }

        // Formato https://IP:PORT o IP:PORT
        val normalized = if (raw.contains("://")) raw else "https://$raw"
        return runCatching {
            val uri = URI(normalized)
            if (!uri.scheme.equals("https", ignoreCase = true)) return@runCatching null
            val host = uri.host?.trim()?.trimStart('[')?.trimEnd(']').orEmpty()
            val port = if (uri.port > 0) uri.port else 8780
            if (port !in 1024..65535 || !isPrivateLanHost(host)) null else LanEndpoint(host, port)
        }.getOrNull()
    }
}
