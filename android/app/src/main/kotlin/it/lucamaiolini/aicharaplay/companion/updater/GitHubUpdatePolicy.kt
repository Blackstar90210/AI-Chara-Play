package it.lucamaiolini.aicharaplay.companion.updater

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.io.File
import java.net.URI
import java.security.MessageDigest
import kotlin.math.max

/**
 * Policy di sicurezza e helper puri per gli aggiornamenti diretti da GitHub Releases.
 * L'app LAN resta isolata in `LanApiClient` / `PrivateLanPolicy`; qui vengono consentiti
 * esclusivamente gli host ufficiali GitHub in HTTPS (porta 443, nessuna credenziale nell'URL).
 */
object GitHubUpdatePolicy {
    const val GITHUB_REPO = "Blackstar90210/AI-Chara-Play"
    const val GITHUB_RELEASES_API_URL =
        "https://api.github.com/repos/$GITHUB_REPO/releases?per_page=15"
    const val GITHUB_RELEASES_WEB_URL =
        "https://github.com/$GITHUB_REPO/releases"

    const val MAX_API_RESPONSE_BYTES: Long = 2L * 1024L * 1024L
    const val MAX_APK_BYTES: Long = 250L * 1024L * 1024L
    const val MAX_SHA256_ASSET_BYTES: Long = 64L * 1024L
    const val MAX_REDIRECTS: Int = 5

    private val ALLOWED_API_HOSTS = setOf("api.github.com")
    private val ALLOWED_DOWNLOAD_HOSTS = setOf(
        "github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "github-releases.githubusercontent.com"
    )

    private val SHA256_HEX_REGEX = Regex("(?i)^[0-9a-f]{64}(?:\\s|$)")
    private val SAFE_FILENAME_REGEX = Regex("^[A-Za-z0-9._-]+$")

    fun isAllowedApiUrl(rawUrl: String): Boolean =
        isAllowedHttpsUrl(rawUrl, ALLOWED_API_HOSTS)

    fun isAllowedDownloadUrl(rawUrl: String): Boolean {
        if (!isAllowedHttpsUrl(rawUrl, ALLOWED_DOWNLOAD_HOSTS)) return false
        return runCatching {
            val uri = URI(rawUrl.trim())
            val host = uri.host?.lowercase() ?: return@runCatching false
            if (host == "github.com") {
                val path = uri.rawPath.orEmpty()
                path.startsWith("/$GITHUB_REPO/releases/", ignoreCase = true)
            } else {
                true
            }
        }.getOrDefault(false)
    }

    private fun isAllowedHttpsUrl(rawUrl: String, allowedHosts: Set<String>): Boolean {
        val trimmed = rawUrl.trim()
        if (trimmed.isEmpty()) return false
        return runCatching {
            val uri = URI(trimmed)
            val scheme = uri.scheme?.lowercase() ?: return@runCatching false
            if (scheme != "https") return@runCatching false
            if (uri.userInfo != null) return@runCatching false
            if (uri.port != -1 && uri.port != 443) return@runCatching false
            val host = uri.host?.lowercase() ?: return@runCatching false
            allowedHosts.contains(host)
        }.getOrDefault(false)
    }

    /**
     * Valida il nome di un asset `.apk` scaricabile, impedendo path traversal o caratteri ambigui.
     */
    fun isSafeApkFilename(rawName: String): Boolean {
        val name = rawName.trim()
        if (name.isEmpty() || name.length > 160) return false
        if (name.contains("..") || name.contains('/') || name.contains('\\')) return false
        if (!name.lowercase().endsWith(".apk")) return false
        return SAFE_FILENAME_REGEX.matches(name)
    }

    fun stripVersionPrefix(raw: String): String =
        raw.trim().removePrefix("v").removePrefix("V").trim()

    /**
     * Estrae un digest SHA-256 esadecimale (64 caratteri) da un file `.sha256` o da `digest: "sha256:..."`.
     */
    fun parseSha256Hex(raw: String): String? {
        val cleaned = raw.trim().removePrefix("sha256:").removePrefix("SHA256:").trim()
        val firstLine = cleaned.lineSequence().firstOrNull()?.trim().orEmpty()
        if (firstLine.isEmpty()) return null
        val match = SHA256_HEX_REGEX.find(firstLine) ?: return null
        return match.value.trim().take(64).lowercase()
    }

