package it.lucamaiolini.aicharaplay.companion.network

import android.os.Build
import it.lucamaiolini.aicharaplay.companion.security.LanEndpoint
import it.lucamaiolini.aicharaplay.companion.security.PinnedTrustManager
import it.lucamaiolini.aicharaplay.companion.security.PrivateLanPolicy
import it.lucamaiolini.aicharaplay.companion.security.WrongPcException
import it.lucamaiolini.aicharaplay.companion.security.readFingerprint
import it.lucamaiolini.aicharaplay.companion.security.socketFactoryFor
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.ConnectionSpec
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.sse.EventSource
import okhttp3.sse.EventSourceListener
import okhttp3.sse.EventSources
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLException

sealed interface LanSseMessage {
    data class Chat(val payload: ChatStreamEvent) : LanSseMessage
    data class StoryUpdated(val storyId: String, val reason: String) : LanSseMessage
    data class StoriesChanged(val reason: String) : LanSseMessage
    data class AiStatus(val info: DualAiInfo) : LanSseMessage
    data class SessionRevoked(val reason: String) : LanSseMessage
    data class ServerPaused(val reason: String) : LanSseMessage
    data object Connected : LanSseMessage
    data class Disconnected(val errorMessage: String?) : LanSseMessage
}

/**
 * Interceptor di sicurezza: impedisce qualsiasi connessione fuori dalla LAN privata.
 */
class PrivateLanOnlyInterceptor : Interceptor {
    override fun intercept(chain: Interceptor.Chain): Response {
        val req = chain.request()
        val host = req.url.host
        if (!PrivateLanPolicy.isPrivateLanHost(host)) {
            throw IOException("Richiesta bloccata: consentita solo la rete Wi-Fi privata locale.")
        }
        return chain.proceed(req)
    }
}

