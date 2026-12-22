package it.lucamaiolini.aicharaplay.companion

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import it.lucamaiolini.aicharaplay.companion.network.Character
import it.lucamaiolini.aicharaplay.companion.network.ChatStartResult
import it.lucamaiolini.aicharaplay.companion.network.ChatStreamEvent
import it.lucamaiolini.aicharaplay.companion.network.DualAiInfo
import it.lucamaiolini.aicharaplay.companion.network.LanApiClient
import it.lucamaiolini.aicharaplay.companion.network.LanApiException
import it.lucamaiolini.aicharaplay.companion.network.LanSseMessage
import it.lucamaiolini.aicharaplay.companion.network.LorebookEntry
import it.lucamaiolini.aicharaplay.companion.network.LorebookInput
import it.lucamaiolini.aicharaplay.companion.network.MemoryUpdateInput
import it.lucamaiolini.aicharaplay.companion.network.Persona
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
import it.lucamaiolini.aicharaplay.companion.updater.UpdateController
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.sse.EventSource

enum class Vista { LIBRERIA, SCENA, PC }

/** NUOVO: nessun PC collegato. CERCO: primo tentativo. OK: collegato. VIA: collegato, ma ora non risponde. */
enum class Rete { NUOVO, CERCO, OK, VIA }

enum class Passo { QR, INDIRIZZO, CODICE, PIN }

data class Collegamento(
    val passo: Passo = Passo.QR,
    val indirizzo: String = "",
    val pc: LanEndpoint? = null,
    val pin: String = "",
    val occupato: Boolean = false,
    val errore: String? = null,
    val vecchio: Boolean = false
)

/** La risposta che si sta scrivendo in questo momento sul PC. */
data class Viva(
    val id: String,
    val personaggio: String,
    val nome: String,
    val testo: String = "",
    val nuovaVersione: Boolean = false
)

data class Avviso(val testo: String, val annulla: (() -> Unit)? = null, val numero: Long = 0)

data class Stato(
    val vista: Vista = Vista.LIBRERIA,
    val rete: Rete = Rete.NUOVO,
    val problema: String? = null,
    val collega: Collegamento = Collegamento(),
    val sessione: SavedLanSession? = null,

    val motori: DualAiInfo = DualAiInfo(),
    val registaAcceso: Boolean = true,
    val avvioChiesto: Boolean = false,
    val prova: Boolean = false,

    val identita: List<Persona> = emptyList(),
    val personaggi: List<Character> = emptyList(),
    val luoghi: List<Scenario> = emptyList(),
    val storie: List<Story> = emptyList(),
    val storia: Story? = null,
    val nascosti: Set<String> = emptySet(),

    val viva: Viva? = null,
    /** Lavoro in corso che blocca la scrittura. */
    val attesa: String? = null,
    /** Quello che fa il Regista dietro le quinte, senza bloccare nulla. */
    val nota: String? = null,
    val inAttesa: List<InAttesa> = emptyList(),

    val lettura: ReaderVisualPrefs = ReaderVisualPrefs(),
    val siparioAutomatico: Boolean = true,
    val nienteSchermate: Boolean = true,
    val avviso: Avviso? = null
) {
    val attore: String get() = motori.actorStatus
    /** "updating" vuol dire acceso e intento a prendere appunti: si può continuare a scrivere. */
    val regista: String get() = when {
        !registaAcceso -> "standby"
        motori.directorStatus == "updating" -> "ready"
        else -> motori.directorStatus
    }
    val pronti: Boolean get() = prova || (attore == "ready" && regista == "ready")
    val siSvegliano: Boolean get() = !pronti && (avvioChiesto || attore == "starting" || regista == "starting")
    val occupata: Boolean get() = viva != null || attesa != null
    val libera: Boolean get() = rete == Rete.OK && pronti && !occupata
    fun inAttesaPer(id: String?): InAttesa? = inAttesa.firstOrNull { it.storia == id }
}

/** Il motore ha provato a partire e ha rinunciato. */
private fun guasto(stato: String) = stato == "error" || stato.startsWith("missing")

class CompanionViewModel(application: Application) : AndroidViewModel(application) {

    private val store = SecureTokenStore(application)
    private val api = LanApiClient()
    private val json = Json { ignoreUnknownKeys = true }
    val aggiornamenti = UpdateController(application, store, viewModelScope)

    /** Il sipario è calato: finché non si riapre, dell'app non si vede nulla. */
    var coperto by mutableStateOf(store.autoCurtain && store.loadSession() != null)

    /** Sta qui e non nello Stato perché il campo di testo ha bisogno di risposte immediate. */
    val penne = mutableStateMapOf<String, Penna>()