    fun computeFileSha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().buffered(64 * 1024).use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val read = input.read(buffer)
                if (read <= 0) break
                digest.update(buffer, 0, read)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /**
     * Calcola il tempo stimato rimanente (in secondi), restituendo `null` se velocità troppo bassa.
     */
    fun computeEtaSeconds(remainingBytes: Long, bytesPerSecond: Double): Long? {
        if (remainingBytes <= 0L || !bytesPerSecond.isFinite() || bytesPerSecond < 1024.0) {
            return null
        }
        return max(1L, (remainingBytes.toDouble() / bytesPerSecond).toLong())
    }

    fun formatEta(etaSeconds: Long?): String {
        val sec = etaSeconds ?: return "calcolo…"
        if (sec < 60L) return "${sec}s"
        val minutes = sec / 60L
        val remSec = sec % 60L
        if (minutes < 60L) {
            return if (remSec > 0L) "${minutes} min ${remSec}s" else "${minutes} min"
        }
        val hours = minutes / 60L
        val remMin = minutes % 60L
        return if (remMin > 0L) "${hours} h ${remMin} min" else "${hours} h"
    }

    /**
     * Confronta due versioni SemVer (con supporto completo alle pre-release: `alpha.1` < `alpha.2` < `rc.1` < stabile).
     * Restituisce > 0 se `a > b`, < 0 se `a < b`, 0 se uguali.
     */
    fun compareSemVer(a: String, b: String): Int {
        val pa = parseSemVer(a) ?: return 0
        val pb = parseSemVer(b) ?: return 0
        if (pa.major != pb.major) return pa.major.compareTo(pb.major)
        if (pa.minor != pb.minor) return pa.minor.compareTo(pb.minor)
        if (pa.patch != pb.patch) return pa.patch.compareTo(pb.patch)

        val preA = pa.prerelease
        val preB = pb.prerelease
        if (preA.isEmpty() && preB.isEmpty()) return 0
        if (preA.isEmpty()) return 1 // stabile > pre-release
        if (preB.isEmpty()) return -1

        val len = max(preA.size, preB.size)
        for (i in 0 until len) {
            val idA = preA.getOrNull(i) ?: return -1
            val idB = preB.getOrNull(i) ?: return 1
            val numA = idA.toLongOrNull()
            val numB = idB.toLongOrNull()
            val cmp = when {
                numA != null && numB != null -> numA.compareTo(numB)
                numA != null -> -1 // numerico < alfanumerico
                numB != null -> 1
                else -> idA.compareTo(idB)
            }
            if (cmp != 0) return cmp
        }
        return 0
    }

    private data class ParsedSemVer(
        val major: Long,
        val minor: Long,
        val patch: Long,
        val prerelease: List<String>
    )

    private fun parseSemVer(raw: String): ParsedSemVer? {
        val clean = stripVersionPrefix(raw).substringBefore('+').trim()
        if (clean.isEmpty()) return null
        val coreAndPre = clean.split('-', limit = 2)
        val coreParts = coreAndPre[0].split('.')
        val major = coreParts.getOrNull(0)?.toLongOrNull() ?: return null
        val minor = if (coreParts.size >= 2) {
            coreParts[1].toLongOrNull() ?: return null
        } else {
            0L
        }
        val patch = if (coreParts.size >= 3) {
            coreParts[2].toLongOrNull() ?: return null
        } else {
            0L
        }
        val pre = if (coreAndPre.size > 1 && coreAndPre[1].isNotBlank()) {
            coreAndPre[1].split('.').map { it.trim().lowercase() }.filter { it.isNotEmpty() }
        } else {
            emptyList()
        }
        return ParsedSemVer(major, minor, patch, pre)
    }

    /**
     * Seleziona la migliore release contenente un `.apk` sicuro e più recente della versione corrente.
     * - Se l'utente è già su una pre-release (`alpha`/`rc`), considera anche le pre-release più recenti.
     * - Se l'utente è su una release stabile, considera le release stabili (oppure, se richiesto, anche le pre-release).
     */
    fun selectBestRelease(
        releases: List<GitHubReleaseDto>,
        currentVersion: String,
        includePrereleases: Boolean = stripVersionPrefix(currentVersion).contains('-')
    ): Pair<AndroidReleaseInfo?, Boolean> {
        val parsed = releases
            .filter { !it.draft }
            .mapNotNull { dto -> toAndroidReleaseInfo(dto) }
            .filter { includePrereleases || !it.isPrerelease }
            .sortedWith { a, b -> compareSemVer(b.version, a.version) }

        val best = parsed.firstOrNull() ?: return Pair(null, false)
        val isNewer = compareSemVer(best.version, currentVersion) > 0
        return Pair(best, isNewer)
    }

