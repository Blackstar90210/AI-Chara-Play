package it.lucamaiolini.aicharaplay.companion.ui.updates

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.InstallMobile
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import it.lucamaiolini.aicharaplay.companion.BuildConfig
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoPanelCard
import it.lucamaiolini.aicharaplay.companion.ui.theme.SalottoColors
import it.lucamaiolini.aicharaplay.companion.updater.AppUpdateStatus
import it.lucamaiolini.aicharaplay.companion.updater.AppUpdateUiState
import it.lucamaiolini.aicharaplay.companion.updater.GitHubUpdatePolicy

@Composable
fun UpdatesDialog(
    updateState: AppUpdateUiState,
    onDismiss: () -> Unit,
    onToggleIncludePrereleases: (Boolean) -> Unit,
    onCheckUpdates: () -> Unit,
    onDownloadAndInstall: () -> Unit,
    onCancelDownload: () -> Unit,
    onInstallDownloaded: () -> Unit,
    onOpenInstallPermissionSettings: () -> Unit
) {
    val isDownloading = updateState.status == AppUpdateStatus.DOWNLOADING ||
        updateState.status == AppUpdateStatus.VERIFYING
    val isChecking = updateState.status == AppUpdateStatus.CHECKING

    AlertDialog(
        onDismissRequest = { if (!isDownloading) onDismiss() },
        title = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.SystemUpdate,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary
                )
                Column {
                    Text(
                        text = "Aggiornamenti da GitHub",
                        style = MaterialTheme.typography.titleLarge
                    )
                    Text(
                        text = "Versione installata: v${BuildConfig.VERSION_NAME}",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = "Questo controllo contatta solo GitHub (HTTPS) per scaricare l'APK ufficiale e ne verifica l'integrità SHA-256 prima di installarlo. La chat con il PC resta sempre solo su Wi-Fi locale.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Includi pre-release (alpha / rc)",
                            style = MaterialTheme.typography.bodyMedium
                        )
                        Text(
                            text = if (updateState.includePrereleases) {
                                "Le build in anteprima (alpha / rc) possono essere scaricate."
                            } else {
                                "Disattivato: impedisce il download delle build pre-release (solo versioni stabili)."
                            },
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                    Switch(
                        checked = updateState.includePrereleases,
                        enabled = !isDownloading && !isChecking &&
                            updateState.status != AppUpdateStatus.READY_TO_INSTALL &&
                            updateState.status != AppUpdateStatus.PERMISSION_REQUIRED,
                        onCheckedChange = onToggleIncludePrereleases
                    )
                }

                HorizontalDivider()

                // Stato corrente
                StatusMessageRow(updateState = updateState)

                // Scheda release rilevata
                val rel = updateState.latestRelease
                if (rel != null && updateState.updateAvailable) {
                    SalottoPanelCard(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Text(
                                    text = "v${rel.version}",
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.SemiBold,
                                    color = MaterialTheme.colorScheme.primary
                                )
                                Surface(
                                    color = if (rel.isPrerelease) {
                                        MaterialTheme.colorScheme.secondaryContainer
                                    } else {
                                        MaterialTheme.colorScheme.primaryContainer
                                    },
                                    shape = MaterialTheme.shapes.extraSmall
                                ) {
                                    Text(
                                        text = if (rel.isPrerelease) "Pre-release" else "Stabile",
                                        style = MaterialTheme.typography.labelSmall,
                                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
                                    )
                                }
                            }
                            if (rel.publishedAt.isNotBlank()) {
                                Text(
                                    text = "Pubblicata il ${rel.publishedAt}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            val sizeMb = if (rel.apkSizeBytes > 0L) {
                                "%.1f MB".format(rel.apkSizeBytes.toDouble() / (1024.0 * 1024.0))
                            } else {
                                "dimensione da verificare"
                            }
                            Text(
                                text = "${rel.apkName} ($sizeMb)",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            if (rel.notesPreview.isNotEmpty()) {
                                Spacer(modifier = Modifier.height(2.dp))
                                rel.notesPreview.forEach { bullet ->
                                    Text(
                                        text = "• $bullet",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface
                                    )
                                }
                            }
                        }
                    }
                }

                // Progresso download / verifica SHA-256
                if (isDownloading) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        if (updateState.status == AppUpdateStatus.VERIFYING) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                            Text(
                                text = "Verifica integrità SHA-256 in corso…",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        } else if (updateState.totalMb <= 0.0) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                            Text(
                                text = "%.1f MB scaricati · %.1f MB/s".format(
                                    updateState.downloadedMb,
                                    updateState.speedMbPerSec
                                ),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        } else {
                            LinearProgressIndicator(
                                progress = { (updateState.downloadPercent / 100f).coerceIn(0f, 1f) },
                                modifier = Modifier.fillMaxWidth()
                            )
                            val etaLabel = GitHubUpdatePolicy.formatEta(updateState.etaSeconds)
                            val dlLabel = "%.1f".format(updateState.downloadedMb)
                            val totLabel = "%.1f".format(updateState.totalMb)
                            val spdLabel = "%.1f".format(updateState.speedMbPerSec)
                            Text(
                                text = "${updateState.downloadPercent}% · $dlLabel / $totLabel MB · $spdLabel MB/s · ~ $etaLabel",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }

                // Digest SHA-256 verificato
                val verifiedSha = updateState.verifiedSha256
                if (!verifiedSha.isNullOrBlank() &&
                    (updateState.status == AppUpdateStatus.READY_TO_INSTALL ||
                        updateState.status == AppUpdateStatus.PERMISSION_REQUIRED)
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Security,
                            contentDescription = null,
                            tint = SalottoColors.StatusOk,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = "SHA-256 verificato: ${verifiedSha.take(16)}…",
                            style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                            color = SalottoColors.StatusOk
                        )
                    }
                }

                // Azione primaria contestuale
                when (updateState.status) {
                    AppUpdateStatus.DOWNLOADING, AppUpdateStatus.VERIFYING -> {
                        OutlinedButton(
                            onClick = onCancelDownload,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(Icons.Rounded.Close, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Annulla download")
                        }
                    }

                    AppUpdateStatus.PERMISSION_REQUIRED -> {
                        Button(
                            onClick = onOpenInstallPermissionSettings,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(Icons.Rounded.Security, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Consenti «Installa app sconosciute»")
                        }
                        OutlinedButton(
                            onClick = onInstallDownloaded,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(Icons.Rounded.InstallMobile, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Installa aggiornamento")
                        }
                    }

                    AppUpdateStatus.READY_TO_INSTALL -> {
                        Button(
                            onClick = onInstallDownloaded,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(Icons.Rounded.InstallMobile, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Installa aggiornamento ora")
                        }
                    }

                    else -> {
                        if (updateState.updateAvailable && updateState.latestRelease != null) {
                            Button(
                                onClick = onDownloadAndInstall,
                                enabled = !isChecking,
                                shape = MaterialTheme.shapes.small,
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Icon(Icons.Rounded.Download, contentDescription = null)
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Scarica e aggiorna a v${updateState.latestRelease.version}")
                            }
                        }
                        OutlinedButton(
                            onClick = onCheckUpdates,
                            enabled = !isChecking,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            if (isChecking) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(16.dp),
                                    strokeWidth = 2.dp
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text("Controllo su GitHub…")
                            } else {
                                Icon(Icons.Rounded.Refresh, contentDescription = null)
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Controlla su GitHub")
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = onDismiss,
                enabled = !isDownloading
            ) {
                Text("Chiudi")
            }
        }
    )
}

@Composable
private fun StatusMessageRow(updateState: AppUpdateUiState) {
    val (icon, tint) = when (updateState.status) {
        AppUpdateStatus.UP_TO_DATE, AppUpdateStatus.READY_TO_INSTALL ->
            Icons.Rounded.CheckCircle to SalottoColors.StatusOk
        AppUpdateStatus.UPDATE_AVAILABLE, AppUpdateStatus.PERMISSION_REQUIRED ->
            Icons.Rounded.SystemUpdate to MaterialTheme.colorScheme.primary
        AppUpdateStatus.ERROR ->
            Icons.Rounded.ErrorOutline to MaterialTheme.colorScheme.error
        else -> null to MaterialTheme.colorScheme.onSurfaceVariant
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tint,
                modifier = Modifier
                    .padding(top = 1.dp)
                    .size(18.dp)
            )
        }
        Text(
            text = updateState.message,
            style = MaterialTheme.typography.bodyMedium,
            color = if (updateState.status == AppUpdateStatus.ERROR) {
                MaterialTheme.colorScheme.error
            } else {
                MaterialTheme.colorScheme.onSurface
            }
        )
    }
}
