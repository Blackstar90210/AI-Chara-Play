package it.lucamaiolini.aicharaplay.companion

import android.app.Application
import android.os.Build
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import it.lucamaiolini.aicharaplay.companion.network.Character
import it.lucamaiolini.aicharaplay.companion.network.ChatStreamEvent
import it.lucamaiolini.aicharaplay.companion.network.DualAiInfo
import it.lucamaiolini.aicharaplay.companion.network.LanApiClient
import it.lucamaiolini.aicharaplay.companion.network.LanApiException
import it.lucamaiolini.aicharaplay.companion.network.LanSseMessage
import it.lucamaiolini.aicharaplay.companion.network.LorebookInput
import it.lucamaiolini.aicharaplay.companion.network.MemoryUpdateInput
import it.lucamaiolini.aicharaplay.companion.network.Message
import it.lucamaiolini.aicharaplay.companion.network.Persona
import it.lucamaiolini.aicharaplay.companion.network.PingResponse
import it.lucamaiolini.aicharaplay.companion.network.Scenario
import it.lucamaiolini.aicharaplay.companion.network.SendMessageInput
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.network.StoryCreateInput
import it.lucamaiolini.aicharaplay.companion.network.StorySettingsPatch
import it.lucamaiolini.aicharaplay.companion.security.LanEndpoint
import it.lucamaiolini.aicharaplay.companion.security.PrivateLanPolicy
import it.lucamaiolini.aicharaplay.companion.security.ReaderVisualPrefs
import it.lucamaiolini.aicharaplay.companion.security.SavedLanSession
import it.lucamaiolini.aicharaplay.companion.security.SecureTokenStore
import it.lucamaiolini.aicharaplay.companion.updater.ApkInstallerHelper
import it.lucamaiolini.aicharaplay.companion.updater.AppUpdateStatus
import it.lucamaiolini.aicharaplay.companion.updater.AppUpdateUiState
import it.lucamaiolini.aicharaplay.companion.updater.GitHubUpdatePolicy
import it.lucamaiolini.aicharaplay.companion.updater.GitHubUpdaterClient
import it.lucamaiolini.aicharaplay.companion.updater.InstallLaunchResult
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import okhttp3.sse.EventSource

enum class AppDestination {
    PAIRING,
    STORIES,
    CHAT
}

data class AiStartWarningState(
    val missingActor: Boolean,
    val missingDirector: Boolean,
    val message: String? = null
)

data class CompanionUiState(
    val destination: AppDestination = AppDestination.PAIRING,
    val endpointText: String = "",
    val pinText: String = "",
    val isConnecting: Boolean = false,
    val isBootstrapping: Boolean = false,
    val sseConnected: Boolean = false,
    val pingInfo: PingResponse? = null,
    val connectionError: String? = null,
    val savedReconnectError: String? = null,
    val toastMessage: String? = null,

    val session: SavedLanSession? = null,
    val serverVersion: String = "",
    val dualAi: DualAiInfo = DualAiInfo(),
    val directorEnabled: Boolean = true,
    val directorChecking: Boolean = false,
    val directorEventPlanning: Boolean = false,
    val directorUpdating: Boolean = false,
    val directorLanguageRetry: Boolean = false,
    val regeneratingMemory: Boolean = false,
    val lastLoreEventBanner: String? = null,
    val loreExtractingMessageId: String? = null,

    val personas: List<Persona> = emptyList(),
    val characters: List<Character> = emptyList(),
    val scenarios: List<Scenario> = emptyList(),
    val stories: List<Story> = emptyList(),
    val activeStory: Story? = null,
    val selectedTargetCharacterId: String? = null,

    val isSending: Boolean = false,
    val streamingMessageId: String? = null,
    val simulationFallback: Boolean = false,
    val aiStartWarning: AiStartWarningState? = null,
    val startingActorOnPc: Boolean = false,
    val startingDirectorOnPc: Boolean = false,
    val readerPrefs: ReaderVisualPrefs = ReaderVisualPrefs(),
    val isEmulatorHost: Boolean = false,
    val appUpdate: AppUpdateUiState = AppUpdateUiState(
        includePrereleases = GitHubUpdatePolicy.stripVersionPrefix(BuildConfig.VERSION_NAME).contains('-')
    )
)

class CompanionViewModel(application: Application) : AndroidViewModel(application) {

    private val store = SecureTokenStore(application)
    private val api = LanApiClient()
    private val updaterClient = GitHubUpdaterClient()
    private var sseSource: EventSource? = null
    private var sseGeneration: Long = 0L
    private var sseReconnectJob: Job? = null
    private var bootstrapJob: Job? = null
    private var aiPollJob: Job? = null
    private var updateDownloadJob: Job? = null
    private var sseReconnectAttempt: Int = 0
    private var hadSseDisconnect: Boolean = false

    private val defaultIncludePrereleases: Boolean =
        GitHubUpdatePolicy.stripVersionPrefix(BuildConfig.VERSION_NAME).contains('-')

    private val _ui = MutableStateFlow(
        CompanionUiState(
            endpointText = store.loadLastEndpoint()?.let { "${it.host}:${it.port}" } ?: "",
            readerPrefs = store.loadReaderPrefs(),
            isEmulatorHost = isRunningOnEmulator(),
            appUpdate = AppUpdateUiState(
                includePrereleases = store.loadIncludePrereleases(defaultIncludePrereleases)
            )
        )
    )
    val ui: StateFlow<CompanionUiState> = _ui.asStateFlow()

    init {
        restoreSavedSession()
    }

    override fun onCleared() {
        updateDownloadJob?.cancel()
        aiPollJob?.cancel()
        bootstrapJob?.cancel()
        sseReconnectJob?.cancel()
        closeSse()
        super.onCleared()
    }

    fun consumeToast() {
        _ui.update { it.copy(toastMessage = null) }
    }

    fun updateEndpointText(value: String) {
        _ui.update { it.copy(endpointText = value, connectionError = null, pingInfo = null) }
    }

    fun updatePinText(value: String) {
        val digits = value.filter { it.isDigit() }.take(6)
        _ui.update { it.copy(pinText = digits, connectionError = null) }
    }

    fun applyQrScanned(rawPayload: String) {
        val parsed = PrivateLanPolicy.parseEndpointInput(rawPayload)
        if (parsed == null) {
            _ui.update {
                it.copy(
                    connectionError = "QR Code non valido o non appartenente alla rete Wi-Fi privata."
                )
            }
            return
        }
        store.saveLastEndpoint(parsed)
        _ui.update {
            it.copy(
                endpointText = "${parsed.host}:${parsed.port}",
                connectionError = null
            )
        }
        checkServerPing()
    }

