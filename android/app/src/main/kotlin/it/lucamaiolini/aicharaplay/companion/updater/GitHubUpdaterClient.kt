package it.lucamaiolini.aicharaplay.companion.updater

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.job
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.net.ConnectException
import java.net.SocketTimeoutException
import java.net.URI
import java.net.UnknownHostException
import java.util.concurrent.TimeUnit

data class UpdateCheckResult(
    val latestRelease: AndroidReleaseInfo?,
    val updateAvailable: Boolean,
    val message: String
)

data class DownloadProgress(
    val percent: Int,
    val downloadedBytes: Long,
    val totalBytes: Long,
    val speedBytesPerSec: Double,
    val etaSeconds: Long?
)

/**
 * Client HTTPS dedicato esclusivamente a GitHub Releases (`Blackstar90210/AI-Chara-Play`).
 * Viene invocato SOLO su iniziativa esplicita dell'utente. Non condivide stato né cookie con `LanApiClient`.
 * Ogni hop di redirect viene validato manualmente contro l'allowlist HTTPS ufficiale GitHub.
 */
class GitHubUpdaterClient {

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    private val httpClient: OkHttpClient = OkHttpClient.Builder()
        .followRedirects(false)
        .followSslRedirects(false)
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(45, TimeUnit.SECONDS)
        .writeTimeout(15, TimeUnit.SECONDS)
        .callTimeout(300, TimeUnit.SECONDS)
        .build()

    private fun friendlyNetworkError(e: Exception, fallback: String): IOException {
        return when (e) {
            is UnknownHostException -> IOException(
                "Impossibile raggiungere GitHub: controlla la connessione Internet dello smartphone."
            )
            is SocketTimeoutException -> IOException(
                "Tempo scaduto durante la connessione a GitHub. Riprova tra poco."
            )
            is ConnectException -> IOException(
                "Connessione a GitHub rifiutata o non disponibile al momento."
            )
            is SerializationException -> IOException(
                "Risposta JSON ricevuta da GitHub non riconosciuta."
            )
            is IOException -> e
            else -> IOException(fallback)
        }
    }

    suspend fun checkForUpdates(
        currentVersion: String,
        includePrereleases: Boolean
    ): UpdateCheckResult = withContext(Dispatchers.IO) {
        val releasesUrl = GitHubUpdatePolicy.GITHUB_RELEASES_API_URL
        if (!GitHubUpdatePolicy.isAllowedApiUrl(releasesUrl)) {
            throw IOException("Indirizzo API GitHub non autorizzato.")
        }

        val request = Request.Builder()
            .url(releasesUrl)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "AI-Chara-Play-Android/$currentVersion")
            .get()
            .build()

        try {
            httpClient.newCall(request).execute().use { resp ->
                when (resp.code) {
                    404 -> throw IOException(
                        "Repository GitHub non raggiungibile pubblicamente (404)."
                    )
                    403 -> {
                        val remaining = resp.header("X-RateLimit-Remaining")?.trim()
                        val msg = if (remaining == "0") {
                            "Limite richieste GitHub superato temporaneamente (HTTP 403). Riprova tra qualche minuto."
                        } else {
                            "Accesso a GitHub negato temporaneamente (HTTP 403)."
                        }
                        throw IOException(msg)
                    }
                    429 -> throw IOException(
                        "Troppe richieste verso GitHub (HTTP 429). Riprova tra qualche minuto."
                    )
                }
                if (!resp.isSuccessful) {
                    throw IOException("GitHub ha risposto con errore HTTP ${resp.code}.")
                }

                val rawJson = readBodyCapped(resp, GitHubUpdatePolicy.MAX_API_RESPONSE_BYTES)
                    .toString(Charsets.UTF_8)
                val dtoList = json.decodeFromString<List<GitHubReleaseDto>>(rawJson)
                val (best, isNewer) = GitHubUpdatePolicy.selectBestRelease(
                    releases = dtoList,
                    currentVersion = currentVersion,
                    includePrereleases = includePrereleases
                )

                when {
                    best == null -> UpdateCheckResult(
                        latestRelease = null,
                        updateAvailable = false,
                        message = "Nessuna release Android (.apk) compatibile trovata su GitHub."
                    )
                    isNewer -> UpdateCheckResult(
                        latestRelease = best,
                        updateAvailable = true,
                        message = "Disponibile la nuova versione v${best.version}" +
                            if (best.isPrerelease) " (pre-release)." else "."
                    )
                    else -> UpdateCheckResult(
                        latestRelease = best,
                        updateAvailable = false,
                        message = "L'app Android è già aggiornata alla versione più recente (v$currentVersion)."
                    )
                }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            throw friendlyNetworkError(e, "Errore imprevisto durante il controllo aggiornamenti su GitHub.")
        }
    }

