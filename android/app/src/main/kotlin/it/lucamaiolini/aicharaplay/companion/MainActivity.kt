package it.lucamaiolini.aicharaplay.companion

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.lucamaiolini.aicharaplay.companion.ui.chat.ChatScreen
import it.lucamaiolini.aicharaplay.companion.ui.pairing.PairingScreen
import it.lucamaiolini.aicharaplay.companion.ui.stories.StoriesScreen
import it.lucamaiolini.aicharaplay.companion.ui.theme.AICharaPlayTheme
import it.lucamaiolini.aicharaplay.companion.ui.updates.UpdatesDialog

class MainActivity : ComponentActivity() {

    private val viewModel: CompanionViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val state by viewModel.ui.collectAsStateWithLifecycle()
            val dark = state.readerPrefs.darkTheme
            LaunchedEffect(dark) {
                val barStyle = if (dark) {
                    SystemBarStyle.dark(Color.TRANSPARENT)
                } else {
                    SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                }
                enableEdgeToEdge(statusBarStyle = barStyle, navigationBarStyle = barStyle)
            }
            val explicitActive = state.destination == AppDestination.CHAT &&
                (state.activeStory?.settings?.explicitMode == true)

            AICharaPlayTheme(
                darkTheme = dark,
                explicitMode = explicitActive
            ) {
                CompanionAppRoot(
                    state = state,
                    viewModel = viewModel
                )
            }
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.onAppResumed()
    }
}

@Composable
private fun CompanionAppRoot(
    state: CompanionUiState,
    viewModel: CompanionViewModel
) {
    val snackbarHostState = remember { SnackbarHostState() }
    var showUpdatesDialog by rememberSaveable { mutableStateOf(false) }

    if (showUpdatesDialog) {
        UpdatesDialog(
            updateState = state.appUpdate,
            onDismiss = { showUpdatesDialog = false },
            onToggleIncludePrereleases = viewModel::setIncludePrereleases,
            onCheckUpdates = viewModel::checkForAppUpdates,
            onDownloadAndInstall = viewModel::downloadAndInstallAppUpdate,
            onCancelDownload = viewModel::cancelAppUpdateDownload,
            onInstallDownloaded = viewModel::installDownloadedAppUpdate,
            onOpenInstallPermissionSettings = viewModel::openInstallPermissionSettings
        )
    }

    LaunchedEffect(state.toastMessage) {
        val msg = state.toastMessage
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            viewModel.consumeToast()
        }
    }

    if (state.destination == AppDestination.CHAT) {
        BackHandler {
            viewModel.backToStories()
        }
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
        snackbarHost = {
            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .navigationBarsPadding()
                    .imePadding()
            )
        }
    ) { _ ->
        Box(
            modifier = Modifier.fillMaxSize()
        ) {
            when (state.destination) {
                AppDestination.PAIRING -> PairingScreen(
                    state = state,
                    onEndpointChange = viewModel::updateEndpointText,
                    onPinChange = viewModel::updatePinText,
                    onQrScanned = viewModel::applyQrScanned,
                    onCheckPing = viewModel::checkServerPing,
                    onPair = viewModel::pairWithPin,
                    onReconnectSaved = viewModel::reconnectSavedSession,
                    onForgetSaved = viewModel::disconnectFromPc,
                    onOpenUpdates = { showUpdatesDialog = true },
                    onUseEmulatorPreset = viewModel::applyEmulatorPreset
                )

                AppDestination.STORIES -> StoriesScreen(
                    state = state,
                    onOpenStory = viewModel::openStory,
                    onCreateStory = viewModel::createStory,
                    onDeleteStory = viewModel::deleteStory,
                    onOpenUpdates = { showUpdatesDialog = true },
                    onDisconnect = viewModel::disconnectFromPc
                )

                AppDestination.CHAT -> ChatScreen(
                    state = state,
                    onBack = viewModel::backToStories,
                    onToggleExplicit = viewModel::toggleExplicitMode,
                    onStartWithAi = viewModel::startStoryWithAi,
                    onTriggerLoreEvent = viewModel::triggerLoreEvent,
                    onSendMessage = viewModel::sendMessage,
                    onStopGeneration = viewModel::stopGeneration,
                    onRegenerateVariant = viewModel::regenerateVariant,
                    onSwitchVariant = viewModel::switchVariant,
                    onEditMessage = viewModel::editMessage,
                    onRewindToMessage = viewModel::rewindToMessage,
                    onExtractLorebookFromMessage = viewModel::extractLorebookFromMessage,
                    onSelectTargetCharacter = viewModel::setTargetCharacter,
                    onPatchSettings = viewModel::patchStorySettings,
                    onToggleGlobalDirector = viewModel::toggleGlobalDirector,
                    onStartAiOnPc = viewModel::startAiEnginesOnPc,
                    onDismissAiStartWarning = viewModel::dismissAiStartWarning,
                    onUpdateMemory = viewModel::updateMemory,
                    onRegenerateMemory = viewModel::regenerateDirectorMemory,
                    onAddLorebookEntry = viewModel::addLorebookEntry,
                    onToggleLorebookEntry = viewModel::toggleLorebookEntry,
                    onDeleteLorebookEntry = viewModel::deleteLorebookEntry,
                    onToggleSimulationMode = viewModel::setSimulationMode,
                    onUpdateReaderPrefs = viewModel::updateReaderPrefs
                )
            }
        }
    }
}