    private var sse: EventSource? = null
    private var sseGiro = 0L
    private var riprova: Job? = null
    private var tentativi = 0
    private var carico: Job? = null
    private var controllo: Job? = null
    private var numeroAvvisi = 0L
    private val daCancellare = mutableMapOf<String, Pair<Job, suspend () -> Unit>>()
    private var consegna: Job? = null

    private val _ui = MutableStateFlow(
        Stato(
            lettura = store.loadReaderPrefs(),
            siparioAutomatico = store.autoCurtain,
            nienteSchermate = store.blockScreenshots,
            inAttesa = store.loadQueue()?.let { runCatching { json.decodeFromString<List<InAttesa>>(it) }.getOrNull() }.orEmpty(),
            collega = Collegamento(
                indirizzo = store.loadLastEndpoint()?.let { "${it.host}:${it.port}" }.orEmpty(),
                vecchio = store.hasOutdatedSession()
            )
        )
    )
    val ui: StateFlow<Stato> = _ui.asStateFlow()

    init {
        store.loadSession()?.let { s ->
            _ui.update { it.copy(sessione = s, rete = Rete.CERCO) }
            entra(s)
        }
    }

    override fun onCleared() {
        chiudiFilo()
        super.onCleared()
    }

    // ---------------------------------------------------------------- avvisi

    private fun di(testo: String, annulla: (() -> Unit)? = null) {
        _ui.update { it.copy(avviso = Avviso(testo, annulla, ++numeroAvvisi)) }
    }

    fun togliAvviso(numero: Long) = _ui.update { if (it.avviso?.numero == numero) it.copy(avviso = null) else it }

    private fun guaio(e: Throwable) {
        when {
            e is CancellationException -> throw e
            e is LanApiException && e.httpCode == 401 -> scollegato("Il PC non riconosce più questo telefono. Collegalo di nuovo.")
            e is LanApiException && e.errorCode == LanApiClient.OFFLINE -> {
                caduto(e.message)
                di("Il PC non risponde.")
            }
            else -> di(e.message ?: "Qualcosa non è andato.")
        }
    }

    // ---------------------------------------------------------------- collegamento

    private fun collega(f: (Collegamento) -> Collegamento) = _ui.update { it.copy(collega = f(it.collega)) }

    fun passo(p: Passo) = collega { it.copy(passo = p, pin = "", errore = null, occupato = false) }

    fun scriviIndirizzo(v: String) = collega { it.copy(indirizzo = v, errore = null) }

    fun inquadrato(testo: String) {
        val pc = PrivateLanPolicy.parseEndpointInput(testo)
        when {
            pc == null -> collega { it.copy(errore = "Questo codice non viene da AI Chara-Play. Sul PC apri Quinte, poi Telefono.") }
            pc.fingerprint.isEmpty() -> collega { it.copy(errore = "Il PC usa una versione senza cifratura. Aggiorna AI Chara-Play sul PC e inquadra il codice nuovo.") }
            else -> cerca(pc)
        }
    }

    /** Senza QR l'impronta arriva dal PC stesso: va confrontata a occhio prima di fidarsi. */
    fun cercaIndirizzo() {
        val pc = PrivateLanPolicy.parseEndpointInput(ui.value.collega.indirizzo)
        if (pc == null) {
            collega { it.copy(errore = "Scrivi l'indirizzo che vedi sul PC, per esempio 192.168.1.42:8780.") }
            return
        }
        collega { it.copy(occupato = true, errore = null) }
        viewModelScope.launch {
            try {
                val impronta = api.fingerprint(pc)
                collega { it.copy(occupato = false, passo = Passo.CODICE, pc = pc.copy(fingerprint = impronta)) }
            } catch (e: LanApiException) {
                collega { it.copy(occupato = false, errore = e.message) }
            }
        }
    }

    fun codiceUguale() = ui.value.collega.pc?.let { cerca(it) } ?: Unit

    private fun cerca(pc: LanEndpoint) {
        collega { it.copy(occupato = true, errore = null) }
        viewModelScope.launch {
            try {
                api.ping(pc)
                store.saveLastEndpoint(pc)
                collega { it.copy(occupato = false, passo = Passo.PIN, pc = pc, pin = "", indirizzo = "${pc.host}:${pc.port}") }
            } catch (e: LanApiException) {
                collega { it.copy(occupato = false, errore = e.message) }
            }
        }
    }

    fun cifra(c: Char) {
        val ora = ui.value.collega
        if (ora.occupato || ora.pin.length >= 6 || !c.isDigit()) return
        collega { it.copy(pin = it.pin + c, errore = null) }
        if (ora.pin.length == 5) abbina()
    }