    /**
     * Scarica il file `.apk` della release indicata dentro `updatesDir`, verifica obbligatoriamente
     * lo `SHA-256` (dal file `.sha256` e/o dal campo `digest` GitHub) ed elimina subito il file
     * se la verifica fallisce o se il download viene annullato.
     */
    suspend fun downloadAndVerifyApk(
        release: AndroidReleaseInfo,
        updatesDir: File,
        currentVersion: String,
        onVerifying: () -> Unit = {},
        onProgress: (DownloadProgress) -> Unit
    ): Pair<File, String> = withContext(Dispatchers.IO) {
        if (!GitHubUpdatePolicy.isSafeApkFilename(release.apkName)) {
            throw IOException("Nome file APK non valido nella release GitHub.")
        }
        if (!GitHubUpdatePolicy.isAllowedDownloadUrl(release.apkDownloadUrl)) {
            throw IOException("URL di download APK non autorizzato (ammesso solo GitHub HTTPS).")
        }
        if (release.apkSizeBytes > GitHubUpdatePolicy.MAX_APK_BYTES) {
            throw IOException("Il file APK supera la dimensione massima consentita (250 MB).")
        }

        // 1. Recupera lo SHA-256 atteso (obbligatorio!)
        val shaFromAsset = release.sha256DownloadUrl?.let { shaUrl ->
            if (!GitHubUpdatePolicy.isAllowedDownloadUrl(shaUrl)) {
                throw IOException("URL del file SHA-256 non autorizzato.")
            }
            executeWithSafeRedirects(shaUrl, currentVersion) { resp ->
                if (!resp.isSuccessful) {
                    throw IOException("Impossibile scaricare il checksum SHA-256 (HTTP ${resp.code}).")
                }
                val text = readBodyCapped(resp, GitHubUpdatePolicy.MAX_SHA256_ASSET_BYTES)
                    .toString(Charsets.UTF_8)
                GitHubUpdatePolicy.parseSha256Hex(text)
                    ?: throw IOException("Formato del file checksum SHA-256 non valido.")
            }
        }

        val shaInline = release.expectedSha256?.let { GitHubUpdatePolicy.parseSha256Hex(it) }
        if (shaFromAsset != null && shaInline != null && !shaFromAsset.equals(shaInline, ignoreCase = true)) {
            throw IOException("Incoerenza di sicurezza tra il checksum SHA-256 e i metadati GitHub.")
        }
        val expectedSha256 = shaFromAsset ?: shaInline
            ?: throw IOException("La release non include un checksum SHA-256 verificabile: aggiornamento bloccato per sicurezza.")

        // 2. Prepara la cartella cache/updates pulita (rimuove eventuali residui vecchi)
        if (!updatesDir.exists()) {
            updatesDir.mkdirs()
        }
        cleanOldFiles(updatesDir)

        val partFile = File(updatesDir, "${release.apkName}.part")
        val finalFile = File(updatesDir, release.apkName)

        val callContext = currentCoroutineContext()
        val cancelJob = callContext.job
        try {
            // 3. Download streaming con validazione di ogni redirect e tetto di byte
            executeWithSafeRedirects(release.apkDownloadUrl, currentVersion, cancelJob) { resp ->
                if (!resp.isSuccessful) {
                    throw IOException("Download APK fallito (HTTP ${resp.code}).")
                }
                val body = resp.body ?: throw IOException("Risposta download APK vuota.")
                val headerTotal = body.contentLength().takeIf { it > 0L } ?: release.apkSizeBytes
                if (headerTotal > GitHubUpdatePolicy.MAX_APK_BYTES) {
                    throw IOException("Il file APK supera il limite massimo di 250 MB.")
                }

                val startedNs = System.nanoTime()
                var lastEmitNs = 0L
                var downloaded = 0L

                body.byteStream().buffered(64 * 1024).use { input ->
                    partFile.outputStream().buffered(64 * 1024).use { output ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            callContext.ensureActive()
                            val read = input.read(buffer)
                            if (read <= 0) break
                            downloaded += read.toLong()
                            if (downloaded > GitHubUpdatePolicy.MAX_APK_BYTES) {
                                throw IOException("Download interrotto: superato il limite massimo di 250 MB.")
                            }
                            output.write(buffer, 0, read)

                            val nowNs = System.nanoTime()
                            if (nowNs - lastEmitNs >= 180_000_000L || (headerTotal > 0L && downloaded >= headerTotal)) {
                                lastEmitNs = nowNs
                                val elapsedSec = ((nowNs - startedNs).toDouble() / 1_000_000_000.0).coerceAtLeast(0.05)
                                val speed = downloaded.toDouble() / elapsedSec
                                val percent = if (headerTotal > 0L) {
                                    ((downloaded * 100L) / headerTotal).toInt().coerceIn(0, 99)
                                } else {
                                    0
                                }
                                val eta = if (headerTotal > downloaded) {
                                    GitHubUpdatePolicy.computeEtaSeconds(headerTotal - downloaded, speed)
                                } else {
                                    null
                                }
                                onProgress(
                                    DownloadProgress(
                                        percent = percent,
                                        downloadedBytes = downloaded,
                                        totalBytes = headerTotal,
                                        speedBytesPerSec = speed,
                                        etaSeconds = eta
                                    )
                                )
                            }
                        }
                        output.flush()
                    }
                }
            }

            // 4. Verifica obbligatoria SHA-256
            currentCoroutineContext().ensureActive()
            onVerifying()
            val actualSha256 = GitHubUpdatePolicy.computeFileSha256(partFile)
            if (!actualSha256.equals(expectedSha256, ignoreCase = true)) {
                partFile.delete()
                throw IOException(
                    "Verifica di integrità SHA-256 fallita: il file scaricato è stato eliminato per sicurezza."
                )
            }

            if (finalFile.exists()) finalFile.delete()
            if (!partFile.renameTo(finalFile)) {
                partFile.copyTo(finalFile, overwrite = true)
                partFile.delete()
            }

            Pair(finalFile, actualSha256)
        } catch (e: CancellationException) {
            partFile.delete()
            finalFile.delete()
            throw e
        } catch (e: Exception) {
            partFile.delete()
            finalFile.delete()
            throw friendlyNetworkError(e, "Errore durante il download dell'aggiornamento da GitHub.")
        }
    }

    fun cleanOldFiles(updatesDir: File) {
        if (!updatesDir.isDirectory) return
        updatesDir.listFiles()?.forEach { child ->
            if (child.isFile) {
                runCatching { child.delete() }
            }
        }
    }

    private fun <T> executeWithSafeRedirects(
        startUrl: String,
        currentVersion: String,
        cancelJob: kotlinx.coroutines.Job? = null,
        block: (Response) -> T
    ): T {
        var currentUrl = startUrl
        for (hop in 0..GitHubUpdatePolicy.MAX_REDIRECTS) {
            if (!GitHubUpdatePolicy.isAllowedDownloadUrl(currentUrl)) {
                throw IOException("Redirect bloccato: dominio esterno non autorizzato.")
            }
            val req = Request.Builder()
                .url(currentUrl)
                .header("User-Agent", "AI-Chara-Play-Android/$currentVersion")
                .get()
                .build()

            val call = httpClient.newCall(req)
            val cancelHandle = cancelJob?.invokeOnCompletion { cause ->
                if (cause != null) {
                    call.cancel()
                }
            }
            try {
                val resp = call.execute()
                if (resp.code in listOf(301, 302, 303, 307, 308)) {
                    val location = resp.header("Location")?.trim().orEmpty()
                    resp.close()
                    if (location.isEmpty()) {
                        throw IOException("Redirect GitHub privo di destinazione.")
                    }
                    val resolved = runCatching { URI(currentUrl).resolve(location).toString() }
                        .getOrElse { throw IOException("Indirizzo di redirect GitHub non valido.") }
                    if (!GitHubUpdatePolicy.isAllowedDownloadUrl(resolved)) {
                        throw IOException("Redirect bloccato verso origine non fidata.")
                    }
                    currentUrl = resolved
                    continue
                }

                resp.use { return block(it) }
            } finally {
                cancelHandle?.dispose()
            }
        }
        throw IOException("Troppi redirect consecutivi durante il download da GitHub.")
    }

    private fun readBodyCapped(resp: Response, maxBytes: Long): ByteArray {
        val body = resp.body ?: throw IOException("Risposta vuota da GitHub.")
        val declared = body.contentLength()
        if (declared > maxBytes) {
            throw IOException("Risposta GitHub troppo grande (superato limite di sicurezza).")
        }
        val out = ByteArrayOutputStream()
        body.byteStream().use { input ->
            val buf = ByteArray(16 * 1024)
            var total = 0L
            while (true) {
                val read = input.read(buf)
                if (read <= 0) break
                total += read.toLong()
                if (total > maxBytes) {
                    throw IOException("Risposta GitHub troppo grande (superato limite di sicurezza).")
                }
                out.write(buf, 0, read)
            }
        }
        return out.toByteArray()
    }
}
