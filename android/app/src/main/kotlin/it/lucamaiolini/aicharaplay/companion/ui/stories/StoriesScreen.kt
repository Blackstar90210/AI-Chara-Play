package it.lucamaiolini.aicharaplay.companion.ui.stories

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.LinkOff
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import it.lucamaiolini.aicharaplay.companion.BuildConfig
import it.lucamaiolini.aicharaplay.companion.CompanionUiState
import it.lucamaiolini.aicharaplay.companion.network.LITERARY_STYLES
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoPanelCard
import it.lucamaiolini.aicharaplay.companion.ui.components.SalottoVersionPill
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoBorderSubtle
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoExplicitAccent
import it.lucamaiolini.aicharaplay.companion.ui.components.salottoTextFieldColors
import it.lucamaiolini.aicharaplay.companion.ui.theme.SalottoColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StoriesScreen(
    state: CompanionUiState,
    onOpenStory: (String) -> Unit,
    onCreateStory: (title: String, characterIds: List<String>, personaId: String?, scenarioId: String?) -> Unit,
    onDeleteStory: (String) -> Unit,
    onOpenUpdates: () -> Unit = {},
    onDisconnect: () -> Unit
) {
    var searchQuery by remember { mutableStateOf("") }
    var showCreateDialog by remember { mutableStateOf(false) }
    var pendingDeleteStory by remember { mutableStateOf<Story?>(null) }

    val filtered = remember(state.stories, searchQuery) {
        val q = searchQuery.trim().lowercase()
        if (q.isEmpty()) state.stories
        else state.stories.filter { it.title.lowercase().contains(q) }
    }

    if (showCreateDialog) {
        CreateStoryDialog(
            state = state,
            onDismiss = { showCreateDialog = false },
            onConfirm = { title, charIds, personaId, scenarioId ->
                showCreateDialog = false
                onCreateStory(title, charIds, personaId, scenarioId)
            }
        )
    }

    if (pendingDeleteStory != null) {
        val target = pendingDeleteStory!!
        AlertDialog(
            onDismissRequest = { pendingDeleteStory = null },
            title = { Text("Eliminare la storia?") },
            text = { Text("Vuoi eliminare «${target.title}» dal database del PC? L'operazione non è reversibile.") },
            confirmButton = {
                TextButton(onClick = {
                    pendingDeleteStory = null
                    onDeleteStory(target.id)
                }) {
                    Text("Elimina", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingDeleteStory = null }) {
                    Text("Annulla")
                }
            }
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
                    title = {
                        Column {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Text("Archivio Storie", style = MaterialTheme.typography.titleLarge)
                                SalottoVersionPill(version = BuildConfig.VERSION_NAME)
                            }
                            val aiLabel = if (state.dualAi.actorStatus == "ready") {
                                "Attore GPU pronto"
                            } else {
                                "Prova simulata attiva"
                            }
                            Text(
                                text = (if (state.sseConnected) "Wi-Fi live · " else "Riconnessione… · ") + aiLabel,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (state.sseConnected) SalottoColors.StatusOk else SalottoColors.StatusWarn
                            )
                        }
                    },
                    actions = {
                        IconButton(onClick = onOpenUpdates) {
                            BadgedBox(
                                badge = {
                                    if (state.appUpdate.updateAvailable) {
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
                        IconButton(onClick = onDisconnect) {
                            Icon(
                                imageVector = Icons.Rounded.LinkOff,
                                contentDescription = "Scollega dal PC"
                            )
                        }
                    }
                )
                HorizontalDivider(thickness = 1.dp, color = salottoBorderSubtle())
            }
        },
        floatingActionButton = {
            FloatingActionButton(
                onClick = { showCreateDialog = true },
                shape = MaterialTheme.shapes.medium,
                containerColor = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary
            ) {
                Icon(Icons.Rounded.Add, contentDescription = "Nuova Storia")
            }
        }
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .consumeWindowInsets(innerPadding)
                .imePadding()
                .padding(horizontal = 16.dp)
        ) {
            OutlinedTextField(
                value = searchQuery,
                onValueChange = { searchQuery = it },
                placeholder = { Text("Cerca una storia…") },
                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                singleLine = true,
                shape = MaterialTheme.shapes.medium,
                colors = salottoTextFieldColors(),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 10.dp)
            )

            if (filtered.isEmpty()) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        text = "Nessuna storia trovata",
                        style = MaterialTheme.typography.titleMedium
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "Premi + per iniziare una nuova avventura vuota e scegliere chi fa la prima mossa.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            } else {
                LazyColumn(
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.fillMaxSize()
                ) {
                    items(filtered, key = { it.id }) { story ->
                        StoryCardItem(
                            story = story,
                            state = state,
                            onClick = { onOpenStory(story.id) },
                            onDelete = { pendingDeleteStory = story }
                        )
                    }
                    item { Spacer(modifier = Modifier.height(80.dp)) }
                }
            }
        }
    }
}