    fun togliCifra() = collega { if (it.occupato) it else it.copy(pin = it.pin.dropLast(1), errore = null) }

    private fun abbina() {
        val c = ui.value.collega
        val pc = c.pc ?: return
        collega { it.copy(occupato = true) }
        viewModelScope.launch {
            try {
                val r = api.pair(pc, c.pin)
                val s = SavedLanSession(pc, r.sessionToken, r.deviceId)
                store.saveSession(s)
                _ui.update { it.copy(sessione = s, rete = Rete.CERCO, vista = Vista.LIBRERIA, collega = Collegamento(indirizzo = c.indirizzo)) }
                entra(s)
                di("Telefono collegato al PC.")
            } catch (e: LanApiException) {
                collega { it.copy(occupato = false, pin = "", errore = e.message) }
            }
        }
    }

    fun scollega() {
        val s = ui.value.sessione ?: return
        val sospese = daCancellare.values.toList()
        daCancellare.clear()
        viewModelScope.launch {
            // Prima le eliminazioni già chieste: dopo il PC non accetterebbe più niente da questo telefono.
            withTimeoutOrNull(5000) { sospese.forEach { (attesa, azione) -> attesa.cancel(); runCatching { azione() } } }
            scollegato(null)
            di("Telefono scollegato.")
            api.logout(s.endpoint, s.sessionToken)
        }
    }

    private fun scollegato(perche: String?) {
        val persi = ui.value.inAttesa.isNotEmpty()
        val motivo = if (perche != null && persi) "$perche I messaggi non ancora consegnati sono stati tolti dal telefono." else perche
        carico?.cancel()
        consegna?.cancel()
        chiudiFilo()
        riprova?.cancel()
        store.clearSession()
        penne.clear()
        _ui.update {
            Stato(
                lettura = it.lettura,
                siparioAutomatico = it.siparioAutomatico,
                nienteSchermate = it.nienteSchermate,
                collega = Collegamento(indirizzo = it.collega.indirizzo, errore = motivo)
            )
        }
    }

    // ---------------------------------------------------------------- filo con il PC

    /** Esegue una richiesta al PC collegato e racconta gli errori. */
    private fun chiedi(f: suspend (LanEndpoint, String) -> Unit): Job = viewModelScope.launch {
        val s = ui.value.sessione ?: return@launch
        try {
            f(s.endpoint, s.sessionToken)
        } catch (e: Exception) {
            guaio(e)
        }
    }

    private fun entra(s: SavedLanSession) {
        if (carico?.isActive == true) return
        carico = viewModelScope.launch {
            try {
                raccogli(s)
                apriFilo(s)
            } catch (e: LanApiException) {
                when {
                    e.httpCode == 401 -> scollegato("Il PC non riconosce più questo telefono. Collegalo di nuovo.")
                    e.httpCode == 403 -> caduto("Sul PC il collegamento con il telefono è spento. Riaccendilo in Quinte.")
                    else -> caduto(e.message)
                }
            }
        }
    }

    /** Rilegge tutto dal PC. La storia aperta si chiede a parte: l'elenco porta solo l'ultimo turno. */
    private suspend fun raccogli(s: SavedLanSession) {
        val b = api.bootstrap(s.endpoint, s.sessionToken)
        val id = ui.value.storia?.id ?: b.activeStoryId?.takeIf { a -> b.stories.any { it.id == a } } ?: b.stories.firstOrNull()?.id
        val piena = id?.let { x -> if (b.stories.any { it.id == x }) api.getStory(s.endpoint, s.sessionToken, x) else null }
        _ui.update {
            it.copy(
                rete = Rete.OK, problema = null,
                motori = b.dualAi, registaAcceso = b.directorEnabled, avvioChiesto = it.avvioChiesto && !guasto(b.dualAi.actorStatus),
                identita = b.personas, personaggi = b.characters, luoghi = b.scenarios,
                storie = b.stories, storia = if (it.storia != null && it.storia.id != id) it.storia else piena, viva = null, attesa = null, nota = null,
                vista = if (piena == null && it.storia?.id == id && it.vista == Vista.SCENA) Vista.LIBRERIA else it.vista
            )
        }
        tentativi = 0
        consegnaInAttesa()
    }

    private fun apriFilo(s: SavedLanSession) {
        chiudiFilo()
        val giro = sseGiro
        var perso = false
        sse = api.openEventStream(s.endpoint, s.sessionToken) { m ->
            viewModelScope.launch {
                if (giro != sseGiro) return@launch
                if (m is LanSseMessage.Disconnected) perso = true
                when {
                    m !is LanSseMessage.Connected -> ascolta(m)
                    perso -> entra(s)
                    // Quello che è cambiato tra la lettura e l'apertura del filo.
                    ui.value.viva == null -> ui.value.storia?.let { rileggi(it.id) }
                }
            }
        }
    }

