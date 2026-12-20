package it.lucamaiolini.aicharaplay.companion.network

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class ApiErrorPayload(
    val error: String = "REQUEST_ERROR",
    val message: String = "Errore di comunicazione con il PC."
)

@Serializable
data class PingResponse(
    @SerialName("app_name") val appName: String = "AI Chara-Play",
    val version: String = "",
    val protocol: String = "",
    @SerialName("min_android_sdk") val minAndroidSdk: Int = 35,
    @SerialName("requires_pin") val requiresPin: Boolean = true,
    @SerialName("pin_mode") val pinMode: String = "temporary",
    @SerialName("android_only") val androidOnly: Boolean = true
)

@Serializable
data class PairRequest(
    val pin: String,
    @SerialName("device_name") val deviceName: String,
    @SerialName("android_sdk") val androidSdk: Int
)

@Serializable
data class PairResponse(
    @SerialName("session_token") val sessionToken: String,
    @SerialName("device_id") val deviceId: String,
    @SerialName("expires_in_seconds") val expiresInSeconds: Long = 0,
    @SerialName("server_version") val serverVersion: String = "",
    @SerialName("app_name") val appName: String = "AI Chara-Play"
)

@Serializable
data class DualAiInfo(
    @SerialName("actor_status") val actorStatus: String = "standby",
    @SerialName("actor_device") val actorDevice: String = "GPU CUDA (16 GB VRAM)",
    @SerialName("actor_model_id") val actorModelId: String? = null,
    @SerialName("actor_model_name") val actorModelName: String = "Nessun modello attivo",
    @SerialName("actor_vram_estimated_mb") val actorVramEstimatedMb: Long = 0,
    @SerialName("actor_status_message") val actorStatusMessage: String = "",
    @SerialName("director_enabled") val directorEnabled: Boolean = true,
    @SerialName("director_status") val directorStatus: String = "standby",
    @SerialName("director_device") val directorDevice: String = "CPU + RAM (32 GB RAM)",
    @SerialName("director_model_id") val directorModelId: String? = null,
    @SerialName("director_model_name") val directorModelName: String = "Nessun modello attivo",
    @SerialName("director_ram_estimated_mb") val directorRamEstimatedMb: Long = 0,
    @SerialName("director_status_message") val directorStatusMessage: String = "",
    @SerialName("director_last_update_ms") val directorLastUpdateMs: Long = 0
)

@Serializable
data class Persona(
    val id: String,
    val name: String,
    @SerialName("role_summary") val roleSummary: String = "",
    val appearance: String = "",
    val notes: String = "",
    @SerialName("avatar_initials") val avatarInitials: String = "TU",
    @SerialName("avatar_accent") val avatarAccent: String = "#8E8578",
    @SerialName("is_default") val isDefault: Boolean = false
)

@Serializable
data class Character(
    val id: String,
    val name: String,
    val subtitle: String = "",
    @SerialName("avatar_initials") val avatarInitials: String = "AI",
    @SerialName("avatar_accent") val avatarAccent: String = "#D4A359",
    val appearance: String = "",
    val personality: String = "",
    @SerialName("speech_style") val speechStyle: String = "",
    val boundaries: String = "",
    @SerialName("opening_message") val openingMessage: String = "",
    val tags: List<String> = emptyList()
)

@Serializable
data class Scenario(
    val id: String,
    val title: String,
    val setting: String = "",
    val atmosphere: String = "",
    @SerialName("opening_premise") val openingPremise: String = "",
    @SerialName("default_style") val defaultStyle: String = "gotico",
    @SerialName("default_explicit") val defaultExplicit: Boolean = false,
    @SerialName("recommended_character_ids") val recommendedCharacterIds: List<String> = emptyList()
)

@Serializable
data class StorySettings(
    @SerialName("explicit_mode") val explicitMode: Boolean = false,
    @SerialName("literary_style") val literaryStyle: String = "gotico",
    @SerialName("custom_style_prompt") val customStylePrompt: String = "",
    val pov: String = "third_person",
    @SerialName("response_length") val responseLength: String = "medium",
    val creativity: String = "balanced",
    @SerialName("director_enabled") val directorEnabled: Boolean = true,
    @SerialName("pre_turn_director") val preTurnDirector: Boolean = true,
    @SerialName("lore_events_enabled") val loreEventsEnabled: Boolean = true,
    @SerialName("lore_events_frequency") val loreEventsFrequency: String = "medium",
    @SerialName("auto_lore_archive") val autoLoreArchive: Boolean = true
)