@Composable
private fun StoryCardItem(
    story: Story,
    state: CompanionUiState,
    onClick: () -> Unit,
    onDelete: () -> Unit
) {
    val styleLabel = LITERARY_STYLES.firstOrNull { it.id == story.settings.literaryStyle }?.label ?: "Gotico"
    val charNames = story.activeCharacterIds.mapNotNull { cid ->
        state.characters.firstOrNull { it.id == cid }?.name
    }
    val lastText = story.messages.lastOrNull()?.let { msg ->
        msg.variants.getOrNull(msg.activeVariant).orEmpty()
    } ?: "Scena pronta — scegli chi inizia."

    SalottoPanelCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    text = story.title,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                IconButton(onClick = onDelete, modifier = Modifier.size(32.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.DeleteOutline,
                        contentDescription = "Elimina storia",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                BadgeChip(text = styleLabel, highlight = false)
                if (story.settings.explicitMode) {
                    BadgeChip(text = "Esplicito ON", highlight = true)
                }
                BadgeChip(
                    text = if (story.messages.size == 1) "1 turno" else "${story.messages.size} turni",
                    highlight = false
                )
            }

            if (charNames.isNotEmpty()) {
                Text(
                    text = charNames.joinToString(" · "),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary
                )
            }

            Text(
                text = lastText,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun BadgeChip(text: String, highlight: Boolean) {
    val explicitAccent = salottoExplicitAccent()
    Surface(
        shape = RoundedCornerShape(999.dp),
        color = if (highlight) explicitAccent.copy(alpha = 0.18f) else MaterialTheme.colorScheme.surfaceVariant,
        border = BorderStroke(
            1.dp,
            if (highlight) explicitAccent.copy(alpha = 0.48f) else salottoBorderSubtle()
        )
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            color = if (highlight) explicitAccent else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 9.dp, vertical = 3.dp)
        )
    }
}

@Composable
private fun CreateStoryDialog(
    state: CompanionUiState,
    onDismiss: () -> Unit,
    onConfirm: (title: String, characterIds: List<String>, personaId: String?, scenarioId: String?) -> Unit
) {
    var title by remember { mutableStateOf("") }
    var selectedCharId by remember { mutableStateOf(state.characters.firstOrNull()?.id) }
    var selectedPersonaId by remember {
        mutableStateOf(state.personas.firstOrNull { it.isDefault }?.id ?: state.personas.firstOrNull()?.id)
    }
    var selectedScenarioId by remember { mutableStateOf<String?>(null) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Nuova Storia") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text("Titolo della storia") },
                    placeholder = { Text("es. Notte a Venezia") },
                    singleLine = true,
                    shape = MaterialTheme.shapes.medium,
                    colors = salottoTextFieldColors(),
                    modifier = Modifier.fillMaxWidth()
                )

                Text("Personaggio AI", style = MaterialTheme.typography.labelMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    state.characters.take(3).forEach { ch ->
                        AssistChip(
                            onClick = { selectedCharId = ch.id },
                            label = { Text(ch.name, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                        )
                    }
                }
                val chosenChar = state.characters.firstOrNull { it.id == selectedCharId }
                if (chosenChar != null) {
                    Text(
                        text = "Selezionato: ${chosenChar.name}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.primary
                    )
                }

                if (state.scenarios.isNotEmpty()) {
                    Text("Scenario (opzionale)", style = MaterialTheme.typography.labelMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        AssistChip(
                            onClick = { selectedScenarioId = null },
                            label = { Text("Libero") }
                        )
                        state.scenarios.take(2).forEach { sc ->
                            AssistChip(
                                onClick = { selectedScenarioId = sc.id },
                                label = { Text(sc.title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                shape = MaterialTheme.shapes.small,
                onClick = {
                    val chars = listOfNotNull(selectedCharId)
                    onConfirm(title, chars, selectedPersonaId, selectedScenarioId)
                }
            ) {
                Text("Crea storia")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Annulla")
            }
        }
    )
}