class LanApiClient {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        isLenient = true
    }

    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()

    /** Un client per ogni PC conosciuto: accetta solo il certificato con quell'impronta. */
    private val clients = ConcurrentHashMap<String, OkHttpClient>()

    private fun clientFor(endpoint: LanEndpoint): OkHttpClient = clients.getOrPut(endpoint.fingerprint) {
        val trust = PinnedTrustManager(endpoint.fingerprint)
        OkHttpClient.Builder()
            .sslSocketFactory(socketFactoryFor(trust), trust)
            // Il certificato è riconosciuto dall'impronta esatta: il nome non aggiunge nulla.
            .hostnameVerifier { _, _ -> true }
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS))
            .followRedirects(false)
            .followSslRedirects(false)
            .addInterceptor(PrivateLanOnlyInterceptor())
            .addNetworkInterceptor(PrivateLanOnlyInterceptor())
            .connectTimeout(6, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .build()
    }

    /** Legge l'impronta di un PC scritto a mano, senza inviargli nulla. */
    suspend fun fingerprint(endpoint: LanEndpoint): String = withContext(Dispatchers.IO) {
        validateEndpoint(endpoint, needsFingerprint = false)
        try {
            readFingerprint(endpoint)
        } catch (e: IOException) {
            throw connectionError(endpoint, e)
        }
    }

    private fun validateEndpoint(endpoint: LanEndpoint, needsFingerprint: Boolean = true) {
        if (!PrivateLanPolicy.isPrivateLanHost(endpoint.host)) {
            throw LanApiException(403, "LAN_FORBIDDEN_ORIGIN", "Si può usare solo un indirizzo della rete Wi-Fi di casa.")
        }
        if (needsFingerprint && !PrivateLanPolicy.isFingerprint(endpoint.fingerprint)) {
            throw LanApiException(0, WRONG_PC, "Manca il codice di sicurezza del PC: ricollegalo con il QR.")
        }
    }

    private fun connectionError(endpoint: LanEndpoint, e: IOException): LanApiException {
        val causes = generateSequence<Throwable>(e) { it.cause }
        return when {
            causes.any { it is WrongPcException } -> LanApiException(
                0, WRONG_PC, "A questo indirizzo risponde un PC diverso da quello collegato. Se hai cambiato PC, ricollegalo con il QR."
            )
            e is SSLException -> LanApiException(
                0, "OLD_PC", "Il PC risponde, ma senza cifratura. Aggiorna AI Chara-Play anche sul PC."
            )
            else -> LanApiException(
                0, OFFLINE, "Il PC non risponde su ${endpoint.host}. Controlla che sia acceso, con AI Chara-Play aperto e sulla stessa rete Wi-Fi."
            )
        }
    }

    private suspend inline fun <reified T> executeJson(
        endpoint: LanEndpoint,
        path: String,
        method: String = "GET",
        token: String? = null,
        bodyJson: String? = null,
        readTimeoutSeconds: Long? = null
    ): T = withContext(Dispatchers.IO) {
        validateEndpoint(endpoint)
        val reqBuilder = Request.Builder()
            .url("${endpoint.baseUrl}$path")
            .header("Accept", "application/json")

        if (!token.isNullOrBlank()) {
            reqBuilder.header("Authorization", "Bearer $token")
        }

        val reqBody: RequestBody? = bodyJson?.toRequestBody(jsonMediaType)
        when (method) {
            "GET" -> reqBuilder.get()
            "POST" -> reqBuilder.post(reqBody ?: "{}".toRequestBody(jsonMediaType))
            "PUT" -> reqBuilder.put(reqBody ?: "{}".toRequestBody(jsonMediaType))
            "PATCH" -> reqBuilder.patch(reqBody ?: "{}".toRequestBody(jsonMediaType))
            "DELETE" -> if (reqBody != null) reqBuilder.delete(reqBody) else reqBuilder.delete()
            else -> reqBuilder.method(method, reqBody)
        }

        val base = clientFor(endpoint)
        val client = if (readTimeoutSeconds == null) base else {
            base.newBuilder().readTimeout(readTimeoutSeconds, TimeUnit.SECONDS).build()
        }

        try {
            client.newCall(reqBuilder.build()).execute().use { resp ->
                val raw = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    val parsedErr = runCatching { json.decodeFromString<ApiErrorPayload>(raw) }.getOrNull()
                    throw LanApiException(
                        httpCode = resp.code,
                        errorCode = parsedErr?.error ?: "HTTP_${resp.code}",
                        message = parsedErr?.message?.replace(CODE_PREFIX, "") ?: "Il PC ha risposto con un errore (${resp.code})."
                    )
                }
                json.decodeFromString<T>(raw)
            }
        } catch (e: LanApiException) {
            throw e
        } catch (e: IOException) {
            throw connectionError(endpoint, e)
        } catch (_: SerializationException) {
            throw LanApiException(0, "BAD_REPLY", "Il PC ha risposto in un modo che l'app non capisce. Porta PC e telefono alla stessa versione.")
        }
    }

    suspend fun ping(endpoint: LanEndpoint): PingResponse =
        executeJson(endpoint, "/api/v2/lan/ping", method = "GET")

    suspend fun pair(endpoint: LanEndpoint, pin: String): PairResponse {
        val deviceLabel = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Smartphone Android" }
        val payload = json.encodeToString(
            PairRequest(
                pin = pin.filter { it.isDigit() },
                deviceName = deviceLabel,
                androidSdk = Build.VERSION.SDK_INT
            )
        )
        return executeJson(endpoint, "/api/v2/lan/pair", method = "POST", bodyJson = payload)
    }

    suspend fun logout(endpoint: LanEndpoint, token: String) {
        runCatching {
            executeJson<Map<String, Boolean>>(endpoint, "/api/v2/lan/logout", method = "POST", token = token)
        }
    }

    suspend fun bootstrap(endpoint: LanEndpoint, token: String): BootstrapResponse =
        executeJson(endpoint, "/api/v2/lan/bootstrap", method = "GET", token = token)

    suspend fun setDirectorEnabled(endpoint: LanEndpoint, token: String, enabled: Boolean): DirectorStatusResponse {
        val body = """{"enabled":$enabled}"""
        return executeJson(endpoint, "/api/v2/lan/ai/director", method = "POST", token = token, bodyJson = body)
    }

    suspend fun getAiStatus(endpoint: LanEndpoint, token: String): DirectorStatusResponse =
        executeJson(endpoint, "/api/v2/lan/ai/status", method = "GET", token = token)

    suspend fun startAi(endpoint: LanEndpoint, token: String, role: String): StartAiResponse {
        val body = json.encodeToString(StartAiRequest(role = role))
        return executeJson(endpoint, "/api/v2/lan/ai/start", method = "POST", token = token, bodyJson = body)
    }

    suspend fun listStories(endpoint: LanEndpoint, token: String): List<Story> =
        executeJson(endpoint, "/api/v2/lan/stories", method = "GET", token = token)

    suspend fun getStory(endpoint: LanEndpoint, token: String, storyId: String): Story =
        executeJson(endpoint, "/api/v2/lan/stories/$storyId", method = "GET", token = token)

    suspend fun createStory(endpoint: LanEndpoint, token: String, input: StoryCreateInput): Story =
        executeJson(
            endpoint,
            "/api/v2/lan/stories",
            method = "POST",
            token = token,
            bodyJson = json.encodeToString(input)
        )

    suspend fun deleteStory(endpoint: LanEndpoint, token: String, storyId: String) {
        executeJson<Map<String, kotlinx.serialization.json.JsonElement>>(
            endpoint,
            "/api/v2/lan/stories/$storyId",
            method = "DELETE",
            token = token
        )
    }

    suspend fun updateStorySettings(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        patch: StorySettingsPatch
    ): Story = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/settings",
        method = "PATCH",
        token = token,
        bodyJson = json.encodeToString(patch)
    )

    suspend fun startStoryWithAi(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        targetCharacterId: String? = null,
        useSimulation: Boolean? = null
    ): ChatStartResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/start",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(StartStoryInput(targetCharacterId, useSimulation))
    )

    suspend fun triggerLoreEvent(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        targetCharacterId: String? = null,
        useSimulation: Boolean? = null
    ): ChatStartResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/lore-event",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(StartStoryInput(targetCharacterId, useSimulation))
    )

    suspend fun sendMessage(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        input: SendMessageInput
    ): ChatStartResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/messages",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(input)
    )

    suspend fun regenerateVariant(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        messageId: String,
        useSimulation: Boolean? = null
    ): ChatStartResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/messages/$messageId/regenerate",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(RegenerateInput(useSimulation))
    )

    /** Chiede all'AI Regista del PC di trasformare un fumetto in una nuova voce del Lorebook. */
    suspend fun extractLorebookFromMessage(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        messageId: String,
        useSimulation: Boolean? = null
    ): LorebookEntry = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/messages/$messageId/lorebook",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(RegenerateInput(useSimulation)),
        readTimeoutSeconds = 65L
    )

    suspend fun editMessage(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        messageId: String,
        content: String
    ): Message {
        val body = json.encodeToString(mapOf("content" to content))
        return executeJson(
            endpoint,
            "/api/v2/lan/stories/$storyId/messages/$messageId",
            method = "PATCH",
            token = token,
            bodyJson = body
        )
    }

    suspend fun setMessageVariant(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        messageId: String,
        variantIndex: Int
    ): Message = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/messages/$messageId/variant",
        method = "POST",
        token = token,
        bodyJson = """{"variant_index":$variantIndex}"""
    )

    suspend fun rewindStory(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        messageId: String
    ): RewindResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/rewind",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(mapOf("message_id" to messageId))
    )

    suspend fun undoRewind(endpoint: LanEndpoint, token: String, storyId: String): Story =
        executeJson(endpoint, "/api/v2/lan/stories/$storyId/rewind/undo", method = "POST", token = token)

    /** Riprende la risposta rimasta a metà, o fa rispondere chi non ha ancora risposto. */
    suspend fun continueStory(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        targetCharacterId: String? = null,
        useSimulation: Boolean? = null
    ): ChatStartResult = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/continue",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(StartStoryInput(targetCharacterId, useSimulation))
    )

    suspend fun stopGeneration(endpoint: LanEndpoint, token: String, storyId: String) {
        executeJson<Map<String, Boolean>>(
            endpoint,
            "/api/v2/lan/stories/$storyId/stop",
            method = "POST",
            token = token
        )
    }

    suspend fun updateMemory(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        input: MemoryUpdateInput
    ): StoryMemory = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/memory",
        method = "PUT",
        token = token,
        bodyJson = json.encodeToString(input)
    )

    suspend fun regenerateMemory(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        useSimulation: Boolean? = null
    ): StoryMemory = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/memory/regenerate",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(RegenerateInput(useSimulation = useSimulation)),
        readTimeoutSeconds = 125L
    )

    suspend fun createLorebookEntry(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        input: LorebookInput
    ): LorebookEntry = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/lorebook",
        method = "POST",
        token = token,
        bodyJson = json.encodeToString(input)
    )

    suspend fun updateLorebookEntry(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        entryId: String,
        input: LorebookInput
    ): LorebookEntry = executeJson(
        endpoint,
        "/api/v2/lan/stories/$storyId/lorebook/$entryId",
        method = "PATCH",
        token = token,
        bodyJson = json.encodeToString(input)
    )

    suspend fun deleteLorebookEntry(
        endpoint: LanEndpoint,
        token: String,
        storyId: String,
        entryId: String
    ) {
        executeJson<Map<String, kotlinx.serialization.json.JsonElement>>(
            endpoint,
            "/api/v2/lan/stories/$storyId/lorebook/$entryId",
            method = "DELETE",
            token = token
        )
    }

    fun openEventStream(
        endpoint: LanEndpoint,
        token: String,
        onEvent: (LanSseMessage) -> Unit
    ): EventSource {
        validateEndpoint(endpoint)
        val req = Request.Builder()
            .url("${endpoint.baseUrl}/api/v2/lan/events")
            .header("Authorization", "Bearer $token")
            .header("Accept", "text/event-stream")
            .get()
            .build()

        return EventSources.createFactory(clientFor(endpoint).newBuilder()
            // Il PC manda un battito ogni 15 secondi: se tace a lungo si è spento di colpo.
            .readTimeout(40, TimeUnit.SECONDS).build()).newEventSource(
            req,
            object : EventSourceListener() {
                override fun onOpen(eventSource: EventSource, response: Response) {
                    onEvent(LanSseMessage.Connected)
                }

                override fun onEvent(
                    eventSource: EventSource,
                    id: String?,
                    type: String?,
                    data: String
                ) {
                    when (type) {
                        "chat_stream" -> runCatching {
                            json.decodeFromString<ChatStreamEvent>(data)
                        }.getOrNull()?.let { onEvent(LanSseMessage.Chat(it)) }

                        "story_updated" -> runCatching {
                            json.decodeFromString<StoryUpdatedEvent>(data)
                        }.getOrNull()?.let { onEvent(LanSseMessage.StoryUpdated(it.storyId, it.reason)) }

                        "stories_changed" -> onEvent(
                            LanSseMessage.StoriesChanged(runCatching { json.decodeFromString<SessionRevokedEvent>(data).reason }.getOrNull().orEmpty())
                        )

                        "ai_status" -> runCatching {
                            json.decodeFromString<DualAiInfo>(data)
                        }.getOrNull()?.let { onEvent(LanSseMessage.AiStatus(it)) }

                        "session_revoked" -> {
                            val msg = runCatching {
                                json.decodeFromString<SessionRevokedEvent>(data).reason
                            }.getOrNull() ?: "Dispositivo scollegato dal PC."
                            onEvent(LanSseMessage.SessionRevoked(msg))
                        }

                        "server_paused" -> {
                            val msg = runCatching {
                                json.decodeFromString<SessionRevokedEvent>(data).reason
                            }.getOrNull() ?: "Collegamento Wi-Fi messo in pausa sul PC."
                            onEvent(LanSseMessage.ServerPaused(msg))
                        }
                    }
                }

                override fun onClosed(eventSource: EventSource) {
                    onEvent(LanSseMessage.Disconnected(null))
                }

                override fun onFailure(eventSource: EventSource, t: Throwable?, response: Response?) {
                    val code = response?.code ?: 0
                    val problem = (t as? IOException)?.let { connectionError(endpoint, it).message }
                    when (code) {
                        401 -> onEvent(
                            LanSseMessage.SessionRevoked(
                                "Il PC ha scollegato questo telefono. Collegalo di nuovo con il QR."
                            )
                        )
                        403 -> onEvent(
                            LanSseMessage.ServerPaused(
                                "Sul PC il collegamento con il telefono è spento. Riaccendilo in Quinte."
                            )
                        )
                        else -> onEvent(LanSseMessage.Disconnected(problem))
                    }
                }
            }
        )
    }

    companion object {
        /** Il PC non risponde: si può riprovare più tardi. */
        const val OFFLINE = "CONNECTION_ERROR"

        /** Risponde un certificato diverso: non si riprova da soli. */
        const val WRONG_PC = "WRONG_PC"

        private val CODE_PREFIX = Regex("^[A-Z][A-Z_]+:\\s*")
    }
}
