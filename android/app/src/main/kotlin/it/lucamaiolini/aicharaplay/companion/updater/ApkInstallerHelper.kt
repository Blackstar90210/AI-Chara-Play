package it.lucamaiolini.aicharaplay.companion.updater

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File

sealed class InstallLaunchResult {
    data object Launched : InstallLaunchResult()
    data object PermissionRequired : InstallLaunchResult()
    data class Error(val message: String) : InstallLaunchResult()
}

/**
 * Helper sicuro per validare e consegnare un `.apk` verificato all'installer di sistema Android 15+.
 */
object ApkInstallerHelper {

    fun updatesCacheDir(context: Context): File = File(context.cacheDir, "updates")

    fun canRequestPackageInstalls(context: Context): Boolean =
        context.packageManager.canRequestPackageInstalls()

    fun openUnknownAppSourcesSettings(context: Context) {
        val intent = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}")
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(intent) }
    }

    /**
     * Verifica che l'APK scaricato appartenga esattamente allo stesso `packageName` dell'app
     * prima di passarlo all'installer di sistema tramite `FileProvider`.
     */
    fun launchApkInstall(context: Context, apkFile: File): InstallLaunchResult {
        if (!apkFile.isFile) {
            return InstallLaunchResult.Error("File di aggiornamento non trovato. Riprova il download.")
        }

        val updatesDir = updatesCacheDir(context).canonicalFile
        val canonicalApk = apkFile.canonicalFile
        if (!canonicalApk.path.startsWith(updatesDir.path + File.separator)) {
            return InstallLaunchResult.Error("Percorso del pacchetto di aggiornamento non valido.")
        }

        val archiveInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.packageManager.getPackageArchiveInfo(
                canonicalApk.absolutePath,
                PackageManager.PackageInfoFlags.of(0L)
            )
        } else {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageArchiveInfo(canonicalApk.absolutePath, 0)
        } ?: run {
            canonicalApk.delete()
            return InstallLaunchResult.Error("Il file scaricato non è un pacchetto Android valido.")
        }

        if (archiveInfo.packageName != context.packageName) {
            canonicalApk.delete()
            return InstallLaunchResult.Error(
                "Pacchetto rifiutato per sicurezza: non corrisponde a AI Chara-Play Companion."
            )
        }

        if (!canRequestPackageInstalls(context)) {
            return InstallLaunchResult.PermissionRequired
        }

        return try {
            val contentUri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                canonicalApk
            )
            val installIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(contentUri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(installIntent)
            InstallLaunchResult.Launched
        } catch (e: Exception) {
            InstallLaunchResult.Error(
                "Impossibile aprire l'installer di Android: ${e.message ?: "errore imprevisto"}."
            )
        }
    }
}
