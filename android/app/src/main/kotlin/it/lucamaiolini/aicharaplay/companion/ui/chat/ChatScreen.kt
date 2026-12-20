package it.lucamaiolini.aicharaplay.companion.ui.chat

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.AutoStories
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.CompanionUiState
import it.lucamaiolini.aicharaplay.companion.network.LITERARY_STYLES
import it.lucamaiolini.aicharaplay.companion.network.Message
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.network.StorySettingsPatch
import it.lucamaiolini.aicharaplay.companion.security.ReaderVisualPrefs
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoGhostHelperChip
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoPanelCard
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoBorderMedium
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoBorderSubtle
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoExplicitAccent
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoInputBackground
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoTextFieldColors
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoTextMuted
import it.lucamaiolini.aicharaplay.companion.ui.theme.SalottoColors

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ChatScreen(
    state: CompanionUiState,
    onBack: () -> Unit,
    onToggleExplicit: () -> Unit,
    onStartWithAi: () -> Unit,
    onTriggerLoreEvent: () -> Unit,
    onSendMessage: (String) -> Boolean,
    onStopGeneration: () -> Unit,
    onRegenerateVariant: (String) -> Unit,
    onSwitchVariant: (String, Int) -> Unit,
    onEditMessage: (String, String) -> Unit,
    onRewindToMessage: (String) -> Unit,
    onExtractLorebookFromMessage: (String) -> Unit,
    onSelectTargetCharacter: (String?) -> Unit,
    onPatchSettings: (StorySettingsPatch, String?) -> Unit,
    onToggleGlobalDirector: (Boolean) -> Unit,
    onStartAiOnPc: (String) -> Unit = {},
    onDismissAiStartWarning: () -> Unit = {},
    onUpdateMemory: (String, String, Boolean) -> Unit,
    onRegenerateMemory: () -> Unit = {},
    onAddLorebookEntry: (String, String, String, Boolean) -> Unit,
    onToggleLorebookEntry: (String) -> Unit,
    onDeleteLorebookEntry: (String) -> Unit,
    onToggleSimulationMode: (Boolean) -> Unit,
    onUpdateReaderPrefs: ((ReaderVisualPrefs) -> ReaderVisualPrefs) -> Unit
) {
    val story = state.activeStory ?: return
    var composerValue by remember(story.id) { mutableStateOf(TextFieldValue("")) }
    var isComposerFocused by remember { mutableStateOf(false) }
    val composerFocusRequester = remember { FocusRequester() }
    var showDirectorSheet by remember { mutableStateOf(false) }
    var editingMessage by remember { mutableStateOf<Message?>(null) }
    var rewindTarget by remember { mutableStateOf<Message?>(null) }
    val listState = rememberLazyListState()

    val isGenerating = state.streamingMessageId != null || state.isSending

    LaunchedEffect(story.messages.size, state.streamingMessageId) {
        if (story.messages.isNotEmpty()) {
            listState.animateScrollToItem(story.messages.size - 1)
        }
    }

    if (editingMessage != null) {
        val target = editingMessage!!
        val initial = target.variants.getOrNull(target.activeVariant).orEmpty()
        var draft by remember(target.id) { mutableStateOf(initial) }
        AlertDialog(
            onDismissRequest = { editingMessage = null },
            title = { Text("Modifica messaggio") },
            text = {
                OutlinedTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    shape = MaterialTheme.shapes.medium,
                    colors = salottoTextFieldColors(),
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 4,
                    maxLines = 10
                )
            },
            confirmButton = {
                Button(
                    shape = MaterialTheme.shapes.small,
                    onClick = {
                        val cleaned = draft.trim()
                        editingMessage = null
                        if (cleaned.isNotEmpty()) onEditMessage(target.id, cleaned)
                    }
                ) {
                    Text("Salva")
                }
            },
            dismissButton = {
                TextButton(onClick = { editingMessage = null }) {
                    Text("Annulla")
                }
            }
        )
    }

    if (rewindTarget != null) {
        val target = rewindTarget!!
        AlertDialog(
            onDismissRequest = { rewindTarget = null },
            title = { Text("Tornare a questo punto?") },
            text = { Text("Tutti i messaggi successivi a quello di ${target.speakerName} verranno rimossi dalla storia.") },
            confirmButton = {
                TextButton(onClick = {
                    rewindTarget = null
                    onRewindToMessage(target.id)
                }) {
                    Text("Riavvolgi qui", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { rewindTarget = null }) {
                    Text("Annulla")
                }
            }
        )
    }

    val aiWarning = state.aiStartWarning
    if (aiWarning != null) {
        val actorReady = state.dualAi.actorStatus == "ready"
        val directorReady = state.directorEnabled && state.dualAi.directorStatus == "ready"
        val actorStarting = state.startingActorOnPc || state.dualAi.actorStatus == "starting"
        val directorStarting = state.startingDirectorOnPc || state.dualAi.directorStatus == "starting"
        val bothOff = !actorReady && !directorReady
        val title = when {
            bothOff -> "Invio bloccato: entrambe le AI sono spente"
            !actorReady -> "Invio bloccato: AI Attore spenta"
            else -> "Invio bloccato: AI Regista spenta"
        }

        AlertDialog(
            onDismissRequest = onDismissAiStartWarning,
            title = { Text(title) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        text = aiWarning.message ?: "Prima di inviare un messaggio devi attivare i motori AI sul PC.",
                        style = MaterialTheme.typography.bodyMedium
                    )
                    SalottoPanelCard(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text("AI Attore (GPU VRAM)", style = MaterialTheme.typography.bodyMedium)
                                if (actorStarting) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        CircularProgressIndicator(
                                            modifier = Modifier.size(14.dp),
                                            strokeWidth = 2.dp
                                        )
                                        Text("Avvio…", style = MaterialTheme.typography.labelMedium)
                                    }
                                } else {
                                    Text(
                                        text = if (actorReady) "✓ Pronta" else "Spenta",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = if (actorReady) SalottoColors.StatusOk else MaterialTheme.colorScheme.error
                                    )
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text("AI Regista (CPU/RAM)", style = MaterialTheme.typography.bodyMedium)
                                if (directorStarting) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        CircularProgressIndicator(
                                            modifier = Modifier.size(14.dp),
                                            strokeWidth = 2.dp
                                        )
                                        Text("Avvio…", style = MaterialTheme.typography.labelMedium)
                                    }
                                } else {
                                    Text(
                                        text = when {
                                            directorReady -> "✓ Pronta"
                                            state.directorEnabled -> "Spenta"
                                            else -> "Disattivata"
                                        },
                                        style = MaterialTheme.typography.labelMedium,
                                        color = if (directorReady) SalottoColors.StatusOk else MaterialTheme.colorScheme.error
                                    )
                                }
                            }
                        }
                    }
                    Text(
                        text = "Il tuo testo resta salvato nella barra di scrittura. Riceverai un avviso appena il motore sarà avviato e pronto.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            },
            confirmButton = {
                when {
                    bothOff -> Button(
                        shape = MaterialTheme.shapes.small,
                        enabled = !(actorStarting && directorStarting),
                        onClick = { onStartAiOnPc("both") }
                    ) {
                        Text(if (actorStarting || directorStarting) "Avvio in corso…" else "Avvia entrambe")
                    }
                    !actorReady -> Button(
                        shape = MaterialTheme.shapes.small,
                        enabled = !actorStarting,
                        onClick = { onStartAiOnPc("actor") }
                    ) {
                        Text(if (actorStarting) "Avvio Attore…" else "Avvia AI Attore")
                    }
                    !directorReady -> Button(
                        shape = MaterialTheme.shapes.small,
                        enabled = !directorStarting,
                        onClick = { onStartAiOnPc("director") }
                    ) {
                        Text(if (directorStarting) "Avvio Regista…" else "Avvia AI Regista")
                    }
                }
            },
            dismissButton = {
                TextButton(onClick = onDismissAiStartWarning) {
                    Text("Chiudi")
                }
            }
        )
    }

    if (showDirectorSheet) {
        DirectorBottomSheet(
            state = state,
            story = story,
            onDismiss = { showDirectorSheet = false },
            onPatchSettings = onPatchSettings,
            onToggleGlobalDirector = onToggleGlobalDirector,
            onStartAiOnPc = onStartAiOnPc,
            onTriggerLoreEvent = {
                showDirectorSheet = false
                onTriggerLoreEvent()
            },
            onUpdateMemory = onUpdateMemory,
            onRegenerateMemory = onRegenerateMemory,
            onAddLorebookEntry = onAddLorebookEntry,
            onToggleLorebookEntry = onToggleLorebookEntry,
            onDeleteLorebookEntry = onDeleteLorebookEntry,
            onToggleSimulationMode = onToggleSimulationMode,
            onUpdateReaderPrefs = onUpdateReaderPrefs
        )
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        topBar = {
            Column {
                TopAppBar(
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = MaterialTheme.colorScheme.surface,
                        titleContentColor = MaterialTheme.colorScheme.onSurface
                    ),
                    navigationIcon = {
                        IconButton(onClick = onBack) {
                            Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Torna alle storie")
                        }
                    },
                    title = {
                        Column {
                            Text(
                                text = story.title,
                                style = MaterialTheme.typography.titleMedium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            val subtitle = when {
                                !state.sseConnected -> "Riconnessione automatica al PC in corso…"
                                state.directorLanguageRetry -> "Scudo lingua: correzione in italiano…"
                                state.directorEventPlanning -> "Regista (RAM): sta ideando un evento dal Lorebook…"
                                state.directorChecking -> "Regista (RAM): verifica coerenza scena…"
                                state.directorUpdating -> "Regista (RAM): aggiorna memoria…"
                                state.dualAi.actorStatus == "ready" -> "AI Attore (GPU) pronta"
                                state.simulationFallback -> "Modalità Prova simulata"
                                else -> "Nessun modello caricato sul PC"
                            }
                            Text(
                                text = subtitle,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (!state.sseConnected) {
                                    MaterialTheme.colorScheme.error
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    },
                    actions = {
                        val explicitAccent = salottoExplicitAccent()
                        Surface(
                            shape = RoundedCornerShape(999.dp),
                            color = if (story.settings.explicitMode) {
                                explicitAccent.copy(alpha = 0.18f)
                            } else {
                                MaterialTheme.colorScheme.surfaceVariant
                            },
                            border = BorderStroke(
                                1.dp,
                                if (story.settings.explicitMode) explicitAccent.copy(alpha = 0.54f) else salottoBorderMedium()
                            ),
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .clickable(onClick = onToggleExplicit)
                        ) {
                            Text(
                                text = if (story.settings.explicitMode) "Esplicito ON" else "Esplicito OFF",
                                style = MaterialTheme.typography.labelMedium,
                                color = if (story.settings.explicitMode) {
                                    explicitAccent
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp)
                            )
                        }
                        IconButton(onClick = { showDirectorSheet = true }) {
                            Icon(Icons.Rounded.Tune, contentDescription = "Apri Regia e Memoria")
                        }
                    }
                )
                HorizontalDivider(thickness = 1.dp, color = salottoBorderSubtle())
            }
        }
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .consumeWindowInsets(innerPadding)
                .imePadding()
        ) {
            if (story.messages.isEmpty()) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .padding(20.dp),
                    contentAlignment = Alignment.Center
                ) {
                    SalottoPanelCard {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(20.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.AutoAwesome,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(32.dp)
                            )
                            Text(
                                text = "La scena è pronta — scegli chi inizia",
                                style = MaterialTheme.typography.titleMedium
                            )
                            Text(
                                text = "Scrivi tu il primo turno nel riquadro qui sotto, oppure lascia aprire la scena al personaggio AI.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Button(
                                onClick = onStartWithAi,
                                enabled = !isGenerating,
                                shape = MaterialTheme.shapes.small,
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Text("Cedi la prima mossa all'AI")
                            }
                        }
                    }
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    item { Spacer(modifier = Modifier.height(6.dp)) }
                    items(story.messages, key = { it.id }) { msg ->
                        MessageBubbleCard(
                            msg = msg,
                            isStreaming = state.streamingMessageId == msg.id,
                            readerPrefs = state.readerPrefs,
                            onRegenerate = { onRegenerateVariant(msg.id) },
                            onSwitchVariant = { idx -> onSwitchVariant(msg.id, idx) },
                            onEdit = { editingMessage = msg },
                            onRewind = { rewindTarget = msg },
                            isSavingToLorebook = state.loreExtractingMessageId == msg.id,
                            canSaveToLorebook = state.loreExtractingMessageId == null &&
                                !state.isSending && state.streamingMessageId == null,
                            onSaveToLorebook = { onExtractLorebookFromMessage(msg.id) }
                        )
                    }
                    item { Spacer(modifier = Modifier.height(8.dp)) }
                }
            }

            // Barra compositore Salotto Letterario allineata al programma PC
            Surface(
                color = MaterialTheme.colorScheme.surface
            ) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    HorizontalDivider(thickness = 1.dp, color = salottoBorderSubtle())
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        val loreBanner = state.lastLoreEventBanner
                        if (!loreBanner.isNullOrBlank()) {
                            Surface(
                                shape = RoundedCornerShape(999.dp),
                                color = MaterialTheme.colorScheme.primary.copy(alpha = 0.14f),
                                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.42f))
                            ) {
                                Text(
                                    text = loreBanner,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.primary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                                )
                            }
                        }

                        val activeChars = state.characters.filter { it.id in story.activeCharacterIds }
                        if (activeChars.size > 1) {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                activeChars.forEach { ch ->
                                    FilterChip(
                                        selected = state.selectedTargetCharacterId == ch.id,
                                        onClick = { onSelectTargetCharacter(ch.id) },
                                        label = { Text(ch.name, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                                    )
                                }
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            FlowRow(
                                modifier = Modifier.weight(1f),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                SalottoGhostHelperChip(
                                    onClick = {
                                        composerValue = insertFormattingPair(composerValue, "*", "*")
                                        composerFocusRequester.requestFocus()
                                    }
                                ) {
                                    Text(
                                        text = "*Azione*",
                                        style = MaterialTheme.typography.labelMedium.copy(fontStyle = FontStyle.Italic),
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                                SalottoGhostHelperChip(
                                    onClick = {
                                        composerValue = insertFormattingPair(composerValue, "«", "»")
                                        composerFocusRequester.requestFocus()
                                    }
                                ) {
                                    Text(
                                        text = "«Dialogo»",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                                SalottoGhostHelperChip(
                                    onClick = {
                                        composerValue = insertFormattingPair(composerValue, "((", "))")
                                        composerFocusRequester.requestFocus()
                                    }
                                ) {
                                    Text(
                                        text = "((Pensiero))",
                                        style = MaterialTheme.typography.labelMedium.copy(fontStyle = FontStyle.Italic),
                                        color = MaterialTheme.colorScheme.primary
                                    )
                                }
                                val enabledLoreCount = story.lorebook.count {
                                    it.enabled && (it.title.isNotBlank() || it.content.isNotBlank())
                                }
                                if (enabledLoreCount > 0 && !isGenerating) {
                                    SalottoGhostHelperChip(
                                        onClick = onTriggerLoreEvent
                                    ) {
                                        Text(
                                            text = "⚡ Evento",
                                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                            color = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            }
                            if (isGenerating) {
                                val dangerBg = SalottoColors.StatusDanger.copy(alpha = 0.14f)
                                val dangerBorder = SalottoColors.StatusDanger.copy(alpha = 0.45f)
                                Surface(
                                    modifier = Modifier
                                        .clip(MaterialTheme.shapes.small)
                                        .clickable(onClick = onStopGeneration),
                                    shape = MaterialTheme.shapes.small,
                                    color = dangerBg,
                                    border = BorderStroke(1.dp, dangerBorder)
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Stop,
                                            contentDescription = null,
                                            tint = SalottoColors.StatusDanger,
                                            modifier = Modifier.size(15.dp)
                                        )
                                        Text(
                                            text = "Interrompi",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = SalottoColors.StatusDanger
                                        )
                                    }
                                }
                            }
                        }

                        val canSend = !isGenerating && composerValue.text.isNotBlank()
                        val boxBorder = if (isComposerFocused) {
                            MaterialTheme.colorScheme.primary.copy(alpha = 0.68f)
                        } else {
                            salottoBorderMedium()
                        }

                        Surface(
                            shape = MaterialTheme.shapes.medium,
                            color = salottoInputBackground(),
                            border = BorderStroke(1.dp, boxBorder),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                                verticalAlignment = Alignment.Bottom,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .align(Alignment.CenterVertically)
                                        .padding(vertical = 6.dp)
                                ) {
                                    if (composerValue.text.isEmpty()) {
                                        Text(
                                            text = "Scrivi cosa dici o fai…",
                                            style = MaterialTheme.typography.bodyMedium.copy(
                                                fontSize = 15.sp,
                                                lineHeight = 22.sp
                                            ),
                                            color = salottoTextMuted()
                                        )
                                    }
                                    BasicTextField(
                                        value = composerValue,
                                        onValueChange = { composerValue = it },
                                        textStyle = MaterialTheme.typography.bodyMedium.copy(
                                            fontSize = 15.sp,
                                            lineHeight = 22.sp,
                                            color = MaterialTheme.colorScheme.onSurface
                                        ),
                                        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                        maxLines = 5,
                                        keyboardOptions = KeyboardOptions(
                                            capitalization = KeyboardCapitalization.Sentences
                                        ),
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .focusRequester(composerFocusRequester)
                                            .onFocusChanged { isComposerFocused = it.isFocused }
                                    )
                                }

                                Surface(
                                    onClick = {
                                        if (canSend) {
                                            val text = composerValue.text
                                            val accepted = onSendMessage(text)
                                            if (accepted) {
                                                composerValue = TextFieldValue("")
                                            }
                                        }
                                    },
                                    enabled = canSend,
                                    shape = MaterialTheme.shapes.small,
                                    color = if (canSend) {
                                        MaterialTheme.colorScheme.primary
                                    } else {
                                        MaterialTheme.colorScheme.surfaceVariant
                                    },
                                    modifier = Modifier.height(38.dp)
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Rounded.Send,
                                            contentDescription = "Invia",
                                            tint = if (canSend) {
                                                MaterialTheme.colorScheme.onPrimary
                                            } else {
                                                salottoTextMuted()
                                            },
                                            modifier = Modifier.size(16.dp)
                                        )
                                        Text(
                                            text = "Invia",
                                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                            color = if (canSend) {
                                                MaterialTheme.colorScheme.onPrimary
                                            } else {
                                                salottoTextMuted()
                                            }
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun MessageBubbleCard(
    msg: Message,
    isStreaming: Boolean,
    readerPrefs: ReaderVisualPrefs,
    onRegenerate: () -> Unit,
    onSwitchVariant: (Int) -> Unit,
    onEdit: () -> Unit,
    onRewind: () -> Unit,
    isSavingToLorebook: Boolean = false,
    canSaveToLorebook: Boolean = true,
    onSaveToLorebook: () -> Unit = {}
) {
    val isUser = msg.role == "user"
    val rawText = msg.variants.getOrNull(msg.activeVariant).orEmpty()
    val variantsTotal = msg.variants.size.coerceAtLeast(1)
    var menuExpanded by remember { mutableStateOf(false) }

    val borderColor = if (isUser) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline
    val bgColor = if (isUser) MaterialTheme.colorScheme.surfaceVariant else MaterialTheme.colorScheme.surface

    Surface(
        shape = RoundedCornerShape(14.dp),
        color = bgColor,
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, borderColor.copy(alpha = if (isUser) 0.55f else 0.3f), RoundedCornerShape(14.dp))
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.weight(1f)
                ) {
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(MaterialTheme.colorScheme.primary.copy(alpha = 0.18f)),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = msg.avatarInitials.ifEmpty { if (isUser) "TU" else "AI" },
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.Bold,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    Column {
                        Text(
                            text = msg.speakerName,
                            style = MaterialTheme.typography.titleMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        if (msg.timestamp.isNotBlank() || isStreaming) {
                            Text(
                                text = if (isStreaming) "Sta scrivendo…" else msg.timestamp,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (isStreaming) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }

                if (!isStreaming) {
                    Box {
                        IconButton(onClick = { menuExpanded = true }, modifier = Modifier.size(32.dp)) {
                            Icon(Icons.Rounded.MoreVert, contentDescription = "Azioni messaggio")
                        }
                        DropdownMenu(
                            expanded = menuExpanded,
                            onDismissRequest = { menuExpanded = false }
                        ) {
                            if (!isUser) {
                                DropdownMenuItem(
                                    text = { Text("Rigenera risposta") },
                                    leadingIcon = { Icon(Icons.Rounded.Refresh, contentDescription = null) },
                                    onClick = {
                                        menuExpanded = false
                                        onRegenerate()
                                    }
                                )
                            }
                            DropdownMenuItem(
                                text = { Text("Modifica") },
                                leadingIcon = { Icon(Icons.Rounded.Edit, contentDescription = null) },
                                onClick = {
                                    menuExpanded = false
                                    onEdit()
                                }
                            )
                            DropdownMenuItem(
                                text = {
                                    Text(if (isSavingToLorebook) "Salvataggio nel Lorebook…" else "Salva nel Lorebook")
                                },
                                leadingIcon = { Icon(Icons.Rounded.AutoStories, contentDescription = null) },
                                enabled = canSaveToLorebook,
                                onClick = {
                                    menuExpanded = false
                                    onSaveToLorebook()
                                }
                            )
                            DropdownMenuItem(
                                text = { Text("Torna a questo punto") },
                                leadingIcon = { Icon(Icons.Rounded.History, contentDescription = null) },
                                onClick = {
                                    menuExpanded = false
                                    onRewind()
                                }
                            )
                        }
                    }
                }
            }

            val thoughtBgColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.14f)
            val styledBody = remember(rawText, readerPrefs.darkTheme, thoughtBgColor) {
                formatLiteraryText(
                    raw = if (rawText.isEmpty() && isStreaming) "…" else rawText,
                    actionColor = if (readerPrefs.darkTheme) SalottoColors.DarkTextSecondary else SalottoColors.LightTextSecondary,
                    dialogueColor = if (readerPrefs.darkTheme) SalottoColors.DarkTextPrimary else SalottoColors.LightTextPrimary,
                    thoughtColor = if (readerPrefs.darkTheme) SalottoColors.DarkTextSecondary else SalottoColors.LightTextSecondary,
                    thoughtBackground = thoughtBgColor
                )
            }
            Text(
                text = styledBody,
                fontFamily = if (readerPrefs.serifFont) FontFamily.Serif else FontFamily.SansSerif,
                fontSize = readerPrefs.fontSizeSp.sp,
                lineHeight = (readerPrefs.fontSizeSp * 1.62f).sp
            )

            if (!isUser && variantsTotal > 1 && !isStreaming) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.End
                ) {
                    IconButton(
                        onClick = { onSwitchVariant((msg.activeVariant - 1).coerceAtLeast(0)) },
                        enabled = msg.activeVariant > 0,
                        modifier = Modifier.size(28.dp)
                    ) {
                        Icon(Icons.Rounded.ChevronLeft, contentDescription = "Variante precedente")
                    }
                    Text(
                        text = "${msg.activeVariant + 1} / $variantsTotal",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    IconButton(
                        onClick = { onSwitchVariant((msg.activeVariant + 1).coerceAtMost(variantsTotal - 1)) },
                        enabled = msg.activeVariant < variantsTotal - 1,
                        modifier = Modifier.size(28.dp)
                    ) {
                        Icon(Icons.Rounded.ChevronRight, contentDescription = "Variante successiva")
                    }
                }
            }
        }
    }
}

private fun findMatchingThoughtEnd(text: String, openIdx: Int): Int {
    val len = text.length
    var j = openIdx + 2
    var thoughtDepth = 1
    var singleDepth = 0
    while (j < len) {
        val ch = text[j]
        if (ch == '(' && j + 1 < len && text[j + 1] == '(') {
            thoughtDepth += 1
            j += 2
        } else if (ch == '(') {
            singleDepth += 1
            j += 1
        } else if (ch == ')') {
            if (singleDepth > 0) {
                singleDepth -= 1
                j += 1
            } else if (j + 1 < len && text[j + 1] == ')') {
                thoughtDepth -= 1
                j += 2
                if (thoughtDepth == 0) return j
            } else {
                j += 1
            }
        } else {
            j += 1
        }
    }
    return -1
}

internal fun formatLiteraryText(
    raw: String,
    actionColor: Color,
    dialogueColor: Color,
    thoughtColor: Color = actionColor,
    thoughtBackground: Color = Color.Transparent
): AnnotatedString = buildAnnotatedString {
    val len = raw.length
    var lastThoughtClose = raw.lastIndexOf("))")
    val lastGuillemetClose = raw.lastIndexOf('»')
    val lastAsterisk = raw.lastIndexOf('*')
    var cachedCloseG = -1
    var cachedNl = -1
    var plainStart = 0
    var i = 0

    fun nextNewlineAfter(pos: Int): Int {
        if (cachedNl <= pos) {
            val found = raw.indexOf('\n', pos + 1)
            cachedNl = if (found == -1) len else found
        }
        return cachedNl
    }

    fun flushPlain(endIdx: Int) {
        if (endIdx > plainStart) {
            append(raw.substring(plainStart, endIdx))
        }
    }

    while (i < len) {
        val ch = raw[i]
        if (ch == '(' && i + 1 < len && raw[i + 1] == '(' && i + 2 < lastThoughtClose) {
            val thoughtEnd = findMatchingThoughtEnd(raw, i)
            if (thoughtEnd > i + 4) {
                flushPlain(i)
                val inner = raw.substring(i + 2, thoughtEnd - 2)
                withStyle(
                    SpanStyle(
                        fontStyle = FontStyle.Italic,
                        color = thoughtColor,
                        background = thoughtBackground
                    )
                ) {
                    append(" ◦ $inner ")
                }
                i = thoughtEnd
                plainStart = i
                continue
            }
            if (thoughtEnd == i + 4) {
                i = thoughtEnd
                continue
            }
            lastThoughtClose = -1
        } else if (ch == '«' && i < lastGuillemetClose) {
            if (cachedCloseG <= i) {
                cachedCloseG = raw.indexOf('»', i + 1)
            }
            val closeG = cachedCloseG
            val nextOpenG = raw.indexOf('«', i + 1)
            if (closeG != -1 && (nextOpenG == -1 || closeG < nextOpenG) && closeG < nextNewlineAfter(i)) {
                flushPlain(i)
                withStyle(SpanStyle(fontWeight = FontWeight.Medium, color = dialogueColor)) {
                    append(raw.substring(i, closeG + 1))
                }
                i = closeG + 1
                plainStart = i
                continue
            }
        } else if (
            ch == '*' &&
            (i + 1 >= len || raw[i + 1] != '*') &&
            (i == 0 || raw[i - 1] != '*') &&
            i < lastAsterisk
        ) {
            val closeA = raw.indexOf('*', i + 1)
            if (closeA > i + 1 && (closeA + 1 >= len || raw[closeA + 1] != '*') && closeA < nextNewlineAfter(i)) {
                flushPlain(i)
                withStyle(SpanStyle(fontStyle = FontStyle.Italic, color = actionColor)) {
                    append(raw.substring(i + 1, closeA))
                }
                i = closeA + 1
                plainStart = i
                continue
            }
        }
        i += 1
    }
    flushPlain(len)
}

/** Inserisce una coppia di simboli (*...* o «...») posizionando il cursore al centro se non c'è testo selezionato. */
internal fun insertFormattingPair(
    current: TextFieldValue,
    openToken: String,
    closeToken: String
): TextFieldValue {
    val text = current.text
    val start = current.selection.min.coerceIn(0, text.length)
    val end = current.selection.max.coerceIn(0, text.length)
    if (end > start) {
        val selected = text.substring(start, end)
        val wrapped = "$openToken$selected$closeToken"
        val newText = text.replaceRange(start, end, wrapped)
        return TextFieldValue(
            text = newText,
            selection = TextRange(start + wrapped.length)
        )
    }
    val before = text.substring(0, start)
    val after = text.substring(end)
    val needsSpace = before.isNotEmpty() &&
        !before.last().isWhitespace() &&
        before.last() != '(' &&
        before.last() != '['
    val prefix = if (needsSpace) " $openToken" else openToken
    val newText = before + prefix + closeToken + after
    val caret = before.length + prefix.length
    return TextFieldValue(
        text = newText,
        selection = TextRange(caret)
    )
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun DirectorBottomSheet(
    state: CompanionUiState,
    story: Story,
    onDismiss: () -> Unit,
    onPatchSettings: (StorySettingsPatch, String?) -> Unit,
    onToggleGlobalDirector: (Boolean) -> Unit,
    onStartAiOnPc: (String) -> Unit,
    onTriggerLoreEvent: () -> Unit,
    onUpdateMemory: (String, String, Boolean) -> Unit,
    onRegenerateMemory: () -> Unit,
    onAddLorebookEntry: (String, String, String, Boolean) -> Unit,
    onToggleLorebookEntry: (String) -> Unit,
    onDeleteLorebookEntry: (String) -> Unit,
    onToggleSimulationMode: (Boolean) -> Unit,
    onUpdateReaderPrefs: ((ReaderVisualPrefs) -> ReaderVisualPrefs) -> Unit
) {
    var tabIdx by remember { mutableIntStateOf(0) }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 24.dp)
        ) {
            PrimaryTabRow(selectedTabIndex = tabIdx) {
                Tab(selected = tabIdx == 0, onClick = { tabIdx = 0 }, text = { Text("Regia") })
                Tab(selected = tabIdx == 1, onClick = { tabIdx = 1 }, text = { Text("Memoria") })
                Tab(selected = tabIdx == 2, onClick = { tabIdx = 2 }, text = { Text("Lorebook") })
                Tab(selected = tabIdx == 3, onClick = { tabIdx = 3 }, text = { Text("Aspetto") })
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .imePadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                when (tabIdx) {
                    0 -> {
                        // Regia: Esplicito, Stile, Doppia AI
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Modalità Esplicita", style = MaterialTheme.typography.titleMedium)
                                Text(
                                    text = "Consente contenuti adulti consensuali mantenendo stile e psicologia.",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = story.settings.explicitMode,
                                onCheckedChange = {
                                    onPatchSettings(StorySettingsPatch(explicitMode = it), null)
                                }
                            )
                        }

                        HorizontalDivider()

                        Text("Stile Letterario", style = MaterialTheme.typography.titleMedium)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            LITERARY_STYLES.forEach { style ->
                                FilterChip(
                                    selected = story.settings.literaryStyle == style.id,
                                    onClick = {
                                        onPatchSettings(
                                            StorySettingsPatch(literaryStyle = style.id),
                                            "Stile: ${style.label}"
                                        )
                                    },
                                    label = { Text(style.label) }
                                )
                            }
                        }

                        HorizontalDivider()

                        Text("Doppia AI Locale sul PC", style = MaterialTheme.typography.titleMedium)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("AI Attore (${state.dualAi.actorDevice})", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    text = "${state.dualAi.actorModelName} [${state.dualAi.actorStatus}]",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            if (state.dualAi.actorStatus != "ready") {
                                OutlinedButton(
                                    enabled = !state.startingActorOnPc && state.dualAi.actorStatus != "starting",
                                    shape = MaterialTheme.shapes.small,
                                    onClick = { onStartAiOnPc("actor") }
                                ) {
                                    Text(
                                        if (state.startingActorOnPc || state.dualAi.actorStatus == "starting") "Avvio…" else "Avvia"
                                    )
                                }
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("AI Regista (${state.dualAi.directorDevice})", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    text = "${state.dualAi.directorModelName} [${state.dualAi.directorStatus}]",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = state.directorEnabled,
                                onCheckedChange = onToggleGlobalDirector
                            )
                        }
                        if (state.directorEnabled && state.dualAi.directorStatus != "ready") {
                            OutlinedButton(
                                enabled = !state.startingDirectorOnPc && state.dualAi.directorStatus != "starting",
                                shape = MaterialTheme.shapes.small,
                                onClick = { onStartAiOnPc("director") },
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Text(
                                    if (state.startingDirectorOnPc || state.dualAi.directorStatus == "starting") {
                                        "Avvio AI Regista sul PC…"
                                    } else {
                                        "Avvia AI Regista sul PC"
                                    }
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Coerenza Massima (Regia Pre-Turno)", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    text = "Prima che l'Attore risponda, la Regista controlla posizioni, oggetti, vestiti e genere (~1–2s).",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = story.settings.preTurnDirector,
                                enabled = state.directorEnabled,
                                onCheckedChange = { enabled ->
                                    onPatchSettings(
                                        StorySettingsPatch(preTurnDirector = enabled),
                                        if (enabled) "Coerenza Massima attivata" else "Coerenza Massima disattivata"
                                    )
                                }
                            )
                        }

                        HorizontalDivider()

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Auto-salvataggio nel Lorebook (Archetipi)", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    text = "La Regista archivia automaticamente nel Lorebook oggetti chiave, segreti, patti e svolte secondo i cliché del genere.",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = story.settings.autoLoreArchive,
                                enabled = state.directorEnabled,
                                onCheckedChange = { enabled ->
                                    onPatchSettings(
                                        StorySettingsPatch(autoLoreArchive = enabled),
                                        if (enabled) "Auto-salvataggio Lorebook attivato" else "Auto-salvataggio Lorebook disattivato"
                                    )
                                }
                            )
                        }

                        HorizontalDivider()

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text("Eventi dal Lorebook (Cliché Narrativi)", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    text = "La Regista sfrutta le voci attive del Lorebook e i classici cliché della narrazione per creare imprevisti credibili.",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = story.settings.loreEventsEnabled,
                                enabled = state.directorEnabled,
                                onCheckedChange = { enabled ->
                                    onPatchSettings(
                                        StorySettingsPatch(loreEventsEnabled = enabled),
                                        if (enabled) "Eventi automatici Lorebook attivati" else "Eventi automatici Lorebook disattivati"
                                    )
                                }
                            )
                        }

                        val loreFreqOptions = listOf(
                            "low" to "Raro",
                            "medium" to "Equilibrato",
                            "high" to "Vivace"
                        )
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            loreFreqOptions.forEach { (freqId, label) ->
                                FilterChip(
                                    selected = story.settings.loreEventsFrequency == freqId,
                                    enabled = state.directorEnabled && story.settings.loreEventsEnabled,
                                    onClick = {
                                        onPatchSettings(
                                            StorySettingsPatch(loreEventsFrequency = freqId),
                                            "Ritmo eventi Lorebook: $label"
                                        )
                                    },
                                    label = { Text(label) }
                                )
                            }
                        }

                        val usableLoreCount = story.lorebook.count {
                            it.enabled && (it.title.isNotBlank() || it.content.isNotBlank())
                        }
                        val sheetGenerating = state.streamingMessageId != null || state.isSending
                        Button(
                            onClick = onTriggerLoreEvent,
                            enabled = !sheetGenerating && usableLoreCount > 0,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                if (usableLoreCount > 0) {
                                    "⚡ Lancia evento dal Lorebook ora ($usableLoreCount)"
                                } else {
                                    "⚡ Aggiungi una voce al Lorebook per lanciare eventi"
                                }
                            )
                        }

                        if (state.dualAi.actorStatus != "ready") {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = "Usa Prova simulata (nessun modello attivo)",
                                    style = MaterialTheme.typography.bodyMedium,
                                    modifier = Modifier.weight(1f)
                                )
                                Switch(
                                    checked = state.simulationFallback,
                                    onCheckedChange = onToggleSimulationMode
                                )
                            }
                        }
                    }

                    1 -> {
                        var summaryDraft by remember(story.id, story.memory.summary) {
                            mutableStateOf(story.memory.summary)
                        }
                        var notesDraft by remember(story.id, story.memory.directorNotes) {
                            mutableStateOf(story.memory.directorNotes)
                        }
                        var lockedDraft by remember(story.id, story.memory.lockedByUser) {
                            mutableStateOf(story.memory.lockedByUser)
                        }
                        var showConfirmRegenLocked by remember { mutableStateOf(false) }

                        if (showConfirmRegenLocked) {
                            AlertDialog(
                                onDismissRequest = { showConfirmRegenLocked = false },
                                title = { Text("Rigenerare la Memoria?") },
                                text = {
                                    Text("La memoria è bloccata contro le modifiche automatiche. Vuoi rigenerarla comunque da zero in italiano a partire dagli ultimi scambi e dal Lorebook? Il blocco resterà attivo.")
                                },
                                confirmButton = {
                                    Button(
                                        shape = MaterialTheme.shapes.small,
                                        onClick = {
                                            showConfirmRegenLocked = false
                                            onRegenerateMemory()
                                        }
                                    ) {
                                        Text("Rigenera adesso")
                                    }
                                },
                                dismissButton = {
                                    TextButton(onClick = { showConfirmRegenLocked = false }) {
                                        Text("Annulla")
                                    }
                                }
                            )
                        }

                        Text("Memoria Lunga della Storia", style = MaterialTheme.typography.titleMedium)
                        Text(
                            text = "Dopo ogni turno l'AI Regista aggiorna i fatti osservabili e lo Stato Fisico di Scena, escludendo sempre i tuoi pensieri privati tra ((...)).",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        OutlinedTextField(
                            value = summaryDraft,
                            onValueChange = { summaryDraft = it },
                            label = { Text("Riassunto eventi (fatti osservabili)") },
                            shape = MaterialTheme.shapes.medium,
                            colors = salottoTextFieldColors(),
                            minLines = 4,
                            maxLines = 8,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = notesDraft,
                            onValueChange = { notesDraft = it },
                            label = { Text("Stato fisico di scena & appunti Regia") },
                            placeholder = { Text("Luoghi, porte, abbigliamento, azioni in corso e limiti di percezione…") },
                            shape = MaterialTheme.shapes.medium,
                            colors = salottoTextFieldColors(),
                            minLines = 3,
                            maxLines = 6,
                            modifier = Modifier.fillMaxWidth()
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(
                                checked = lockedDraft,
                                onCheckedChange = { lockedDraft = it }
                            )
                            Text("Blocca memoria (impedisci modifiche automatiche del Regista)")
                        }
                        val sheetGenerating = state.streamingMessageId != null || state.isSending
                        Button(
                            onClick = { onUpdateMemory(summaryDraft, notesDraft, lockedDraft) },
                            enabled = !state.regeneratingMemory,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text("Salva Memoria Lunga")
                        }
                        OutlinedButton(
                            onClick = {
                                if (story.memory.lockedByUser || lockedDraft) {
                                    showConfirmRegenLocked = true
                                } else {
                                    onRegenerateMemory()
                                }
                            },
                            enabled = !state.regeneratingMemory && !sheetGenerating,
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                if (state.regeneratingMemory) {
                                    "Rigenerazione memoria in corso…"
                                } else {
                                    "↻ Rigenera Memoria Regia da zero"
                                }
                            )
                        }
                    }

                    2 -> {
                        var newTitle by remember { mutableStateOf("") }
                        var newKeywords by remember { mutableStateOf("") }
                        var newContent by remember { mutableStateOf("") }
                        var newAlways by remember { mutableStateOf(false) }

                        Text("Voci Lorebook (${story.lorebook.size})", style = MaterialTheme.typography.titleMedium)
                        story.lorebook.forEach { entry ->
                            Card(
                                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant)
                            ) {
                                Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween
                                    ) {
                                        Text(entry.title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                                        Switch(
                                            checked = entry.enabled,
                                            onCheckedChange = { onToggleLorebookEntry(entry.id) }
                                        )
                                        IconButton(onClick = { onDeleteLorebookEntry(entry.id) }) {
                                            Icon(Icons.Rounded.DeleteOutline, contentDescription = "Elimina voce")
                                        }
                                    }
                                    if (entry.keywords.isNotEmpty()) {
                                        Text(
                                            text = "Parole chiave: ${entry.keywords.joinToString(", ")}",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                    Text(entry.content, style = MaterialTheme.typography.bodyMedium)
                                }
                            }
                        }

                        HorizontalDivider()
                        Text("Nuova voce Lorebook", style = MaterialTheme.typography.titleMedium)
                        OutlinedTextField(
                            value = newTitle,
                            onValueChange = { newTitle = it },
                            label = { Text("Titolo") },
                            singleLine = true,
                            shape = MaterialTheme.shapes.medium,
                            colors = salottoTextFieldColors(),
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = newKeywords,
                            onValueChange = { newKeywords = it },
                            label = { Text("Parole chiave (separate da virgola)") },
                            singleLine = true,
                            shape = MaterialTheme.shapes.medium,
                            colors = salottoTextFieldColors(),
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = newContent,
                            onValueChange = { newContent = it },
                            label = { Text("Descrizione") },
                            shape = MaterialTheme.shapes.medium,
                            colors = salottoTextFieldColors(),
                            minLines = 2,
                            modifier = Modifier.fillMaxWidth()
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(checked = newAlways, onCheckedChange = { newAlways = it })
                            Text("Sempre attiva in ogni turno")
                        }
                        Button(
                            onClick = {
                                if (newTitle.isNotBlank() && newContent.isNotBlank()) {
                                    onAddLorebookEntry(newTitle, newKeywords, newContent, newAlways)
                                    newTitle = ""
                                    newKeywords = ""
                                    newContent = ""
                                    newAlways = false
                                }
                            },
                            enabled = newTitle.isNotBlank() && newContent.isNotBlank(),
                            shape = MaterialTheme.shapes.small,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text("Aggiungi al Lorebook")
                        }
                    }

                    3 -> {
                        Text("Lettura sullo Smartphone", style = MaterialTheme.typography.titleMedium)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Tema Scuro Salotto")
                            Switch(
                                checked = state.readerPrefs.darkTheme,
                                onCheckedChange = { v -> onUpdateReaderPrefs { it.copy(darkTheme = v) } }
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Carattere letterario con grazie (Serif)")
                            Switch(
                                checked = state.readerPrefs.serifFont,
                                onCheckedChange = { v -> onUpdateReaderPrefs { it.copy(serifFont = v) } }
                            )
                        }
                        Text("Dimensione testo: ${state.readerPrefs.fontSizeSp} sp")
                        Slider(
                            value = state.readerPrefs.fontSizeSp.toFloat(),
                            onValueChange = { v -> onUpdateReaderPrefs { it.copy(fontSizeSp = v.toInt()) } },
                            valueRange = 14f..24f,
                            steps = 9
                        )
                    }
                }
            }
        }
    }
}
