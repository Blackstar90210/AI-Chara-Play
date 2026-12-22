package it.lucamaiolini.aicharaplay.companion.updater

import android.app.Application
import it.lucamaiolini.aicharaplay.companion.BuildConfig
import it.lucamaiolini.aicharaplay.companion.security.SecureTokenStore
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Aggiornamenti diretti da GitHub Releases: HTTPS e controllo SHA-256 prima di installare. */
class UpdateController(
    private val app: Application,
    private val store: SecureTokenStore,
    private val scope: CoroutineScope
) {
    private val updaterClient = GitHubUpdaterClient()
    private var updateDownloadJob: Job? = null
    private val _ui = MutableStateFlow(
        AppUpdateUiState(
            includePrereleases = store.loadIncludePrereleases(
                GitHubUpdatePolicy.stripVersionPrefix(BuildConfig.VERSION_NAME).contains('-')
            )
        )
    )
    val ui: StateFlow<AppUpdateUiState> = _ui.asStateFlow()

    /** Al ritorno dalle Impostazioni, se il permesso è arrivato l'installazione può proseguire. */
    fun onResumed() {
        val cur = _ui.value
        if (cur.status == AppUpdateStatus.PERMISSION_REQUIRED && !cur.downloadedApkPath.isNullOrBlank() &&
            ApkInstallerHelper.canRequestPackageInstalls(app)
        ) {
            _ui.update {
                it.copy(
                    status = AppUpdateStatus.READY_TO_INSTALL,
                    message = "Permesso concesso. Premi «Installa aggiornamento ora» per completare."
                )
            }
        }
    }

    fun setIncludePrereleases(include: Boolean) {
        store.saveIncludePrereleases(include)
        _ui.update {
            it.copy(
                includePrereleases = include,
                status = AppUpdateStatus.IDLE,
                latestRelease = null,
                updateAvailable = false,
                downloadedApkPath = null,
                verifiedSha256 = null,
                message = if (include) {
                    "Build pre-release abilitate: premi «Controlla su GitHub» per verificare di nuovo."
                } else {
                    "Download pre-release disattivato: premi «Controlla su GitHub» per cercare solo release stabili."
                }
            )
        }
    }

    fun checkForAppUpdates() {
        val currentStatus = _ui.value.status
        if (currentStatus == AppUpdateStatus.CHECKING ||
            currentStatus == AppUpdateStatus.DOWNLOADING ||
            currentStatus == AppUpdateStatus.VERIFYING
        ) {
            return
        }
        val includePre = _ui.value.includePrereleases
        scope.launch {
            _ui.update {
                it.copy(
                    status = AppUpdateStatus.CHECKING,
                    message = "Controllo aggiornamenti su GitHub in corso…"
                )
            }
            try {
                val res = updaterClient.checkForUpdates(
                    currentVersion = BuildConfig.VERSION_NAME,
                    includePrereleases = includePre
                )
                _ui.update {
                    it.copy(
                        status = if (res.updateAvailable) {
                            AppUpdateStatus.UPDATE_AVAILABLE
                        } else {
                            AppUpdateStatus.UP_TO_DATE
                        },
                        latestRelease = res.latestRelease,
                        updateAvailable = res.updateAvailable,
                        message = res.message,
                        downloadPercent = 0,
                        downloadedMb = 0.0,
                        totalMb = (res.latestRelease?.apkSizeBytes ?: 0L).toDouble() / (1024.0 * 1024.0),
                        speedMbPerSec = 0.0,
                        etaSeconds = null,
                        downloadedApkPath = null,
                        verifiedSha256 = null
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.ERROR,
                        message = e.message ?: "Impossibile controllare gli aggiornamenti su GitHub."
                    )
                }
            }
        }
    }

    fun downloadAndInstallAppUpdate() {
        val release = _ui.value.latestRelease ?: return
        if (release.isPrerelease && !_ui.value.includePrereleases) {
            _ui.update {
                it.copy(
                    status = AppUpdateStatus.ERROR,
                    message = "Il download delle build pre-release (alpha / rc) è disattivato."
                )
            }
            return
        }
        if (updateDownloadJob?.isActive == true) return
        val updatesDir = ApkInstallerHelper.updatesCacheDir(app)

        updateDownloadJob = scope.launch {
            _ui.update {
                it.copy(
                    status = AppUpdateStatus.DOWNLOADING,
                    message = "Download di ${release.apkName} in corso…",
                    downloadPercent = 0,
                    downloadedMb = 0.0,
                    totalMb = release.apkSizeBytes.toDouble() / (1024.0 * 1024.0),
                    speedMbPerSec = 0.0,
                    etaSeconds = null,
                    downloadedApkPath = null,
                    verifiedSha256 = null
                )
            }
            try {
                val (apkFile, verifiedSha) = updaterClient.downloadAndVerifyApk(
                    release = release,
                    updatesDir = updatesDir,
                    currentVersion = BuildConfig.VERSION_NAME,
                    onVerifying = {
                        _ui.update {
                            it.copy(
                                status = AppUpdateStatus.VERIFYING,
                                message = "Verifica integrità SHA-256 in corso…"
                            )
                        }
                    }
                ) { p ->
                    _ui.update {
                        it.copy(
                            status = AppUpdateStatus.DOWNLOADING,
                            downloadPercent = p.percent,
                            downloadedMb = p.downloadedBytes.toDouble() / (1024.0 * 1024.0),
                            totalMb = p.totalBytes.toDouble() / (1024.0 * 1024.0),
                            speedMbPerSec = p.speedBytesPerSec / (1024.0 * 1024.0),
                            etaSeconds = p.etaSeconds
                        )
                    }
                }

                _ui.update {
                    it.copy(
                    status = AppUpdateStatus.READY_TO_INSTALL,
                        downloadPercent = 100,
                        downloadedApkPath = apkFile.absolutePath,
                        verifiedSha256 = verifiedSha,
                        message = "Download e verifica SHA-256 completati. Avvio installazione…"
                    )
                }
                launchInstallFromFile(apkFile)
            } catch (e: CancellationException) {
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.UPDATE_AVAILABLE,
                        downloadPercent = 0,
                        message = "Download annullato."
                    )
                }
                throw e
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.ERROR,
                        downloadPercent = 0,
                        message = e.message ?: "Errore durante il download dell'aggiornamento."
                    )
                }
            } finally {
                updateDownloadJob = null
            }
        }
    }

    fun cancelAppUpdateDownload() {
        updateDownloadJob?.cancel()
    }

    fun installDownloadedAppUpdate() {
        val path = _ui.value.downloadedApkPath ?: return
        val expectedSha = _ui.value.verifiedSha256
        val file = File(path)
        if (!expectedSha.isNullOrBlank() && file.isFile) {
            val actualSha = runCatching { GitHubUpdatePolicy.computeFileSha256(file) }.getOrNull()
            if (actualSha == null || !actualSha.equals(expectedSha, ignoreCase = true)) {
                runCatching { file.delete() }
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.ERROR,
                        downloadedApkPath = null,
                        verifiedSha256 = null,
                        message = "Controllo SHA-256 non superato prima dell'installazione: il file è stato rimosso."
                    )
                }
                return
            }
        }
        launchInstallFromFile(file)
    }

    fun openInstallPermissionSettings() {
        ApkInstallerHelper.openUnknownAppSourcesSettings(app)
    }

    private fun launchInstallFromFile(apkFile: File) {
        when (val result = ApkInstallerHelper.launchApkInstall(app, apkFile)) {
            InstallLaunchResult.Launched -> {
                _ui.update {
                    it.copy(
                    status = AppUpdateStatus.READY_TO_INSTALL,
                        message = "Conferma «Aggiorna» nella finestra di Android per completare."
                    )
                }
            }

            InstallLaunchResult.PermissionRequired -> {
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.PERMISSION_REQUIRED,
                        message = "Per installare l'aggiornamento consenti una sola volta «Installa app sconosciute» per AI Chara-Play, poi torna qui."
                    )
                }
            }

            is InstallLaunchResult.Error -> {
                _ui.update {
                    it.copy(
                        status = AppUpdateStatus.ERROR,
                        message = result.message
                    )
                }
            }
        }
    }
}