    private fun chiudiFilo() {
        sseGiro++
        sse?.cancel()
        sse = null
    }

    private fun caduto(motivo: String?) {
        if (ui.value.sessione == null) return
        chiudiFilo()
        _ui.update { it.copy(rete = Rete.VIA, problema = motivo ?: it.problema, viva = null, attesa = null, nota = null) }
        if (riprova?.isActive == true) return
        riprova = viewModelScope.launch {
            delay((2000L shl tentativi.coerceAtMost(3)).coerceAtMost(15000L))
            tentativi++
            riprova = null
            ui.value.sessione?.let { if (ui.value.rete == Rete.VIA) entra(it) }
        }
    }

    fun riprovaOra() {
        riprova?.cancel()
        riprova = null
        tentativi = 0
        ui.value.sessione?.let { entra(it) }
    }

    fun tornaInPrimoPiano() {
        aggiornamenti.onResumed()
        val u = ui.value
        if (u.sessione != null && u.rete != Rete.CERCO && u.viva == null) riprovaOra()
    }

    private fun ascolta(m: LanSseMessage) {
        when (m) {
            LanSseMessage.Connected -> Unit
            is LanSseMessage.Disconnected -> caduto(m.errorMessage)
            is LanSseMessage.ServerPaused -> caduto(m.reason)
            is LanSseMessage.SessionRevoked -> scollegato(m.reason)
            is LanSseMessage.AiStatus -> motori(m.info, m.info.directorEnabled)
            is LanSseMessage.StoryUpdated -> if (ui.value.viva == null) {
                if (m.storyId == ui.value.storia?.id) rileggi(m.storyId)
                rileggiElenco()
            }
            is LanSseMessage.StoriesChanged ->
                if (m.reason == "resync" || m.reason == "backup_restored") ui.value.sessione?.let { entra(it) } else rileggiElenco()
            is LanSseMessage.Chat -> recita(m.payload)
        }
    }

    // ---------------------------------------------------------------- la risposta che arriva

    private fun recita(e: ChatStreamEvent) {
        val s = ui.value.storia ?: return
        if (e.storyId != s.id) return
        when (e.event) {
            "message_start" -> {
                val id = e.messageId ?: return
                val prima = s.messages.firstOrNull { it.id == id }
                val nuova = prima != null && (e.variantIndex ?: prima.activeVariant) >= prima.variants.size
                _ui.update {
                    it.copy(
                        attesa = null,
                        viva = Viva(id, e.speakerId.orEmpty(), e.speakerName ?: prima?.speakerName ?: "…", if (nuova) "" else prima?.testo.orEmpty(), nuova)
                    )
                }
            }
            "token" -> _ui.update {
                val v = it.viva
                when {
                    // Arrivati a risposta già cominciata: il testo intero si vedrà alla fine.
                    v == null || (e.messageId != null && v.id != e.messageId) -> it.copy(attesa = "La risposta sta arrivando…")
                    else -> it.copy(attesa = it.attesa?.takeIf { a -> a == "Interrompo…" }, viva = v.copy(testo = e.fullText ?: (v.testo + e.delta.orEmpty())))
                }
            }
            "message_done" -> {
                e.fullText?.let { t -> _ui.update { it.copy(viva = it.viva?.copy(testo = t)) } }
                fine(s.id)
            }
            "error" -> {
                di(e.message ?: "La risposta non è arrivata.")
                fine(s.id)
            }
            "director_status" -> regia(e, s.id)
        }
    }

    /** Il testo vivo resta a schermo finché non arriva la storia aggiornata, così la pagina non salta. */
    private fun fine(id: String) {
        chiedi { pc, t ->
            val f = runCatching { api.getStory(pc, t, id) }
            _ui.update { it.copy(viva = null, attesa = null) }
            tieni(f.getOrThrow())
        }
    }

    private fun regia(e: ChatStreamEvent, id: String) {
        when (e.status) {
            "checking" -> _ui.update { it.copy(attesa = "Il Regista controlla la scena…") }
            "event_planning" -> _ui.update { it.copy(attesa = "Il Regista prepara un colpo di scena…") }
            "empty_retry", "language_retry" -> _ui.update { it.copy(attesa = "Riprova da capo…", viva = it.viva?.copy(testo = "")) }
            "updating" -> _ui.update { it.copy(nota = "Il Regista prende appunti…") }
            "lore_extracting" -> _ui.update { it.copy(nota = "Il Regista cerca che cosa ricordare…") }
            "lore_auto_saved" -> {
                di("Nuovo ricordo: ${e.loreEventTitle?.ifBlank { null } ?: "annotato"}.")
                rileggi(id)
            }
            "ready", "error" -> {
                _ui.update { it.copy(nota = null) }
                if (ui.value.viva == null && ui.value.attesa == null) rileggi(id)
            }
        }
    }

