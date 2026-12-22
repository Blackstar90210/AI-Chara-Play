package it.lucamaiolini.aicharaplay.companion.security

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

data class SavedLanSession(
    val endpoint: LanEndpoint,
    val sessionToken: String,
    val deviceId: String
)

/** Come si legge: luce della pagina (auto, giorno, notte), carattere e grandezza. */
data class ReaderVisualPrefs(
    val luce: String = "auto",
    val serifFont: Boolean = true,
    val fontSizeSp: Int = 18
)

/**
 * Conserva host, porta e token di sessione cifrati AES-256-GCM tramite Android Keystore.
 * Zero segreti salvati in chiaro, zero log di token o PIN.
 */
class SecureTokenStore(context: Context) {

    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = ks.getKey(KEY_ALIAS, null) as? SecretKey
        if (existing != null) return existing

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    private fun encrypt(plain: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val iv = cipher.iv
        val ciphertext = cipher.doFinal(plain.toByteArray(Charsets.UTF_8))
        val combined = ByteArray(iv.size + ciphertext.size)
        System.arraycopy(iv, 0, combined, 0, iv.size)
        System.arraycopy(ciphertext, 0, combined, iv.size, ciphertext.size)
        return Base64.encodeToString(combined, Base64.NO_WRAP)
    }

    private fun decrypt(encoded: String): String? {
        return runCatching {
            val combined = Base64.decode(encoded, Base64.NO_WRAP)
            if (combined.size <= GCM_IV_LEN) return null
            val iv = combined.copyOfRange(0, GCM_IV_LEN)
            val ciphertext = combined.copyOfRange(GCM_IV_LEN, combined.size)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(ciphertext), Charsets.UTF_8)
        }.getOrNull()
    }

    fun saveSession(session: SavedLanSession) {
        val payload = listOf(session.endpoint.host, session.endpoint.port, session.sessionToken, session.deviceId, session.endpoint.fingerprint)
            .joinToString("\n")
        val enc = encrypt(payload)
        prefs.edit().putString(KEY_SESSION_BLOB, enc).apply()
    }

    fun loadSession(): SavedLanSession? {
        val enc = prefs.getString(KEY_SESSION_BLOB, null) ?: return null
        val plain = decrypt(enc) ?: return null
        val lines = plain.split('\n')
        if (lines.size < 4) return null
        val host = lines[0].trim()
        val port = lines[1].toIntOrNull() ?: return null
        val token = lines[2].trim()
        val deviceId = lines[3].trim()
        if (!PrivateLanPolicy.isPrivateLanHost(host) || port !in 1024..65535 || token.isEmpty()) return null
        val fingerprint = lines.getOrNull(4)?.trim().orEmpty()
        if (!PrivateLanPolicy.isFingerprint(fingerprint)) return null
        return SavedLanSession(LanEndpoint(host, port, fingerprint), token, deviceId)
    }

    /** Un abbinamento fatto prima della cifratura non è più valido: va rifatto una volta. */
    fun hasOutdatedSession(): Boolean = prefs.contains(KEY_SESSION_BLOB) && loadSession() == null

    fun clearSession() {
        prefs.edit().remove(KEY_SESSION_BLOB).remove(KEY_QUEUE_BLOB).apply()
    }

    fun saveLastEndpoint(endpoint: LanEndpoint) {
        prefs.edit()
            .putString(KEY_LAST_HOST, endpoint.host)
            .putInt(KEY_LAST_PORT, endpoint.port)
            .apply()
    }

    fun loadLastEndpoint(): LanEndpoint? {
        val host = prefs.getString(KEY_LAST_HOST, null) ?: return null
        val port = prefs.getInt(KEY_LAST_PORT, 8780)
        return if (PrivateLanPolicy.isPrivateLanHost(host) && port in 1024..65535) {
            LanEndpoint(host, port)
        } else {
            null
        }
    }

    /** I messaggi scritti mentre il PC non c'era restano cifrati finché non partono. */
    fun saveQueue(json: String?) {
        prefs.edit().putString(KEY_QUEUE_BLOB, json?.let(::encrypt)).apply()
    }

    fun loadQueue(): String? = prefs.getString(KEY_QUEUE_BLOB, null)?.let(::decrypt)

    fun saveReaderPrefs(reader: ReaderVisualPrefs) {
        prefs.edit()
            .putString(KEY_LIGHT, reader.luce)
            .putBoolean(KEY_SERIF_FONT, reader.serifFont)
            .putInt(KEY_FONT_SIZE, reader.fontSizeSp.coerceIn(14, 24))
            .apply()
    }

    fun loadReaderPrefs(): ReaderVisualPrefs {
        val luce = prefs.getString(KEY_LIGHT, null)
            ?: if (prefs.contains(KEY_DARK_THEME)) (if (prefs.getBoolean(KEY_DARK_THEME, true)) "notte" else "giorno") else "auto"
        return ReaderVisualPrefs(
            luce = luce,
            serifFont = prefs.getBoolean(KEY_SERIF_FONT, true),
            fontSizeSp = prefs.getInt(KEY_FONT_SIZE, 18).coerceIn(14, 24)
        )
    }

    var autoCurtain: Boolean
        get() = prefs.getBoolean(KEY_AUTO_CURTAIN, true)
        set(value) = prefs.edit().putBoolean(KEY_AUTO_CURTAIN, value).apply()

    var blockScreenshots: Boolean
        get() = prefs.getBoolean(KEY_BLOCK_SCREENSHOTS, true)
        set(value) = prefs.edit().putBoolean(KEY_BLOCK_SCREENSHOTS, value).apply()

    fun saveIncludePrereleases(include: Boolean) {
        prefs.edit().putBoolean(KEY_INCLUDE_PRERELEASES, include).apply()
    }

    fun loadIncludePrereleases(defaultValue: Boolean): Boolean {
        return if (prefs.contains(KEY_INCLUDE_PRERELEASES)) {
            prefs.getBoolean(KEY_INCLUDE_PRERELEASES, defaultValue)
        } else {
            defaultValue
        }
    }

    companion object {
        private const val PREFS_NAME = "aicp_lan_secure_prefs"
        private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        private const val KEY_ALIAS = "aicp_lan_session_aes256"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
        private const val GCM_IV_LEN = 12

        private const val KEY_SESSION_BLOB = "session_blob_v1"
        private const val KEY_QUEUE_BLOB = "queue_blob_v1"
        private const val KEY_LIGHT = "reader_light"
        private const val KEY_AUTO_CURTAIN = "auto_curtain"
        private const val KEY_BLOCK_SCREENSHOTS = "block_screenshots"
        private const val KEY_LAST_HOST = "last_host"
        private const val KEY_LAST_PORT = "last_port"
        private const val KEY_DARK_THEME = "reader_dark_theme"
        private const val KEY_SERIF_FONT = "reader_serif_font"
        private const val KEY_FONT_SIZE = "reader_font_size"
        private const val KEY_INCLUDE_PRERELEASES = "update_include_prereleases"
    }
}