    fun applyEmulatorPreset() {
        val preset = LanEndpoint("10.0.2.2", 8780)
        _ui.update {
            it.copy(
                endpointText = "${preset.host}:${preset.port}",
                connectionError = null
            )
        }
        checkServerPing()
    }

    fun checkServerPing() {
        val endpoint = PrivateLanPolicy.parseEndpointInput(_ui.value.endpointText)
        if (endpoint == null) {
            _ui.update {
                it.copy(
                    connectionError = "Inserisci un indirizzo Wi-Fi locale valido (es. 192.168.1.42:8780)."
                )
            }
            return
        }
        viewModelScope.launch {
            _ui.update { it.copy(isConnecting = true, connectionError = null) }
            try {
                val ping = api.ping(endpoint)
                store.saveLastEndpoint(endpoint)
                _ui.update {
                    it.copy(
                        isConnecting = false,
                        pingInfo = ping,
                        connectionError = null,
                        toastMessage = "PC trovato (${ping.appName} v${ping.version}). Inserisci il PIN."
                    )
                }
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        isConnecting = false,
                        pingInfo = null,
                        connectionError = e.message ?: "PC non raggiungibile."
                    )
                }
            }
        }
    }

    fun pairWithPin() {
        val endpoint = PrivateLanPolicy.parseEndpointInput(_ui.value.endpointText)
        if (endpoint == null) {
            _ui.update {
                it.copy(connectionError = "Indirizzo locale non valido (solo rete Wi-Fi privata).")
            }
            return
        }
        val pin = _ui.value.pinText.filter { it.isDigit() }
        if (pin.length != 6) {
            _ui.update { it.copy(connectionError = "Inserisci tutte le 6 cifre del PIN mostrato sul PC.") }
            return
        }

        bootstrapJob?.cancel()
        sseReconnectJob?.cancel()
        viewModelScope.launch {
            _ui.update { it.copy(isConnecting = true, connectionError = null, savedReconnectError = null) }
            try {
                val pair = api.pair(endpoint, pin)
                val session = SavedLanSession(
                    host = endpoint.host,
                    port = endpoint.port,
                    sessionToken = pair.sessionToken,
                    deviceId = pair.deviceId
                )
                store.saveSession(session)
                store.saveLastEndpoint(endpoint)
                _ui.update {
                    it.copy(
                        session = session,
                        pinText = "",
                        isConnecting = false,
                        connectionError = null,
                        savedReconnectError = null
                    )
                }
                loadBootstrapAndStartSse(session)
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        isConnecting = false,
                        connectionError = e.message ?: "Abbinamento non riuscito."
                    )
                }
            }
        }
    }

    fun restoreSavedSession() {
        val saved = store.loadSession() ?: return
        _ui.update {
            it.copy(
                session = saved,
                endpointText = "${saved.host}:${saved.port}",
                isBootstrapping = true
            )
        }
        loadBootstrapAndStartSse(saved)
    }

    fun reconnectSavedSession() {
        val saved = _ui.value.session ?: store.loadSession() ?: return
        if (_ui.value.isBootstrapping || _ui.value.isConnecting) return
        _ui.update {
            it.copy(
                session = saved,
                endpointText = "${saved.host}:${saved.port}",
                savedReconnectError = null
            )
        }
        loadBootstrapAndStartSse(saved)
    }

    fun onAppResumed() {
        // Se l'utente rientra dalle Impostazioni Android dopo aver concesso «Installa app sconosciute»,
        // aggiorna subito lo stato dell'aggiornamento pronto per l'installazione.
        val upd = _ui.value.appUpdate
        if (upd.status == AppUpdateStatus.PERMISSION_REQUIRED && !upd.downloadedApkPath.isNullOrBlank()) {
            if (ApkInstallerHelper.canRequestPackageInstalls(getApplication())) {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.READY_TO_INSTALL,
                            message = "Permesso concesso! Premi «Installa aggiornamento ora» per completare."
                        ),
                        toastMessage = "Permesso concesso: pronto a installare l'aggiornamento."
                    )
                }
            }
        }

        val sess = _ui.value.session ?: store.loadSession() ?: return
        if (_ui.value.destination == AppDestination.PAIRING) {
            if (!_ui.value.isBootstrapping && !_ui.value.isConnecting) {
                loadBootstrapAndStartSse(sess)
            }
            return
        }
        if (!_ui.value.sseConnected) {
            sseReconnectAttempt = 0
            startSse(sess)
        }
        refreshBootstrapSilently()
    }

    fun disconnectFromPc() {
        val sess = _ui.value.session
        bootstrapJob?.cancel()
        bootstrapJob = null
        sseReconnectJob?.cancel()
        sseReconnectJob = null
        hadSseDisconnect = false
        sseReconnectAttempt = 0
        closeSse()
        store.clearSession()
        _ui.update {
            it.copy(
                destination = AppDestination.PAIRING,
                session = null,
                sseConnected = false,
                isBootstrapping = false,
                isConnecting = false,
                pingInfo = null,
                connectionError = null,
                savedReconnectError = null,
                stories = emptyList(),
                activeStory = null,
                streamingMessageId = null,
                isSending = false,
                toastMessage = "Scollegato dal PC."
            )
        }
        if (sess != null) {
            viewModelScope.launch {
                api.logout(LanEndpoint(sess.host, sess.port), sess.sessionToken)
            }
        }
    }

    private fun handleSessionInvalidated(reason: String) {
        bootstrapJob?.cancel()
        bootstrapJob = null
        sseReconnectJob?.cancel()
        sseReconnectJob = null
        hadSseDisconnect = false
        sseReconnectAttempt = 0
        closeSse()
        store.clearSession()
        _ui.update {
            it.copy(
                destination = AppDestination.PAIRING,
                session = null,
                sseConnected = false,
                isBootstrapping = false,
                isConnecting = false,
                pingInfo = null,
                savedReconnectError = null,
                stories = emptyList(),
                activeStory = null,
                streamingMessageId = null,
                isSending = false,
                connectionError = reason
            )
        }
    }

    private fun loadBootstrapAndStartSse(session: SavedLanSession) {
        val endpoint = LanEndpoint(session.host, session.port)
        bootstrapJob?.cancel()
        bootstrapJob = viewModelScope.launch {
            _ui.update { it.copy(isBootstrapping = true, savedReconnectError = null) }
            try {
                val boot = api.bootstrap(endpoint, session.sessionToken)
                val currentActiveId = _ui.value.activeStory?.id ?: boot.activeStoryId
                val nextActive = boot.stories.firstOrNull { it.id == currentActiveId }
                    ?: boot.stories.firstOrNull()

                val targetDest = if (_ui.value.destination == AppDestination.CHAT && nextActive != null) {
                    AppDestination.CHAT
                } else {
                    AppDestination.STORIES
                }

                _ui.update {
                    it.copy(
                        destination = targetDest,
                        isBootstrapping = false,
                        serverVersion = boot.serverVersion,
                        dualAi = boot.dualAi,
                        directorEnabled = boot.directorEnabled,
                        personas = boot.personas,
                        characters = boot.characters,
                        scenarios = boot.scenarios,
                        stories = boot.stories,
                        activeStory = nextActive,
                        connectionError = null,
                        savedReconnectError = null
                    )
                }
                hadSseDisconnect = false
                sseReconnectAttempt = 0
                startSse(session)
            } catch (e: CancellationException) {
                throw e
            } catch (e: LanApiException) {
                if (e.httpCode == 401) {
                    handleSessionInvalidated(e.message)
                } else {
                    _ui.update {
                        it.copy(
                            isBootstrapping = false,
                            savedReconnectError = e.message
                        )
                    }
                }
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        isBootstrapping = false,
                        savedReconnectError = e.message ?: "Errore di connessione."
                    )
                }
            }
        }
    }

    private fun startSse(session: SavedLanSession) {
        sseReconnectJob?.cancel()
        sseReconnectJob = null
        closeSse()
        val gen = sseGeneration
        val endpoint = LanEndpoint(session.host, session.port)
        sseSource = api.openEventStream(endpoint, session.sessionToken) { msg ->
            viewModelScope.launch {
                if (gen == sseGeneration) {
                    handleSseMessage(msg)
                }
            }
        }
    }

    private fun closeSse() {
        sseGeneration += 1L
        sseSource?.cancel()
        sseSource = null
    }

    private fun scheduleSseReconnect() {
        if (sseReconnectJob?.isActive == true) return
        val cur = _ui.value
        if (cur.session == null || cur.destination == AppDestination.PAIRING || cur.sseConnected) {
            return
        }
        val shift = sseReconnectAttempt.coerceAtMost(3)
        val delayMs = (2000L shl shift).coerceAtMost(15000L)
        sseReconnectAttempt += 1
        sseReconnectJob = viewModelScope.launch {
            delay(delayMs)
            val state = _ui.value
            val sess = state.session
            if (sess != null && state.destination != AppDestination.PAIRING && !state.sseConnected) {
                startSse(sess)
            }
        }
    }

    private fun handleSseMessage(msg: LanSseMessage) {
        when (msg) {
            LanSseMessage.Connected -> {
                val shouldResync = hadSseDisconnect
                hadSseDisconnect = false
                sseReconnectAttempt = 0
                sseReconnectJob?.cancel()
                sseReconnectJob = null
                _ui.update { it.copy(sseConnected = true) }
                if (shouldResync) {
                    refreshBootstrapSilently()
                }
            }
            is LanSseMessage.Disconnected -> {
                hadSseDisconnect = true
                _ui.update { it.copy(sseConnected = false) }
                scheduleSseReconnect()
            }
            is LanSseMessage.SessionRevoked -> {
                handleSessionInvalidated(msg.reason)
            }
            is LanSseMessage.ServerPaused -> {
                hadSseDisconnect = true
                closeSse()
                _ui.update {
                    it.copy(
                        sseConnected = false,
                        isSending = false,
                        streamingMessageId = null,
                        directorChecking = false,
                        directorEventPlanning = false,
                        directorUpdating = false,
                        toastMessage = msg.reason
                    )
                }
                scheduleSseReconnect()
            }
            is LanSseMessage.AiStatus -> {
                applyIncomingDualAiStatus(msg.info, msg.info.directorEnabled)
            }
            is LanSseMessage.StoryUpdated -> {
                if (_ui.value.streamingMessageId == null) {
                    refreshStoriesAndMaybeActive(msg.storyId)
                }
            }
            is LanSseMessage.StoriesChanged -> {
                if (_ui.value.streamingMessageId == null) {
                    refreshStoriesAndMaybeActive(_ui.value.activeStory?.id)
                }
            }
            is LanSseMessage.Chat -> {
                applyChatStreamEvent(msg.payload)
            }
        }
    }

    private fun applyChatStreamEvent(ev: ChatStreamEvent) {
        val active = _ui.value.activeStory ?: return
        if (active.id != ev.storyId) return

        when (ev.event) {
            "message_start" -> {
                val msgId = ev.messageId ?: return
                val msgs = active.messages.toMutableList()
                val idx = msgs.indexOfFirst { it.id == msgId }
                if (idx >= 0) {
                    val existing = msgs[idx]
                    val targetVar = ev.variantIndex ?: existing.variants.size
                    val updatedVariants = existing.variants.toMutableList()
                    while (updatedVariants.size <= targetVar) {
                        updatedVariants.add("")
                    }
                    msgs[idx] = existing.copy(variants = updatedVariants, activeVariant = targetVar)
                } else {
                    msgs.add(
                        Message(
                            id = msgId,
                            role = "assistant",
                            speakerId = ev.speakerId.orEmpty(),
                            speakerName = ev.speakerName ?: "Personaggio AI",
                            activeVariant = ev.variantIndex ?: 0,
                            variants = listOf("")
                        )
                    )
                }
                updateStoryInState(active.copy(messages = msgs))
                _ui.update { it.copy(streamingMessageId = msgId, isSending = true) }
            }

            "token" -> {
                val msgId = ev.messageId ?: _ui.value.streamingMessageId ?: return
                val msgs = active.messages.toMutableList()
                val idx = msgs.indexOfFirst { it.id == msgId }
                if (idx >= 0) {
                    val m = msgs[idx]
                    val vIdx = m.activeVariant.coerceIn(0, (m.variants.size - 1).coerceAtLeast(0))
                    val variants = m.variants.toMutableList()
                    if (variants.isEmpty()) variants.add("")
                    if (ev.fullText != null) {
                        variants[vIdx] = ev.fullText
                    } else {
                        val delta = ev.delta ?: return
                        variants[vIdx] = variants[vIdx] + delta
                    }
                    msgs[idx] = m.copy(variants = variants)
                    updateStoryInState(active.copy(messages = msgs))
                }
            }

            "message_done" -> {
                val msgId = ev.messageId ?: _ui.value.streamingMessageId
                if (msgId != null && ev.fullText != null) {
                    val msgs = active.messages.toMutableList()
                    val idx = msgs.indexOfFirst { it.id == msgId }
                    if (idx >= 0) {
                        val m = msgs[idx]
                        val vIdx = ev.variantIndex ?: m.activeVariant
                        val variants = m.variants.toMutableList()
                        while (variants.size <= vIdx) variants.add("")
                        variants[vIdx] = ev.fullText
                        msgs[idx] = m.copy(variants = variants, activeVariant = vIdx)
                        updateStoryInState(active.copy(messages = msgs))
                    }
                }
                _ui.update {
                    it.copy(
                        streamingMessageId = null,
                        isSending = false,
                        directorChecking = false,
                        directorEventPlanning = false,
                        directorLanguageRetry = false
                    )
                }
                refreshActiveStorySilently()
            }

            "director_status" -> {
                if (ev.status == "language_retry") {
                    _ui.update {
                        it.copy(
                            directorLanguageRetry = true,
                            toastMessage = "Scudo lingua: riscrittura automatica in italiano…"
                        )
                    }
                } else if (ev.status == "lore_auto_saved") {
                    val title = ev.loreEventTitle?.takeIf { it.isNotBlank() } ?: "Nuova voce"
                    _ui.update {
                        it.copy(
                            toastMessage = "📜 Regista: salvato nel Lorebook «$title»"
                        )
                    }
                    refreshActiveStorySilently()
                } else if (ev.status == "event_triggered") {
                    val title = ev.loreEventTitle?.takeIf { it.isNotBlank() } ?: "Lorebook"
                    val cliche = ev.loreEventCliche?.takeIf { it.isNotBlank() }
                    val banner = if (cliche != null) {
                        "✦ Evento Lorebook: $title · $cliche"
                    } else {
                        "✦ Evento Lorebook: $title"
                    }
                    _ui.update {
                        it.copy(
                            directorChecking = false,
                            directorEventPlanning = false,
                            lastLoreEventBanner = banner,
                            toastMessage = banner
                        )
                    }
                } else {
                    _ui.update {
                        it.copy(
                            directorChecking = ev.status == "checking",
                            directorEventPlanning = ev.status == "event_planning",
                            directorUpdating = ev.status == "updating",
                            directorLanguageRetry = false
                        )
                    }
                }
                if (ev.status == "ready" && ev.memoryUpdated == true) {
                    refreshActiveStorySilently()
                }
            }

            "error" -> {
                _ui.update {
                    it.copy(
                        streamingMessageId = null,
                        isSending = false,
                        directorChecking = false,
                        directorEventPlanning = false,
                        directorUpdating = false,
                        directorLanguageRetry = false,
                        toastMessage = ev.message ?: "Errore durante la generazione."
                    )
                }
                refreshActiveStorySilently()
            }
        }
    }

    private fun refreshStoriesAndMaybeActive(focusStoryId: String?) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val list = api.listStories(endpoint, sess.sessionToken)
                val currentActiveId = _ui.value.activeStory?.id
                val freshActive = if (currentActiveId != null && (focusStoryId == null || focusStoryId == currentActiveId)) {
                    list.firstOrNull { it.id == currentActiveId }
                        ?: runCatching { api.getStory(endpoint, sess.sessionToken, currentActiveId) }.getOrNull()
                } else {
                    _ui.value.activeStory
                }
                _ui.update { it.copy(stories = list, activeStory = freshActive) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: LanApiException) {
                if (e.httpCode == 401) {
                    handleSessionInvalidated(e.message)
                }
            } catch (_: Exception) {
            }
        }
    }

    private fun refreshBootstrapSilently() {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val boot = api.bootstrap(endpoint, sess.sessionToken)
                val currentActiveId = _ui.value.activeStory?.id ?: boot.activeStoryId
                val nextActive = boot.stories.firstOrNull { it.id == currentActiveId }
                    ?: _ui.value.activeStory
                _ui.update {
                    it.copy(
                        serverVersion = boot.serverVersion,
                        dualAi = boot.dualAi,
                        directorEnabled = boot.directorEnabled,
                        personas = boot.personas,
                        characters = boot.characters,
                        scenarios = boot.scenarios,
                        stories = boot.stories,
                        activeStory = nextActive
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: LanApiException) {
                if (e.httpCode == 401) {
                    handleSessionInvalidated(e.message)
                }
            } catch (_: Exception) {
            }
        }
    }

    private fun refreshActiveStorySilently() {
        val sess = _ui.value.session ?: return
        val storyId = _ui.value.activeStory?.id ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val fresh = api.getStory(endpoint, sess.sessionToken, storyId)
                updateStoryInState(fresh)
            } catch (e: CancellationException) {
                throw e
            } catch (e: LanApiException) {
                if (e.httpCode == 401) {
                    handleSessionInvalidated(e.message)
                }
            } catch (_: Exception) {
            }
        }
    }

    private fun updateStoryInState(story: Story) {
        _ui.update { state ->
            val updatedList = state.stories.map { if (it.id == story.id) story else it }
            val finalList = if (updatedList.any { it.id == story.id }) updatedList else listOf(story) + updatedList
            state.copy(
                stories = finalList,
                activeStory = if (state.activeStory?.id == story.id) story else state.activeStory
            )
        }
    }

    fun openStory(storyId: String) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val cached = _ui.value.stories.firstOrNull { it.id == storyId }
        _ui.update {
            it.copy(
                destination = AppDestination.CHAT,
                activeStory = cached ?: it.activeStory,
                selectedTargetCharacterId = cached?.activeCharacterIds?.firstOrNull(),
                lastLoreEventBanner = null
            )
        }
        viewModelScope.launch {
            runCatching { api.getStory(endpoint, sess.sessionToken, storyId) }
                .onSuccess { fresh ->
                    updateStoryInState(fresh)
                    _ui.update {
                        it.copy(
                            activeStory = fresh,
                            selectedTargetCharacterId = fresh.activeCharacterIds.firstOrNull()
                        )
                    }
                }
                .onFailure { e -> showErrorOrInvalidate(e) }
        }
    }

    fun backToStories() {
        _ui.update { it.copy(destination = AppDestination.STORIES) }
        refreshStoriesAndMaybeActive(null)
    }

    fun createStory(
        title: String,
        characterIds: List<String>,
        personaId: String?,
        scenarioId: String?
    ) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val created = api.createStory(
                    endpoint,
                    sess.sessionToken,
                    StoryCreateInput(
                        title = title.trim().ifEmpty { "Nuova Storia" },
                        scenarioId = scenarioId,
                        userPersonaId = personaId,
                        activeCharacterIds = characterIds
                    )
                )
                _ui.update {
                    it.copy(
                        stories = listOf(created) + it.stories,
                        activeStory = created,
                        destination = AppDestination.CHAT,
                        selectedTargetCharacterId = created.activeCharacterIds.firstOrNull()
                    )
                }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun deleteStory(storyId: String) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                api.deleteStory(endpoint, sess.sessionToken, storyId)
                _ui.update { state ->
                    val remaining = state.stories.filterNot { it.id == storyId }
                    val backToList = state.activeStory?.id == storyId
                    state.copy(
                        stories = remaining,
                        activeStory = if (backToList) null else state.activeStory,
                        destination = if (backToList) AppDestination.STORIES else state.destination,
                        toastMessage = "Storia eliminata."
                    )
                }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun setTargetCharacter(charId: String?) {
        _ui.update { it.copy(selectedTargetCharacterId = charId) }
    }

    fun setSimulationMode(enabled: Boolean) {
        _ui.update {
            it.copy(
                simulationFallback = enabled,
                aiStartWarning = if (enabled) null else it.aiStartWarning
            )
        }
    }

    fun dismissAiStartWarning() {
        _ui.update { it.copy(aiStartWarning = null) }
    }

    private fun checkDualAiReadyOrWarn(): Boolean {
        val cur = _ui.value
        if (cur.simulationFallback) return true
        val actorReady = cur.dualAi.actorStatus == "ready"
        val directorReady = cur.directorEnabled && cur.dualAi.directorStatus == "ready"
        if (actorReady && directorReady) return true
        val msg = when {
            !actorReady && !directorReady ->
                "Entrambe le AI (Attore in GPU VRAM e Regista in CPU/RAM) sono spente sul PC. Avviale qui sotto prima di inviare un messaggio."
            !actorReady ->
                "L'AI Attore (GPU VRAM) è spenta sul PC. Avviala qui sotto prima di inviare un messaggio."
            else ->
                "L'AI Regista (CPU/RAM) è disattivata o spenta sul PC. Avviala qui sotto prima di inviare un messaggio."
        }
        _ui.update {
            it.copy(
                aiStartWarning = AiStartWarningState(
                    missingActor = !actorReady,
                    missingDirector = !directorReady,
                    message = msg
                )
            )
        }
        return false
    }

    private fun applyIncomingDualAiStatus(info: DualAiInfo, directorEnabled: Boolean) {
        val prev = _ui.value
        val actorReady = info.actorStatus == "ready"
        val directorReady = directorEnabled && info.directorStatus == "ready"
        val actorStarting = info.actorStatus == "starting"
        val directorStarting = info.directorStatus == "starting"

        val toast = when {
            actorReady && prev.dualAi.actorStatus != "ready" && (prev.startingActorOnPc || prev.dualAi.actorStatus == "starting") &&
                directorReady && prev.dualAi.directorStatus != "ready" && (prev.startingDirectorOnPc || prev.dualAi.directorStatus == "starting") ->
                "✓ AI Attore e AI Regista avviate e pronte sul PC."
            actorReady && prev.dualAi.actorStatus != "ready" && (prev.startingActorOnPc || prev.dualAi.actorStatus == "starting") ->
                "✓ AI Attore (GPU VRAM) avviata e pronta sul PC."
            directorReady && prev.dualAi.directorStatus != "ready" && (prev.startingDirectorOnPc || prev.dualAi.directorStatus == "starting") ->
                "✓ AI Regista (CPU/RAM) avviata e pronta sul PC."
            info.actorStatus == "error" && (prev.startingActorOnPc || prev.dualAi.actorStatus == "starting") ->
                info.actorStatusMessage.ifBlank { "Errore durante l'avvio dell'AI Attore sul PC." }
            info.directorStatus == "error" && (prev.startingDirectorOnPc || prev.dualAi.directorStatus == "starting") ->
                info.directorStatusMessage.ifBlank { "Errore durante l'avvio dell'AI Regista sul PC." }
            else -> prev.toastMessage
        }

        val nextStartingActor = actorStarting && !actorReady
        val nextStartingDirector = directorStarting && !directorReady

        val nextWarning = if (actorReady && directorReady) {
            null
        } else {
            prev.aiStartWarning?.copy(
                missingActor = !actorReady,
                missingDirector = !directorReady
            )
        }

        _ui.update {
            it.copy(
                dualAi = info,
                directorEnabled = directorEnabled,
                startingActorOnPc = nextStartingActor,
                startingDirectorOnPc = nextStartingDirector,
                aiStartWarning = nextWarning,
                toastMessage = toast
            )
        }
    }

    private fun startAiStatusPollIfNeeded() {
        if (aiPollJob?.isActive == true) return
        aiPollJob = viewModelScope.launch {
            repeat(45) {
                kotlinx.coroutines.delay(2000)
                val cur = _ui.value
                if (!cur.startingActorOnPc && !cur.startingDirectorOnPc) {
                    return@launch
                }
                val sess = cur.session ?: return@launch
                val endpoint = LanEndpoint(sess.host, sess.port)
                runCatching { api.getAiStatus(endpoint, sess.sessionToken) }
                    .onSuccess { status ->
                        applyIncomingDualAiStatus(status.dualAi, status.directorEnabled)
                    }
            }
        }
    }

    fun startAiEnginesOnPc(role: String) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val wantActor = role == "actor" || role == "both"
        val wantDirector = role == "director" || role == "both"
        val startingMsg = when (role) {
            "actor" -> "Avvio AI Attore (GPU VRAM) sul PC in corso…"
            "director" -> "Avvio AI Regista (CPU/RAM) sul PC in corso…"
            else -> "Avvio di entrambe le AI sul PC in corso…"
        }

        viewModelScope.launch {
            _ui.update {
                it.copy(
                    startingActorOnPc = it.startingActorOnPc || (wantActor && it.dualAi.actorStatus != "ready"),
                    startingDirectorOnPc = it.startingDirectorOnPc || (wantDirector && (!it.directorEnabled || it.dualAi.directorStatus != "ready")),
                    toastMessage = startingMsg
                )
            }
            try {
                val res = api.startAi(endpoint, sess.sessionToken, role)
                applyIncomingDualAiStatus(res.dualAi, res.directorEnabled)
                if (res.message.isNotBlank()) {
                    _ui.update { it.copy(toastMessage = res.message) }
                }
                startAiStatusPollIfNeeded()
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        startingActorOnPc = if (wantActor) false else it.startingActorOnPc,
                        startingDirectorOnPc = if (wantDirector) false else it.startingDirectorOnPc
                    )
                }
                showErrorOrInvalidate(e)
            }
        }
    }

    fun startStoryWithAi() {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        if (!checkDualAiReadyOrWarn()) return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val useSim = if (_ui.value.simulationFallback) true else null
        if (!_ui.value.sseConnected) {
            startSse(sess)
        }
        viewModelScope.launch {
            _ui.update { it.copy(isSending = true, lastLoreEventBanner = null) }
            try {
                val res = api.startStoryWithAi(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    _ui.value.selectedTargetCharacterId,
                    useSim
                )
                if (res.story != null) {
                    updateStoryInState(res.story)
                }
                if (res.simulated) {
                    _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                } else {
                    _ui.update { it.copy(streamingMessageId = res.messageId) }
                }
            } catch (e: Exception) {
                _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                showErrorOrInvalidate(e)
            }
        }
    }

    fun triggerLoreEvent() {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        if (_ui.value.isSending || _ui.value.streamingMessageId != null) return
        val hasEnabledLore = story.lorebook.any {
            it.enabled && (it.title.isNotBlank() || it.content.isNotBlank())
        }
        if (!hasEnabledLore) {
            _ui.update {
                it.copy(toastMessage = "Aggiungi o attiva almeno una voce nel Lorebook prima di lanciare un evento.")
            }
            return
        }
        if (!checkDualAiReadyOrWarn()) return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val useSim = if (_ui.value.simulationFallback) true else null
        if (!_ui.value.sseConnected) {
            startSse(sess)
        }
        viewModelScope.launch {
            _ui.update { it.copy(isSending = true, lastLoreEventBanner = null) }
            try {
                val res = api.triggerLoreEvent(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    _ui.value.selectedTargetCharacterId,
                    useSim
                )
                if (res.story != null) {
                    updateStoryInState(res.story)
                }
                if (res.simulated) {
                    _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                } else {
                    _ui.update { it.copy(streamingMessageId = res.messageId) }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _ui.update { it.copy(isSending = false, streamingMessageId = null, directorEventPlanning = false) }
                showErrorOrInvalidate(e)
            }
        }
    }

    fun sendMessage(content: String): Boolean {
        val trimmed = content.trim()
        if (trimmed.isEmpty()) return false
        val sess = _ui.value.session ?: return false
        val story = _ui.value.activeStory ?: return false
        if (!checkDualAiReadyOrWarn()) return false
        val endpoint = LanEndpoint(sess.host, sess.port)
        val useSim = if (_ui.value.simulationFallback) true else null
        if (!_ui.value.sseConnected) {
            startSse(sess)
        }
        viewModelScope.launch {
            _ui.update { it.copy(isSending = true, lastLoreEventBanner = null) }
            try {
                val res = api.sendMessage(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    SendMessageInput(
                        content = trimmed,
                        userPersonaId = story.userPersonaId,
                        targetCharacterId = _ui.value.selectedTargetCharacterId,
                        useSimulation = useSim
                    )
                )
                if (res.story != null) {
                    updateStoryInState(res.story)
                }
                if (res.simulated) {
                    _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                } else {
                    _ui.update { it.copy(streamingMessageId = res.messageId) }
                }
            } catch (e: Exception) {
                _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                showErrorOrInvalidate(e)
            }
        }
        return true
    }

    fun stopGeneration() {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            runCatching { api.stopGeneration(endpoint, sess.sessionToken, story.id) }
            _ui.update { it.copy(toastMessage = "Interruzione richiesta…") }
        }
    }

    fun regenerateVariant(messageId: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        if (!checkDualAiReadyOrWarn()) return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val useSim = if (_ui.value.simulationFallback) true else null
        if (!_ui.value.sseConnected) {
            startSse(sess)
        }
        viewModelScope.launch {
            _ui.update { it.copy(isSending = true) }
            try {
                val res = api.regenerateVariant(endpoint, sess.sessionToken, story.id, messageId, useSim)
                if (res.message != null) {
                    val msgs = story.messages.map { if (it.id == res.message.id) res.message else it }
                    updateStoryInState(story.copy(messages = msgs))
                }
                if (res.simulated) {
                    _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                } else {
                    _ui.update { it.copy(streamingMessageId = res.messageId) }
                }
            } catch (e: Exception) {
                _ui.update { it.copy(isSending = false, streamingMessageId = null) }
                showErrorOrInvalidate(e)
            }
        }
    }

    fun switchVariant(messageId: String, variantIndex: Int) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val updated = api.setMessageVariant(endpoint, sess.sessionToken, story.id, messageId, variantIndex)
                val msgs = story.messages.map { if (it.id == updated.id) updated else it }
                updateStoryInState(story.copy(messages = msgs))
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun editMessage(messageId: String, newContent: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val updated = api.editMessage(endpoint, sess.sessionToken, story.id, messageId, newContent)
                val msgs = story.messages.map { if (it.id == updated.id) updated else it }
                updateStoryInState(story.copy(messages = msgs))
                _ui.update { it.copy(toastMessage = "Messaggio aggiornato.") }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun rewindToMessage(messageId: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val updated = api.rewindStory(endpoint, sess.sessionToken, story.id, messageId)
                updateStoryInState(updated)
                _ui.update { it.copy(lastLoreEventBanner = null, toastMessage = "Storia riavvolta a questo punto.") }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun toggleExplicitMode() {
        val story = _ui.value.activeStory ?: return
        val next = !story.settings.explicitMode
        patchStorySettings(
            StorySettingsPatch(explicitMode = next),
            if (next) "Modalità Esplicita attivata." else "Modalità Esplicita disattivata."
        )
    }

    fun patchStorySettings(patch: StorySettingsPatch, toast: String? = null) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val updated = api.updateStorySettings(endpoint, sess.sessionToken, story.id, patch)
                updateStoryInState(updated)
                if (toast != null) {
                    _ui.update { it.copy(toastMessage = toast) }
                }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun toggleGlobalDirector(enabled: Boolean) {
        val sess = _ui.value.session ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val resp = api.setDirectorEnabled(endpoint, sess.sessionToken, enabled)
                _ui.update {
                    it.copy(
                        directorEnabled = resp.directorEnabled,
                        dualAi = resp.dualAi,
                        toastMessage = if (resp.directorEnabled) "AI Regista attivata." else "AI Regista disattivata."
                    )
                }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun updateMemory(summary: String, notes: String, locked: Boolean) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val mem = api.updateMemory(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    MemoryUpdateInput(summary = summary, directorNotes = notes, lockedByUser = locked)
                )
                updateStoryInState(story.copy(memory = mem))
                _ui.update { it.copy(toastMessage = "Memoria lunga salvata.") }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    /** Chiede all'AI Regista del PC di rigenerare da zero la Memoria e lo Stato Fisico in italiano. */
    fun regenerateDirectorMemory() {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        if (_ui.value.regeneratingMemory || _ui.value.isSending || _ui.value.streamingMessageId != null) return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val directorReady = _ui.value.directorEnabled && _ui.value.dualAi.directorStatus == "ready"
        val useSim = if (!directorReady && _ui.value.simulationFallback) true else null
        viewModelScope.launch {
            _ui.update { it.copy(regeneratingMemory = true) }
            try {
                val mem = api.regenerateMemory(endpoint, sess.sessionToken, story.id, useSim)
                val current = _ui.value.activeStory
                if (current != null && current.id == story.id) {
                    updateStoryInState(current.copy(memory = mem))
                }
                _ui.update {
                    it.copy(
                        regeneratingMemory = false,
                        toastMessage = "↻ Memoria e stato di scena rigenerati in italiano."
                    )
                }
            } catch (e: CancellationException) {
                _ui.update { it.copy(regeneratingMemory = false) }
                throw e
            } catch (e: Exception) {
                _ui.update { it.copy(regeneratingMemory = false) }
                if (e is LanApiException && e.httpCode == 409) {
                    _ui.update {
                        it.copy(
                            toastMessage = e.message.removePrefix("DIRECTOR_NOT_READY:").trim()
                        )
                    }
                } else {
                    showErrorOrInvalidate(e)
                }
            }
        }
    }

    fun addLorebookEntry(title: String, keywordsCsv: String, content: String, alwaysActive: Boolean) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val keywords = keywordsCsv.split(',').map { it.trim() }.filter { it.isNotEmpty() }
        viewModelScope.launch {
            try {
                val entry = api.createLorebookEntry(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    LorebookInput(title = title.trim(), keywords = keywords, content = content.trim(), enabled = true, alwaysActive = alwaysActive)
                )
                updateStoryInState(story.copy(lorebook = story.lorebook + entry))
                _ui.update { it.copy(toastMessage = "Voce Lorebook aggiunta.") }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    /** Chiede all'AI Regista del PC di salvare il fumetto indicato come nuova voce del Lorebook. */
    fun extractLorebookFromMessage(messageId: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        if (_ui.value.isSending || _ui.value.streamingMessageId != null) return
        if (_ui.value.loreExtractingMessageId != null) return
        val endpoint = LanEndpoint(sess.host, sess.port)
        val directorReady = _ui.value.directorEnabled && _ui.value.dualAi.directorStatus == "ready"
        val useSim = if (!directorReady && _ui.value.simulationFallback) true else null
        viewModelScope.launch {
            _ui.update { it.copy(loreExtractingMessageId = messageId) }
            try {
                val entry = api.extractLorebookFromMessage(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    messageId,
                    useSim
                )
                val current = _ui.value.activeStory
                if (current != null && current.id == story.id && current.lorebook.none { it.id == entry.id }) {
                    updateStoryInState(current.copy(lorebook = current.lorebook + entry))
                }
                _ui.update {
                    it.copy(
                        loreExtractingMessageId = null,
                        toastMessage = "📜 Aggiunta al Lorebook: «${entry.title}»"
                    )
                }
            } catch (e: CancellationException) {
                _ui.update { it.copy(loreExtractingMessageId = null) }
                throw e
            } catch (e: Exception) {
                _ui.update { it.copy(loreExtractingMessageId = null) }
                if (e is LanApiException && e.httpCode == 409) {
                    _ui.update {
                        it.copy(
                            toastMessage = e.message.removePrefix("DIRECTOR_NOT_READY:").trim()
                        )
                    }
                } else {
                    showErrorOrInvalidate(e)
                }
            }
        }
    }

    fun toggleLorebookEntry(entryId: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val entry = story.lorebook.firstOrNull { it.id == entryId } ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                val updated = api.updateLorebookEntry(
                    endpoint,
                    sess.sessionToken,
                    story.id,
                    entryId,
                    LorebookInput(
                        title = entry.title,
                        keywords = entry.keywords,
                        content = entry.content,
                        enabled = !entry.enabled,
                        alwaysActive = entry.alwaysActive
                    )
                )
                updateStoryInState(story.copy(lorebook = story.lorebook.map { if (it.id == entryId) updated else it }))
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun deleteLorebookEntry(entryId: String) {
        val sess = _ui.value.session ?: return
        val story = _ui.value.activeStory ?: return
        val endpoint = LanEndpoint(sess.host, sess.port)
        viewModelScope.launch {
            try {
                api.deleteLorebookEntry(endpoint, sess.sessionToken, story.id, entryId)
                updateStoryInState(story.copy(lorebook = story.lorebook.filterNot { it.id == entryId }))
                _ui.update { it.copy(toastMessage = "Voce Lorebook rimossa.") }
            } catch (e: Exception) {
                showErrorOrInvalidate(e)
            }
        }
    }

    fun updateReaderPrefs(transform: (ReaderVisualPrefs) -> ReaderVisualPrefs) {
        val next = transform(_ui.value.readerPrefs)
        store.saveReaderPrefs(next)
        _ui.update { it.copy(readerPrefs = next) }
    }

    // ------------------------------------------------------------------
    // Aggiornamenti diretti da GitHub Releases (HTTPS + SHA-256)
    // ------------------------------------------------------------------

    fun setIncludePrereleases(include: Boolean) {
        store.saveIncludePrereleases(include)
        _ui.update {
            it.copy(
                appUpdate = it.appUpdate.copy(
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
            )
        }
    }

    fun checkForAppUpdates() {
        val currentStatus = _ui.value.appUpdate.status
        if (currentStatus == AppUpdateStatus.CHECKING ||
            currentStatus == AppUpdateStatus.DOWNLOADING ||
            currentStatus == AppUpdateStatus.VERIFYING
        ) {
            return
        }
        val includePre = _ui.value.appUpdate.includePrereleases
        viewModelScope.launch {
            _ui.update {
                it.copy(
                    appUpdate = it.appUpdate.copy(
                        status = AppUpdateStatus.CHECKING,
                        message = "Controllo aggiornamenti su GitHub in corso…"
                    )
                )
            }
            try {
                val res = updaterClient.checkForUpdates(
                    currentVersion = BuildConfig.VERSION_NAME,
                    includePrereleases = includePre
                )
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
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
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.ERROR,
                            message = e.message ?: "Impossibile controllare gli aggiornamenti su GitHub."
                        )
                    )
                }
            }
        }
    }

    fun downloadAndInstallAppUpdate() {
        val release = _ui.value.appUpdate.latestRelease ?: return
        if (release.isPrerelease && !_ui.value.appUpdate.includePrereleases) {
            _ui.update {
                it.copy(
                    appUpdate = it.appUpdate.copy(
                        status = AppUpdateStatus.ERROR,
                        message = "Il download delle build pre-release (alpha / rc) è disattivato."
                    )
                )
            }
            return
        }
        if (updateDownloadJob?.isActive == true) return
        val updatesDir = ApkInstallerHelper.updatesCacheDir(getApplication())

        updateDownloadJob = viewModelScope.launch {
            _ui.update {
                it.copy(
                    appUpdate = it.appUpdate.copy(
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
                                appUpdate = it.appUpdate.copy(
                                    status = AppUpdateStatus.VERIFYING,
                                    message = "Verifica integrità SHA-256 in corso…"
                                )
                            )
                        }
                    }
                ) { p ->
                    _ui.update {
                        it.copy(
                            appUpdate = it.appUpdate.copy(
                                status = AppUpdateStatus.DOWNLOADING,
                                downloadPercent = p.percent,
                                downloadedMb = p.downloadedBytes.toDouble() / (1024.0 * 1024.0),
                                totalMb = p.totalBytes.toDouble() / (1024.0 * 1024.0),
                                speedMbPerSec = p.speedBytesPerSec / (1024.0 * 1024.0),
                                etaSeconds = p.etaSeconds
                            )
                        )
                    }
                }

                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.READY_TO_INSTALL,
                            downloadPercent = 100,
                            downloadedApkPath = apkFile.absolutePath,
                            verifiedSha256 = verifiedSha,
                            message = "Download e verifica SHA-256 completati. Avvio installazione…"
                        )
                    )
                }
                launchInstallFromFile(apkFile)
            } catch (e: CancellationException) {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.UPDATE_AVAILABLE,
                            downloadPercent = 0,
                            message = "Download annullato."
                        )
                    )
                }
                throw e
            } catch (e: Exception) {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.ERROR,
                            downloadPercent = 0,
                            message = e.message ?: "Errore durante il download dell'aggiornamento."
                        )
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
        val path = _ui.value.appUpdate.downloadedApkPath ?: return
        val expectedSha = _ui.value.appUpdate.verifiedSha256
        val file = File(path)
        if (!expectedSha.isNullOrBlank() && file.isFile) {
            val actualSha = runCatching { GitHubUpdatePolicy.computeFileSha256(file) }.getOrNull()
            if (actualSha == null || !actualSha.equals(expectedSha, ignoreCase = true)) {
                runCatching { file.delete() }
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.ERROR,
                            downloadedApkPath = null,
                            verifiedSha256 = null,
                            message = "Controllo SHA-256 non superato prima dell'installazione: il file è stato rimosso."
                        )
                    )
                }
                return
            }
        }
        launchInstallFromFile(file)
    }

    fun openInstallPermissionSettings() {
        ApkInstallerHelper.openUnknownAppSourcesSettings(getApplication())
    }

    private fun launchInstallFromFile(apkFile: File) {
        when (val result = ApkInstallerHelper.launchApkInstall(getApplication(), apkFile)) {
            InstallLaunchResult.Launched -> {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.READY_TO_INSTALL,
                            message = "Conferma «Aggiorna» nella finestra di Android per completare."
                        )
                    )
                }
            }

            InstallLaunchResult.PermissionRequired -> {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.PERMISSION_REQUIRED,
                            message = "Per installare l'aggiornamento consenti una sola volta «Installa app sconosciute» per AI Chara-Play, poi torna qui."
                        )
                    )
                }
            }

            is InstallLaunchResult.Error -> {
                _ui.update {
                    it.copy(
                        appUpdate = it.appUpdate.copy(
                            status = AppUpdateStatus.ERROR,
                            message = result.message
                        )
                    )
                }
            }
        }
    }

    private fun showErrorOrInvalidate(err: Throwable) {
        if (err is LanApiException && err.httpCode == 401) {
            handleSessionInvalidated(err.message)
        } else if (err is LanApiException && err.errorCode in setOf("ACTOR_NOT_READY", "DIRECTOR_NOT_READY", "DUAL_AI_NOT_READY")) {
            val actorReady = _ui.value.dualAi.actorStatus == "ready"
            val directorReady = _ui.value.directorEnabled && _ui.value.dualAi.directorStatus == "ready"
            val cleanMsg = err.message
                .removePrefix("DUAL_AI_NOT_READY:")
                .removePrefix("ACTOR_NOT_READY:")
                .removePrefix("DIRECTOR_NOT_READY:")
                .trim()
            _ui.update {
                it.copy(
                    aiStartWarning = AiStartWarningState(
                        missingActor = !actorReady || err.errorCode != "DIRECTOR_NOT_READY",
                        missingDirector = !directorReady || err.errorCode != "ACTOR_NOT_READY",
                        message = cleanMsg
                    ),
                    toastMessage = cleanMsg
                )
            }
        } else {
            _ui.update { it.copy(toastMessage = err.message ?: "Operazione non riuscita.") }
        }
    }

    private fun isRunningOnEmulator(): Boolean {
        return Build.FINGERPRINT.contains("generic", ignoreCase = true) ||
            Build.FINGERPRINT.contains("emulator", ignoreCase = true) ||
            Build.MODEL.contains("Emulator", ignoreCase = true) ||
            Build.MODEL.contains("Android SDK built for", ignoreCase = true) ||
            Build.HARDWARE.contains("ranchu", ignoreCase = true) ||
            Build.HARDWARE.contains("goldfish", ignoreCase = true)
    }
}