    // ---------------------------------------------------------------- storie

    private fun scheda(s: Story) = s.copy(messages = s.messages.takeLast(1), messageCount = s.turni)

    private fun tieni(s: Story) = _ui.update { u ->
        u.copy(
            storia = if (u.storia == null || u.storia.id == s.id) s else u.storia,
            storie = if (u.storie.any { it.id == s.id }) u.storie.map { if (it.id == s.id) scheda(s) else it } else listOf(scheda(s)) + u.storie
        )
    }

    private fun rileggi(id: String) = chiedi { pc, t -> tieni(api.getStory(pc, t, id)) }

    private fun rileggiElenco() = chiedi { pc, t ->
        val l = api.listStories(pc, t)
        _ui.update { u ->
            val sparita = u.storia != null && l.none { it.id == u.storia.id }
            u.copy(storie = l, storia = if (sparita) null else u.storia, vista = if (sparita && u.vista == Vista.SCENA) Vista.LIBRERIA else u.vista)
        }
    }

    fun vai(v: Vista) = _ui.update { it.copy(vista = v) }

    private var ultimoTocco = 0

    fun apri(id: String) {
        val mio = ++ultimoTocco
        if (ui.value.storia?.id == id) {
            vai(Vista.SCENA)
            return
        }
        chiedi { pc, t ->
            val s = api.getStory(pc, t, id)
            if (mio != ultimoTocco) return@chiedi
            _ui.update { it.copy(storia = s, viva = null, attesa = null, nota = null, vista = Vista.SCENA) }
            consegnaInAttesa()
        }
    }

    fun creaStoria(io: String?, luogo: String?, compagnia: List<String>, titolo: String) = chiedi { pc, t ->
        val s = api.createStory(pc, t, StoryCreateInput(titolo.trim().ifEmpty { "Una nuova storia" }, luogo, io, compagnia))
        _ui.update { it.copy(storie = listOf(scheda(s)) + it.storie.filterNot { x -> x.id == s.id }, storia = s, viva = null, attesa = null, vista = Vista.SCENA) }
    }

    fun eliminaStoria(s: Story) {
        if (ui.value.storia?.id == s.id) _ui.update { it.copy(vista = Vista.LIBRERIA) }
        cancella(s.id, "Storia eliminata: ${s.title}.") {
            val x = ui.value.sessione ?: return@cancella
            api.deleteStory(x.endpoint, x.sessionToken, s.id)
            penne.remove(s.id)
            accoda { l -> l.filterNot { it.storia == s.id } }
            _ui.update { it.copy(storie = it.storie.filterNot { y -> y.id == s.id }, storia = it.storia?.takeIf { y -> y.id != s.id }) }
        }
    }

    /** Sparisce subito, ma si cancella davvero solo quando l'avviso con «Annulla» se ne va. */
    private fun cancella(id: String, testo: String, azione: suspend () -> Unit) {
        _ui.update { it.copy(nascosti = it.nascosti + id) }
        val job = viewModelScope.launch {
            delay(9000)
            daCancellare.remove(id)
            esegui(id, azione)
        }
        daCancellare[id] = job to azione
        di(testo) {
            daCancellare.remove(id)?.first?.cancel()
            _ui.update { it.copy(nascosti = it.nascosti - id) }
        }
    }

    private suspend fun esegui(id: String, azione: suspend () -> Unit) {
        try {
            azione()
        } catch (e: Exception) {
            guaio(e)
        } finally {
            _ui.update { it.copy(nascosti = it.nascosti - id) }
        }
    }

    fun concludiCancellazioni() {
        val tutte = daCancellare.toMap()
        daCancellare.clear()
        tutte.forEach { (id, x) ->
            x.first.cancel()
            viewModelScope.launch { esegui(id, x.second) }
        }
    }

    // ---------------------------------------------------------------- motori

    val simula: Boolean? get() = if (ui.value.prova) true else null

    fun prova(si: Boolean) = _ui.update { it.copy(prova = si) }