@Serializable
data class StorySettingsPatch(
    val title: String? = null,
    @SerialName("user_persona_id") val userPersonaId: String? = null,
    @SerialName("active_character_ids") val activeCharacterIds: List<String>? = null,
    @SerialName("explicit_mode") val explicitMode: Boolean? = null,
    @SerialName("literary_style") val literaryStyle: String? = null,
    @SerialName("custom_style_prompt") val customStylePrompt: String? = null,
    val pov: String? = null,
    @SerialName("response_length") val responseLength: String? = null,
    val creativity: String? = null,
    @SerialName("director_enabled") val directorEnabled: Boolean? = null,
    @SerialName("pre_turn_director") val preTurnDirector: Boolean? = null,
    @SerialName("lore_events_enabled") val loreEventsEnabled: Boolean? = null,
    @SerialName("lore_events_frequency") val loreEventsFrequency: String? = null,
    @SerialName("auto_lore_archive") val autoLoreArchive: Boolean? = null
)

@Serializable
data class StoryMemory(
    val summary: String = "",
    @SerialName("director_notes") val directorNotes: String = "",
    @SerialName("locked_by_user") val lockedByUser: Boolean = false,
    @SerialName("updated_at") val updatedAt: String = ""
)

@Serializable
data class MemoryUpdateInput(
    val summary: String? = null,
    @SerialName("director_notes") val directorNotes: String? = null,
    @SerialName("locked_by_user") val lockedByUser: Boolean? = null
)

@Serializable
data class LorebookEntry(
    val id: String,
    val title: String,
    val keywords: List<String> = emptyList(),
    val content: String = "",
    val enabled: Boolean = true,
    @SerialName("always_active") val alwaysActive: Boolean = false
)

@Serializable
data class LorebookInput(
    val title: String,
    val keywords: List<String> = emptyList(),
    val content: String = "",
    val enabled: Boolean = true,
    @SerialName("always_active") val alwaysActive: Boolean = false
)

@Serializable
data class Message(
    val id: String,
    val role: String,
    @SerialName("speaker_id") val speakerId: String,
    @SerialName("speaker_name") val speakerName: String,
    @SerialName("avatar_initials") val avatarInitials: String = "AI",
    @SerialName("avatar_accent") val avatarAccent: String = "#D4A359",
    @SerialName("active_variant") val activeVariant: Int = 0,
    val variants: List<String> = emptyList(),
    val timestamp: String = ""
)

@Serializable
data class Story(
    val id: String,
    val title: String,
    @SerialName("updated_at") val updatedAt: String = "",
    @SerialName("scenario_id") val scenarioId: String? = null,
    @SerialName("user_persona_id") val userPersonaId: String = "",
    @SerialName("active_character_ids") val activeCharacterIds: List<String> = emptyList(),
    val settings: StorySettings = StorySettings(),
    val memory: StoryMemory = StoryMemory(),
    val lorebook: List<LorebookEntry> = emptyList(),
    val messages: List<Message> = emptyList()
)

@Serializable
data class StoryCreateInput(
    val title: String,
    @SerialName("scenario_id") val scenarioId: String? = null,
    @SerialName("user_persona_id") val userPersonaId: String? = null,
    @SerialName("active_character_ids") val activeCharacterIds: List<String> = emptyList()
)

@Serializable
data class BootstrapResponse(
    @SerialName("server_version") val serverVersion: String = "",
    @SerialName("dual_ai") val dualAi: DualAiInfo = DualAiInfo(),
    @SerialName("director_enabled") val directorEnabled: Boolean = true,
    val personas: List<Persona> = emptyList(),
    val characters: List<Character> = emptyList(),
    val scenarios: List<Scenario> = emptyList(),
    val stories: List<Story> = emptyList(),
    @SerialName("active_story_id") val activeStoryId: String? = null
)

@Serializable
data class DirectorStatusResponse(
    @SerialName("director_enabled") val directorEnabled: Boolean = true,
    @SerialName("dual_ai") val dualAi: DualAiInfo = DualAiInfo()
)

