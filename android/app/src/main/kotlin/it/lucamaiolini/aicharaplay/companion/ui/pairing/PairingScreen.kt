package it.lucamaiolini.aicharaplay.companion.ui.pairing

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoStories
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.BuildConfig
import it.lucamaiolini.aicharaplay.companion.CompanionUiState
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoPanelCard
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoVersionPill
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoBorderMedium
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoBorderSubtle
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoTextFieldColors
import it.lucamaiolini.aicharaplay.companion.ui.qr.QrScannerSheet
import it.lucamaiolini.aicharaplay.companion.ui.theme.SalottoColors
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun PairingScreen(
    state: CompanionUiState,
    onEndpointChange: (String) -> Unit,
    onPinChange: (String) -> Unit,
    onQrScanned: (String) -> Unit,
    onCheckPing: () -> Unit,
    onPair: () -> Unit,
    onReconnectSaved: () -> Unit = {},
    onForgetSaved: () -> Unit = {},
    onOpenUpdates: () -> Unit = {},
    onUseEmulatorPreset: () -> Unit
) {
    var showScanner by remember { mutableStateOf(false) }
    val scrollState = rememberScrollState()
    val coroutineScope = rememberCoroutineScope()
    val endpointCardBringIntoView = remember { BringIntoViewRequester() }
    val pinCardBringIntoView = remember { BringIntoViewRequester() }

    if (showScanner) {
        QrScannerSheet(
            onQrDetected = { raw ->
                showScanner = false
                onQrScanned(raw)
            },
            onDismiss = { showScanner = false }
        )
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        contentWindowInsets = WindowInsets.navigationBars,
        topBar = {
            SalottoPairingTopBar(
                updateAvailable = state.appUpdate.updateAvailable,
                onOpenUpdates = onOpenUpdates
            )
        }
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .consumeWindowInsets(innerPadding)
                .imePadding()
                .verticalScroll(scrollState)
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = "Collegati al tuo PC Windows sulla sola rete Wi-Fi di casa. Nessun cloud, zero telemetria.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            // Riquadro riconnessione rapida quando esiste già un PC abbinato salvato
            val savedSession = state.session
            if (savedSession != null) {
                SalottoPanelCard(
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                imageVector = Icons.Rounded.Link,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "PC già abbinato",
                                    style = MaterialTheme.typography.titleMedium
                                )
                                Text(
                                    text = "${savedSession.host}:${savedSession.port}",
                                    style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }

                        Text(
                            text = if (state.isBootstrapping) {
                                "Riconnessione automatica al PC in corso…"
                            } else {
                                state.savedReconnectError
                                    ?: "Il collegamento con il tuo PC è salvato. Assicurati che AI Chara-Play e il collegamento Wi-Fi siano accesi sul PC, poi tocca Riconnetti."
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (!state.isBootstrapping && state.savedReconnectError != null) {
                                MaterialTheme.colorScheme.error
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            }
                        )

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Button(
                                onClick = onReconnectSaved,
                                enabled = !state.isBootstrapping && !state.isConnecting,
                                shape = MaterialTheme.shapes.small,
                                modifier = Modifier
                                    .weight(1f)
                                    .height(44.dp)
                            ) {
                                if (state.isBootstrapping) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(18.dp),
                                        strokeWidth = 2.dp,
                                        color = MaterialTheme.colorScheme.onPrimary
                                    )
                                } else {
                                    Icon(Icons.Rounded.Refresh, contentDescription = null)
                                    Spacer(modifier = Modifier.width(6.dp))
                                    Text("Riconnetti subito")
                                }
                            }
                            TextButton(
                                onClick = onForgetSaved,
                                enabled = !state.isBootstrapping && !state.isConnecting,
                                shape = MaterialTheme.shapes.small
                            ) {
                                Text("Dimentica PC")
                            }
                        }
                    }
                }

                Text(
                    text = "Oppure esegui un nuovo abbinamento (se è cambiato l'indirizzo IP del PC):",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            // Step 1: QR Code o indirizzo Wi-Fi locale
            SalottoPanelCard(
                modifier = Modifier
                    .fillMaxWidth()
                    .bringIntoViewRequester(endpointCardBringIntoView)
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = Icons.Rounded.Wifi,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "1. Trova il tuo PC in Wi-Fi",
                            style = MaterialTheme.typography.titleMedium
                        )
                    }

                    Button(
                        onClick = { showScanner = true },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(44.dp),
                        shape = MaterialTheme.shapes.small,
                        enabled = !state.isConnecting && !state.isBootstrapping
                    ) {
                        Icon(Icons.Rounded.QrCodeScanner, contentDescription = null)
                        Spacer(modifier = Modifier.width(8.dp))
                        Text("Inquadra QR Code dal PC")
                    }

                    OutlinedTextField(
                        value = state.endpointText,
                        onValueChange = onEndpointChange,
                        label = { Text("Oppure indirizzo locale (IP:Porta)") },
                        placeholder = { Text("es. 192.168.1.42:8780") },
                        singleLine = true,
                        shape = MaterialTheme.shapes.medium,
                        colors = salottoTextFieldColors(),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { focusState ->
                                if (focusState.isFocused) {
                                    coroutineScope.launch {
                                        endpointCardBringIntoView.bringIntoView()
                                        delay(220)
                                        endpointCardBringIntoView.bringIntoView()
                                    }
                                }
                            },
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Uri,
                            imeAction = ImeAction.Next
                        )
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedButton(
                            onClick = onCheckPing,
                            enabled = !state.isConnecting && !state.isBootstrapping && state.endpointText.isNotBlank(),
                            shape = MaterialTheme.shapes.small,
                            border = BorderStroke(1.dp, salottoBorderMedium()),
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Verifica PC")
                        }
                        if (state.isEmulatorHost) {
                            TextButton(
                                onClick = onUseEmulatorPreset,
                                enabled = !state.isConnecting && !state.isBootstrapping,
                                shape = MaterialTheme.shapes.small
                            ) {
                                Text("Emulatore 10.0.2.2")
                            }
                        }
                    }

                    if (state.pingInfo != null) {
                        Surface(
                            color = SalottoColors.StatusOk.copy(alpha = 0.14f),
                            border = BorderStroke(1.dp, SalottoColors.StatusOk.copy(alpha = 0.4f)),
                            shape = MaterialTheme.shapes.small
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.CheckCircle,
                                    contentDescription = null,
                                    tint = SalottoColors.StatusOk
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text(
                                    text = "PC pronto (${state.pingInfo.appName} v${state.pingInfo.version})",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = SalottoColors.StatusOk
                                )
                            }
                        }
                    }
                }
            }

            // Step 2: PIN a 6 cifre (sempre visibile sopra la tastiera quando in focus)
            SalottoPanelCard(
                modifier = Modifier
                    .fillMaxWidth()
                    .bringIntoViewRequester(pinCardBringIntoView)
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = Icons.Rounded.Lock,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "2. Inserisci il PIN a 6 cifre",
                            style = MaterialTheme.typography.titleMedium
                        )
                    }

                    Text(
                        text = "Leggi il PIN nella finestra «Collega Smartphone» su AI Chara-Play Windows.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    OutlinedTextField(
                        value = state.pinText,
                        onValueChange = onPinChange,
                        label = { Text("PIN a 6 cifre") },
                        placeholder = { Text("482915") },
                        singleLine = true,
                        shape = MaterialTheme.shapes.medium,
                        colors = salottoTextFieldColors(),
                        modifier = Modifier
                            .fillMaxWidth()
                            .onFocusChanged { focusState ->
                                if (focusState.isFocused) {
                                    coroutineScope.launch {
                                        pinCardBringIntoView.bringIntoView()
                                        delay(220)
                                        pinCardBringIntoView.bringIntoView()
                                    }
                                }
                            },
                        textStyle = MaterialTheme.typography.titleLarge.copy(
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 4.sp
                        ),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.NumberPassword,
                            imeAction = ImeAction.Done
                        ),
                        keyboardActions = KeyboardActions(
                            onDone = {
                                if (!state.isConnecting && !state.isBootstrapping && state.endpointText.isNotBlank() && state.pinText.length == 6) {
                                    onPair()
                                }
                            }
                        )
                    )

                    if (state.connectionError != null) {
                        Text(
                            text = state.connectionError,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.error
                        )
                    }

                    Button(
                        onClick = onPair,
                        enabled = !state.isConnecting && !state.isBootstrapping && state.endpointText.isNotBlank() && state.pinText.length == 6,
                        shape = MaterialTheme.shapes.small,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(48.dp)
                    ) {
                        if (state.isConnecting) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(20.dp),
                                strokeWidth = 2.dp,
                                color = MaterialTheme.colorScheme.onPrimary
                            )
                        } else {
                            Text("Collega ed entra")
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SalottoPairingTopBar(
    updateAvailable: Boolean,
    onOpenUpdates: () -> Unit
) {
    Surface(
        color = MaterialTheme.colorScheme.surface
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .background(
                            color = MaterialTheme.colorScheme.primaryContainer,
                            shape = MaterialTheme.shapes.small
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Rounded.AutoStories,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(18.dp)
                    )
                }

                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Text(
                            text = "AI Chara-Play",
                            style = MaterialTheme.typography.titleLarge,
                            color = MaterialTheme.colorScheme.onSurface
                        )
                        SalottoVersionPill(version = BuildConfig.VERSION_NAME)
                    }
                    Text(
                        text = "Salotto Letterario · Companion Android",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                IconButton(onClick = onOpenUpdates) {
                    BadgedBox(
                        badge = {
                            if (updateAvailable) {
                                Badge()
                            }
                        }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.SystemUpdate,
                            contentDescription = "Controlla aggiornamenti su GitHub"
                        )
                    }
                }
            }
            HorizontalDivider(thickness = 1.dp, color = salottoBorderSubtle())
        }
    }
}