    private fun motori(info: DualAiInfo, acceso: Boolean) {
        val prima = ui.value
        _ui.update {
            it.copy(
                motori = info, registaAcceso = acceso,
                avvioChiesto = it.avvioChiesto && !guasto(info.actorStatus) && !guasto(info.directorStatus)
            )
        }
        val ora = ui.value
        if (ora.pronti) {
            _ui.update { it.copy(avvioChiesto = false) }
            if (!prima.pronti) consegnaInAttesa()
        } else if (prima.avvioChiesto && !ora.avvioChiesto) {
            val (stato, motivo) = if (guasto(info.actorStatus)) info.actorStatus to info.actorStatusMessage else info.directorStatus to info.directorStatusMessage
            di(when {
                stato.startsWith("missing") -> "Sul PC manca un modello o il suo motore. Sistemalo in Quinte, poi riprova."
                motivo.isNotBlank() -> motivo
                else -> "Un motore non è partito. Controlla le Quinte sul PC."
            })
        }
    }

    fun alzaSipario() {
        if (ui.value.siSvegliano) return
        _ui.update { it.copy(avvioChiesto = true) }
        chiedi { pc, t ->
            try {
                val r = api.startAi(pc, t, "both")
                motori(r.dualAi.let { if (r.started && it.actorStatus == "standby") it.copy(actorStatus = "starting") else it }, r.directorEnabled)
                if (!r.started && !ui.value.pronti && r.message.isNotBlank()) {
                    _ui.update { it.copy(avvioChiesto = false) }
                    di(r.message)
                }
            } catch (e: LanApiException) {
                _ui.update { it.copy(avvioChiesto = false) }
                throw e
            }
        }
        controllo?.cancel()
        controllo = viewModelScope.launch {
            var fermi = 0
            repeat(90) {
                delay(2000)
                val s = ui.value.sessione ?: return@launch
                if (!ui.value.siSvegliano) return@launch
                runCatching { api.getAiStatus(s.endpoint, s.sessionToken) }.onSuccess { motori(it.dualAi, it.directorEnabled) }
                val m = ui.value.motori
                fermi = if (m.actorStatus == "starting" || m.directorStatus == "starting") 0 else fermi + 1
                if (fermi >= 4 && ui.value.siSvegliano) {
                    _ui.update { it.copy(avvioChiesto = false) }
                    di("I motori non sono partiti. Sul PC apri Quinte e controlla i modelli.")
                    return@launch
                }
            }
            _ui.update { it.copy(avvioChiesto = false) }
        }
    }

    // ---------------------------------------------------------------- scena

    fun penna(id: String): Penna = penne[id] ?: Penna()

    fun penna(id: String, f: (Penna) -> Penna) {
        penne[id] = f(penna(id))
    }

    /** Avvia un turno dell'AI. Se il PC lo rifiuta o non risponde, la scena torna libera e l'errore prosegue. */
    private suspend fun avvia(frase: String, f: suspend (LanEndpoint, String) -> ChatStartResult) {
        val s = ui.value.sessione ?: return
        if (ui.value.occupata) throw LanApiException(409, "STORY_BUSY", "La scena è già occupata: aspetta che finisca.")
        _ui.update { it.copy(attesa = frase) }
        try {
            val r = f(s.endpoint, s.sessionToken)
            r.story?.let { tieni(it) }
            if (r.simulated) {
                tieni(api.getStory(s.endpoint, s.sessionToken, r.storyId))
                _ui.update { it.copy(attesa = null, viva = null) }
            }
        } catch (e: Exception) {
            _ui.update { it.copy(attesa = null, viva = null) }
            throw e
        }
    }

    private fun turno(frase: String, f: suspend (LanEndpoint, String, Story) -> ChatStartResult) {
        val u = ui.value
        val s = u.storia ?: return
        when {
            u.rete != Rete.OK -> di("Serve il PC: appena torna potrai farlo.")
            !u.pronti -> di("Prima alza il sipario.")
            u.occupata -> Unit
            else -> viewModelScope.launch {
                try {
                    avvia(frase) { pc, t -> f(pc, t, s) }
                } catch (e: Exception) {
                    guaio(e)
                }
            }
        }
    }

    private fun mira(s: Story): String? = penna(s.id).mira?.takeIf { it in s.activeCharacterIds }

    fun invia() {
        val u = ui.value
        val s = u.storia ?: return
        val p = penna(s.id)
        if (p.vuota || u.occupata) return
        if (s.activeCharacterIds.isEmpty()) {
            di("Fai entrare almeno un personaggio dal taccuino.")
            return
        }
        if (u.inAttesaPer(s.id) != null) {
            di("C'è già un messaggio in attesa del PC.")
            return
        }
        val m = InAttesa(s.id, p.componi(), mira(s), s.messages.lastOrNull()?.id)
        penna(s.id) { Penna(modo = it.modo, mira = it.mira) }
        if (u.rete != Rete.OK) {
            accoda { it + m }
            return
        }
        viewModelScope.launch {
            try {
                manda(m, s)
            } catch (e: LanApiException) {
                if (e.errorCode == LanApiClient.OFFLINE) {
                    accoda { it + m }
                    caduto(e.message)
                } else {
                    penna(s.id) { ora -> if (ora.vuota) p else ora.copy(pezzi = p.tutti() + ora.pezzi) }
                    guaio(e)
                }
            }
        }
    }