    fun toAndroidReleaseInfo(dto: GitHubReleaseDto): AndroidReleaseInfo? {
        val apkAsset = dto.assets.firstOrNull { asset ->
            isSafeApkFilename(asset.name) && isAllowedDownloadUrl(asset.browserDownloadUrl)
        } ?: return null

        val shaAsset = dto.assets.firstOrNull { asset ->
            asset.name.equals("${apkAsset.name}.sha256", ignoreCase = true) &&
                isAllowedDownloadUrl(asset.browserDownloadUrl)
        }

        val inlineSha = dto.digestOrAssetSha256(apkAsset)
        val cleanVer = stripVersionPrefix(dto.tagName)
        if (cleanVer.isEmpty() || parseSemVer(cleanVer) == null) return null

        val htmlUrl = dto.htmlUrl?.takeIf { isAllowedDownloadUrl(it) } ?: GITHUB_RELEASES_WEB_URL
        val highlights = extractHighlights(dto.body.orEmpty())

        return AndroidReleaseInfo(
            tagName = dto.tagName.trim(),
            version = cleanVer,
            title = dto.name?.takeIf { it.isNotBlank() } ?: dto.tagName.trim(),
            publishedAt = dto.publishedAt?.take(10).orEmpty(),
            isPrerelease = dto.prerelease || cleanVer.contains('-'),
            htmlUrl = htmlUrl,
            apkName = apkAsset.name.trim(),
            apkSizeBytes = apkAsset.size.coerceAtLeast(0L),
            apkDownloadUrl = apkAsset.browserDownloadUrl.trim(),
            sha256DownloadUrl = shaAsset?.browserDownloadUrl?.trim(),
            expectedSha256 = inlineSha,
            notesPreview = highlights
        )
    }

    private fun GitHubReleaseDto.digestOrAssetSha256(asset: GitHubAssetDto): String? =
        asset.digest?.let { parseSha256Hex(it) }

    private fun extractHighlights(body: String): List<String> {
        if (body.isBlank()) return emptyList()
        return body.lineSequence()
            .map { it.trim() }
            .filter { it.startsWith("- ") || it.startsWith("* ") }
            .map { line ->
                line.removePrefix("- ").removePrefix("* ")
                    .replace("**", "")
                    .replace("`", "")
                    .trim()
            }
            .filter { it.isNotEmpty() }
            .take(5)
            .toList()
    }
}

@Serializable
data class GitHubReleaseDto(
    @SerialName("tag_name") val tagName: String = "",
    val name: String? = null,
    val body: String? = null,
    val draft: Boolean = false,
    val prerelease: Boolean = false,
    @SerialName("published_at") val publishedAt: String? = null,
    @SerialName("html_url") val htmlUrl: String? = null,
    val assets: List<GitHubAssetDto> = emptyList()
)

@Serializable
data class GitHubAssetDto(
    val name: String = "",
    val size: Long = 0L,
    @SerialName("browser_download_url") val browserDownloadUrl: String = "",
    val digest: String? = null
)

data class AndroidReleaseInfo(
    val tagName: String,
    val version: String,
    val title: String,
    val publishedAt: String,
    val isPrerelease: Boolean,
    val htmlUrl: String,
    val apkName: String,
    val apkSizeBytes: Long,
    val apkDownloadUrl: String,
    val sha256DownloadUrl: String?,
    val expectedSha256: String?,
    val notesPreview: List<String>
)

enum class AppUpdateStatus {
    IDLE,
    CHECKING,
    UP_TO_DATE,
    UPDATE_AVAILABLE,
    DOWNLOADING,
    VERIFYING,
    READY_TO_INSTALL,
    PERMISSION_REQUIRED,
    ERROR
}

data class AppUpdateUiState(
    val status: AppUpdateStatus = AppUpdateStatus.IDLE,
    val message: String = "Premi «Controlla su GitHub» per verificare se esiste una versione più recente dell'app Android.",
    val includePrereleases: Boolean = false,
    val latestRelease: AndroidReleaseInfo? = null,
    val updateAvailable: Boolean = false,
    val downloadPercent: Int = 0,
    val downloadedMb: Double = 0.0,
    val totalMb: Double = 0.0,
    val speedMbPerSec: Double = 0.0,
    val etaSeconds: Long? = null,
    val downloadedApkPath: String? = null,
    val verifiedSha256: String? = null,
    val lastCheckedAtLabel: String? = null
)