@Serializable
data class StartAiRequest(
    val role: String
)

@Serializable
data class StartAiResponse(
    val started: Boolean = false,
    val role: String = "both",
    val message: String = "",
    @SerialName("director_enabled") val directorEnabled: Boolean = true,
    @SerialName("dual_ai") val dualAi: DualAiInfo = DualAiInfo()
)

@Serializable
data class StartStoryInput(
    @SerialName("target_character_id") val targetCharacterId: String? = null,
    @SerialName("use_simulation") val useSimulation: Boolean? = null
)

@Serializable
data class SendMessageInput(
    val content: String,
    @SerialName("user_persona_id") val userPersonaId: String? = null,
    @SerialName("target_character_id") val targetCharacterId: String? = null,
    @SerialName("use_simulation") val useSimulation: Boolean? = null
)

@Serializable
data class RegenerateInput(
    @SerialName("use_simulation") val useSimulation: Boolean? = null
)

@Serializable
data class ChatStartResult(
    @SerialName("story_id") val storyId: String,
    @SerialName("message_id") val messageId: String,
    @SerialName("speaker_id") val speakerId: String,
    @SerialName("speaker_name") val speakerName: String,
    @SerialName("variant_index") val variantIndex: Int = 0,
    @SerialName("variants_total") val variantsTotal: Int = 1,
    val simulated: Boolean = false,
    val story: Story? = null,
    val message: Message? = null
)

@Serializable
data class ChatStreamEvent(
    @SerialName("story_id") val storyId: String,
    val event: String,
    @SerialName("message_id") val messageId: String? = null,
    @SerialName("speaker_id") val speakerId: String? = null,
    @SerialName("speaker_name") val speakerName: String? = null,
    @SerialName("variant_index") val variantIndex: Int? = null,
    @SerialName("variants_total") val variantsTotal: Int? = null,
    val delta: String? = null,
    @SerialName("full_text") val fullText: String? = null,
    @SerialName("tokens_generated") val tokensGenerated: Int? = null,
    @SerialName("tokens_per_sec") val tokensPerSec: Double? = null,
    val status: String? = null,
    @SerialName("memory_updated") val memoryUpdated: Boolean? = null,
    @SerialName("activated_lore_ids") val activatedLoreIds: List<String>? = null,
    val code: String? = null,
    val message: String? = null,
    @SerialName("is_regeneration") val isRegeneration: Boolean? = null,
    @SerialName("lore_event_title") val loreEventTitle: String? = null,
    @SerialName("lore_event_cliche") val loreEventCliche: String? = null,
    @SerialName("lore_event_summary") val loreEventSummary: String? = null
)

@Serializable
data class StoryUpdatedEvent(
    @SerialName("story_id") val storyId: String,
    val reason: String = ""
)

@Serializable
data class SessionRevokedEvent(
    val reason: String = "Sessione terminata dal PC."
)

class LanApiException(
    val httpCode: Int,
    val errorCode: String,
    override val message: String
) : Exception(message)

data class LiteraryStyleOption(
    val id: String,
    val label: String,
    val hint: String
)

val LITERARY_STYLES: List<LiteraryStyleOption> = listOf(
    LiteraryStyleOption("classico", "Classico", "Prosa elegante, ritmo posato e dettagli atmosferici."),
    LiteraryStyleOption("gotico", "Gotico", "Ombre, luci fioche, tensione psicologica e mistero."),
    LiteraryStyleOption("noir", "Noir", "Frasi asciutte, dialoghi taglienti e segreti."),
    LiteraryStyleOption("fantasy_epico", "Fantasy Epico", "Tono solenne, senso del mondo ed evocazione."),
    LiteraryStyleOption("intimista", "Intimista", "Sguardi, silenzi, sfumature emotive e vicinanza."),
    LiteraryStyleOption("contemporaneo", "Contemporaneo", "Italiano naturale, moderno e dialoghi diretti."),
    LiteraryStyleOption("erotico", "Erotico", "Tensione sensuale e desiderio; esplicitezza regolata dalla Modalità Esplicita."),
    LiteraryStyleOption("personalizzato", "Personalizzato", "Istruzioni personalizzate scritte per la storia.")
)