    private suspend fun manda(m: InAttesa, s: Story) = avvia("La scena si prepara…") { pc, t ->
        api.sendMessage(pc, t, m.storia, SendMessageInput(m.testo, s.userPersonaId, m.mira, simula))
    }

    private fun accoda(f: (List<InAttesa>) -> List<InAttesa>) {
        _ui.update { it.copy(inAttesa = f(it.inAttesa)) }
        val l = ui.value.inAttesa
        store.saveQueue(if (l.isEmpty()) null else json.encodeToString(l))
    }

    /**
     * Consegna quello che è rimasto in attesa, un messaggio alla volta. Prima rilegge la storia:
     * se il messaggio era già arrivato non lo ripete, se la storia è andata avanti non lo manda da solo.
     */
    private fun consegnaInAttesa() {
        if (consegna?.isActive == true) return
        consegna = viewModelScope.launch {
            val s = ui.value.sessione ?: return@launch
            for (m in ui.value.inAttesa.filterNot { it.ferma }) {
                if (ui.value.rete != Rete.OK || !ui.value.pronti || ui.value.occupata) return@launch
                try {
                    val storia = api.getStory(s.endpoint, s.sessionToken, m.storia)
                    val dopo = storia.messages.drop(storia.messages.indexOfFirst { it.id == m.dopo } + 1)
                    when {
                        dopo.any { it.role == "user" && it.testo.trim() == m.testo.trim() } -> {
                            accoda { it - m }
                            if (ui.value.storia?.id == storia.id) tieni(storia)
                        }
                        dopo.isNotEmpty() -> accoda { l -> l.map { if (it == m) m.copy(ferma = true) else it } }
                        ui.value.storia?.id == m.storia -> {
                            tieni(storia)
                            accoda { it - m }
                            try {
                                manda(m, storia)
                                di("Il PC è tornato: messaggio consegnato.")
                            } catch (e: Exception) {
                                if (ui.value.sessione != null) accoda { it + m.copy(ferma = e is LanApiException && e.errorCode != LanApiClient.OFFLINE) }
                                throw e
                            }
                            return@launch
                        }
                    }
                } catch (e: LanApiException) {
                    if (e.httpCode == 404) accoda { it - m } else guaio(e)
                }
            }
        }
    }

    fun mandaInAttesa(m: InAttesa) {
        accoda { l -> l.map { if (it == m) m.copy(ferma = false, dopo = ui.value.storia?.messages?.lastOrNull()?.id) else it } }
        consegnaInAttesa()
    }

    fun riprendiInAttesa(m: InAttesa) {
        accoda { it - m }
        penna(m.storia) { it.riprendi(m.testo) }
    }

    fun apre() = turno("Si alza il sipario…") { pc, t, s -> api.startStoryWithAi(pc, t, s.id, mira(s) ?: s.activeCharacterIds.firstOrNull(), simula) }

    fun colpoDiScena() = turno("Il Regista prepara un colpo di scena…") { pc, t, s -> api.triggerLoreEvent(pc, t, s.id, mira(s), simula) }

    fun riscrivi(id: String) = turno("Riscrive la battuta…") { pc, t, s -> api.regenerateVariant(pc, t, s.id, id, simula) }

    fun continua() = turno("Riprende da qui…") { pc, t, s -> api.continueStory(pc, t, s.id, mira(s), simula) }

    fun ferma() = chiedi { pc, t ->
        val s = ui.value.storia ?: return@chiedi
        if (ui.value.viva == null) _ui.update { it.copy(attesa = "Interrompo…") }
        api.stopGeneration(pc, t, s.id)
        delay(1500)
        if (ui.value.viva == null && ui.value.attesa == "Interrompo…") fine(s.id)
    }

    fun versione(id: String, indice: Int) = sullaStoria { pc, t, s -> api.setMessageVariant(pc, t, s.id, id, indice) }

    fun modifica(id: String, testo: String) = sullaStoria { pc, t, s -> api.editMessage(pc, t, s.id, id, testo.trim()) }

    /** Una modifica alla storia aperta, che poi viene riletta dal PC. */
    private fun sullaStoria(f: suspend (LanEndpoint, String, Story) -> Unit) {
        if (ui.value.rete != Rete.OK) {
            di("Serve il PC: appena torna potrai farlo.")
            return
        }
        chiedi { pc, t ->
            val s = ui.value.storia ?: return@chiedi
            f(pc, t, s)
            tieni(api.getStory(pc, t, s.id))
        }
    }

    fun tornaQui(id: String) = sullaStoria { pc, t, s ->
        val r = api.rewindStory(pc, t, s.id, id)
        val turni = if (r.removedMessages == 1) "1 turno" else "${r.removedMessages} turni"
        val ricordi = when (r.removedMemories) { 0 -> ""; 1 -> " e 1 ricordo"; else -> " e ${r.removedMemories} ricordi" }
        di("Tolti $turni$ricordi.") {
            chiedi { pc2, t2 ->
                tieni(api.undoRewind(pc2, t2, s.id))
                di("Tutto è tornato com'era.")
            }
        }
    }

    fun annota(id: String) {
        val u = ui.value
        val s = u.storia ?: return
        if (u.rete != Rete.OK || u.occupata) return
        _ui.update { it.copy(attesa = "Il Regista prende nota…") }
        viewModelScope.launch {
            val x = u.sessione ?: return@launch
            try {
                val v = api.extractLorebookFromMessage(x.endpoint, x.sessionToken, s.id, id, simula)
                tieni(api.getStory(x.endpoint, x.sessionToken, s.id))
                di("Annotato nel taccuino: ${v.title}.")
            } catch (e: Exception) {
                guaio(e)
            } finally {
                _ui.update { it.copy(attesa = null) }
            }
        }
    }

    // ---------------------------------------------------------------- taccuino

    fun regola(p: StorySettingsPatch) = sullaStoria { pc, t, s -> api.updateStorySettings(pc, t, s.id, p) }

    fun entraEsce(id: String) {
        val s = ui.value.storia ?: return
        val dentro = id in s.activeCharacterIds
        if (dentro && s.activeCharacterIds.size == 1) {
            di("In scena deve restare almeno un personaggio.")
            return
        }
        if (penna(s.id).mira == id) penna(s.id) { it.copy(mira = null) }
        regola(StorySettingsPatch(activeCharacterIds = if (dentro) s.activeCharacterIds - id else s.activeCharacterIds + id))
    }

    fun appunti(riassunto: String, situazione: String, bloccati: Boolean) = sullaStoria { pc, t, s ->
        api.updateMemory(pc, t, s.id, MemoryUpdateInput(riassunto.trim(), situazione.trim(), bloccati))
    }

    fun riscriviAppunti() {
        if (!ui.value.libera) return
        _ui.update { it.copy(attesa = "Il Regista rilegge la storia…") }
        chiedi { pc, t ->
            try {
                val s = ui.value.storia ?: return@chiedi
                api.regenerateMemory(pc, t, s.id, simula)
                tieni(api.getStory(pc, t, s.id))
                di("Appunti riscritti.")
            } finally {
                _ui.update { it.copy(attesa = null) }
            }
        }
    }

    fun salvaRicordo(e: LorebookEntry?, dati: LorebookInput) = sullaStoria { pc, t, s ->
        if (e == null) api.createLorebookEntry(pc, t, s.id, dati) else api.updateLorebookEntry(pc, t, s.id, e.id, dati)
    }

    fun accendiRicordo(e: LorebookEntry) =
        salvaRicordo(e, LorebookInput(e.title, e.keywords, e.content, !e.enabled, e.alwaysActive))

    fun dimentica(e: LorebookEntry) {
        val s = ui.value.storia ?: return
        cancella(e.id, "Ricordo tolto: ${e.title}.") {
            val x = ui.value.sessione ?: return@cancella
            api.deleteLorebookEntry(x.endpoint, x.sessionToken, s.id, e.id)
            val fresca = api.getStory(x.endpoint, x.sessionToken, s.id)
            if (ui.value.storia?.id == s.id) tieni(fresca)
        }
    }

    // ---------------------------------------------------------------- preferenze

    fun lettura(f: (ReaderVisualPrefs) -> ReaderVisualPrefs) {
        val n = f(ui.value.lettura)
        store.saveReaderPrefs(n)
        _ui.update { it.copy(lettura = n) }
    }

    fun siparioAutomatico(si: Boolean) {
        store.autoCurtain = si
        _ui.update { it.copy(siparioAutomatico = si) }
    }

    fun nienteSchermate(si: Boolean) {
        store.blockScreenshots = si
        _ui.update { it.copy(nienteSchermate = si) }
    }
}
