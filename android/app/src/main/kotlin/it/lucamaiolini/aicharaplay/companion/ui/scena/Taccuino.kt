package it.lucamaiolini.aicharaplay.companion.ui.scena

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.CompanionViewModel
import it.lucamaiolini.aicharaplay.companion.Rete
import it.lucamaiolini.aicharaplay.companion.Stato
import it.lucamaiolini.aicharaplay.companion.network.LorebookEntry
import it.lucamaiolini.aicharaplay.companion.network.LorebookInput
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.network.StorySettingsPatch
import it.lucamaiolini.aicharaplay.companion.ui.comune.Cammeo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Campo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Contorno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Foglio
import it.lucamaiolini.aicharaplay.companion.ui.comune.FoglioTesto
import it.lucamaiolini.aicharaplay.companion.ui.comune.Fondale
import it.lucamaiolini.aicharaplay.companion.ui.comune.Legame
import it.lucamaiolini.aicharaplay.companion.ui.comune.Leva
import it.lucamaiolini.aicharaplay.companion.ui.comune.Nota
import it.lucamaiolini.aicharaplay.companion.ui.comune.Pieno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Scelta
import it.lucamaiolini.aicharaplay.companion.ui.comune.Titolo
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo
import it.lucamaiolini.aicharaplay.companion.ui.theme.Atmosfera
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte

private enum class Pagina(val nome: String) { SCENA("In scena"), RICORDI("Ricordi"), TONO("Tono") }

/** Il taccuino di regia: chi è in scena, che cosa ricordare, con che tono raccontare. */
@Composable
fun Taccuino(u: Stato, vm: CompanionViewModel, s: Story, chiudi: () -> Unit) {
    val t = LocalTinte.current
    var pagina by rememberSaveable { mutableStateOf(Pagina.SCENA) }
    var correggi by rememberSaveable { mutableStateOf(false) }
    var scelto by rememberSaveable { mutableStateOf<String?>(null) }
    val ricordo = s.lorebook.firstOrNull { it.id == scelto }
    var nuovo by rememberSaveable { mutableStateOf(false) }
    val attivo = u.rete == Rete.OK

    Foglio(chiudi, scuro = true, avviso = u.avviso, togli = vm::togliAvviso) {
        Row(Modifier.fillMaxWidth()) {
            Pagina.entries.forEach { p ->
                val si = p == pagina
                Column(
                    Modifier.weight(1f).selectable(si, role = Role.Tab) { pagina = p }.heightIn(min = 48.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(p.nome, Modifier.padding(top = 12.dp, bottom = 9.dp).alpha(if (si) 1f else .72f), style = titolo(17.sp))
                    Box(Modifier.fillMaxWidth().height(3.dp).background(if (si) t.luce else Color.Transparent))
                }
            }
        }
        HorizontalDivider(color = Color(0x22FFFFFF))
        if (!attivo) Nota("Il PC non risponde: per ora si può solo leggere.", Modifier.padding(top = 12.dp))
        when (pagina) {
            Pagina.SCENA -> InScena(u, vm, s, attivo, chiudi) { correggi = true }
            Pagina.RICORDI -> Ricordi(u, vm, s, attivo, { correggi = true }, { scelto = it.id }) { nuovo = true }
            Pagina.TONO -> Tono(vm, s, attivo)
        }
    }
    if (correggi) FoglioAppunti(vm, s) { correggi = false }
    if (nuovo || ricordo != null) FoglioRicordo(vm, ricordo) { nuovo = false; scelto = null }
}

@Composable
private fun Capo(testo: String) = Titolo(testo, 18.sp, Modifier.padding(top = 22.dp, bottom = 8.dp))

@Composable
private fun Persona(seme: String, colore: String, nome: String, nota: String, stato: String?, dentro: Boolean = true, tocca: (() -> Unit)? = null) = Row(
    Modifier.fillMaxWidth()
        .then(if (tocca == null) Modifier else Modifier.toggleable(dentro, role = Role.Checkbox) { tocca() })
        .heightIn(min = 62.dp).padding(vertical = 8.dp).alpha(if (dentro) 1f else .66f),
    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)
) {
    Cammeo(seme, colore, 46.dp)
    Column(Modifier.weight(1f)) {
        Text(nome, style = titolo(17.sp))
        if (nota.isNotBlank()) Text(nota, fontSize = 13.sp, lineHeight = 17.sp)
    }
    if (stato != null) Text(stato, fontSize = 14.sp)
}

@Composable
private fun InScena(u: Stato, vm: CompanionViewModel, s: Story, attivo: Boolean, chiudi: () -> Unit, correggi: () -> Unit) {
    var interpreti by rememberSaveable { mutableStateOf(false) }
    Capo("Chi c'è")
    u.identita.firstOrNull { it.id == s.userPersonaId }?.let { Persona(it.id, it.avatarAccent, it.name, "Sei tu. Nessuno parla al tuo posto.", null) }
    if (u.identita.size > 1) Legame("Interpreta qualcun altro", attivo = attivo, colore = LocalTinte.current.chiaro) { interpreti = !interpreti }
    if (interpreti) u.identita.filter { it.id != s.userPersonaId }.forEach {
        Persona(it.id, it.avatarAccent, it.name, it.roleSummary, "Interpreta", false) {
            interpreti = false
            vm.regola(StorySettingsPatch(userPersonaId = it.id))
        }
    }
    u.personaggi.forEach { c ->
        val dentro = c.id in s.activeCharacterIds
        Persona(c.id, c.avatarAccent, c.name, c.subtitle, if (dentro) "In scena" else "Fai entrare", dentro) { vm.entraEsce(c.id) }
    }
    Capo("In questo momento")
    Text(s.memory.directorNotes.ifBlank { "Il Regista non ha ancora preso appunti." }, style = titolo(17.sp, corsivo = false).copy(fontWeight = null, lineHeight = 25.sp))
    Nota(
        if (s.memory.lockedByUser) "Bloccata da te: il Regista la legge, ma non la cambia." else "La aggiorna il Regista a ogni turno, per evitare che qualcuno attraversi una porta chiusa.",
        Modifier.padding(top = 8.dp, bottom = 14.dp)
    )
    Contorno("Correggi la situazione", Modifier.fillMaxWidth(), attivo, azione = correggi)
    val ricordi = s.lorebook.any { it.enabled && it.id !in u.nascosti }
    Contorno("Colpo di scena", Modifier.fillMaxWidth().padding(top = 10.dp), u.libera && s.messages.isNotEmpty() && ricordi) {
        chiudi()
        vm.colpoDiScena()
    }
    if (!ricordi) Nota("Per un colpo di scena serve almeno un ricordo da cui partire.", Modifier.padding(top = 8.dp))
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Ricordi(u: Stato, vm: CompanionViewModel, s: Story, attivo: Boolean, correggi: () -> Unit, apri: (LorebookEntry) -> Unit, nuovo: () -> Unit) {
    val prosa = titolo(17.sp).copy(fontWeight = null, lineHeight = 25.sp)
    var sicuro by remember { mutableStateOf(false) }
    Capo("La storia fin qui")
    Text(s.memory.summary.ifBlank { "Ancora niente da riassumere." }, style = prosa)
    if (sicuro) {
        Nota(
            if (s.memory.lockedByUser) "Gli appunti sono bloccati da te. Riscrivendoli, quello che avevi scritto andrà perso." else "Il Regista rilegge gli ultimi scambi e riscrive da capo riassunto e situazione.",
            Modifier.padding(top = 12.dp)
        )
        FlowRow(Modifier.padding(top = 10.dp), Arrangement.spacedBy(10.dp)) {
            Contorno("Annulla") { sicuro = false }
            Contorno("Riscrivi", attivo = u.libera) { sicuro = false; vm.riscriviAppunti() }
        }
    } else FlowRow(Modifier.padding(top = 12.dp), Arrangement.spacedBy(10.dp)) {
        Contorno("Correggi", attivo = attivo, azione = correggi)
        Contorno("Riscrivi da capo", attivo = u.libera) { sicuro = true }
    }
    if (u.attesa != null) Nota(u.attesa, Modifier.padding(top = 10.dp))
    Capo("Da non dimenticare")
    Nota("I ricordi nati durante la storia sono legati al loro turno: se torni indietro, spariscono con lui.")
    val voci = s.lorebook.filter { it.id !in u.nascosti }
    if (voci.isEmpty()) Text("Ancora nessun ricordo.", Modifier.padding(vertical = 14.dp), style = prosa)
    voci.forEach { e ->
        Column(Modifier.fillMaxWidth().padding(top = 12.dp)) {
            Column(Modifier.alpha(if (e.enabled) 1f else .55f)) {
                Text(e.title, style = titolo(17.sp))
                Text(e.content, style = prosa)
                if (e.alwaysActive) Nota("Sempre presente", colore = LocalTinte.current.luce)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                val c = LocalTinte.current.chiaro
                Legame(if (e.enabled) "Metti da parte" else "Riprendi", attivo = attivo, colore = c) { vm.accendiRicordo(e) }
                Legame("Correggi", attivo = attivo, colore = c) { apri(e) }
                Legame("Dimentica", attivo = attivo, colore = c) { vm.dimentica(e) }
            }
            HorizontalDivider(color = Color(0x22FFFFFF))
        }
    }
    Contorno("Aggiungi un ricordo", Modifier.fillMaxWidth().padding(top = 16.dp), attivo, azione = nuovo)
}

@Composable
private fun Tono(vm: CompanionViewModel, s: Story, attivo: Boolean) {
    val t = LocalTinte.current
    val r = s.settings
    var stile by rememberSaveable { mutableStateOf(false) }
    var nome by rememberSaveable { mutableStateOf(false) }
    Capo("Atmosfera")
    Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
        Atmosfera.entries.chunked(2).forEach { coppia ->
            Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                coppia.forEach { a ->
                    val si = Atmosfera.di(r.literaryStyle) == a
                    Box(
                        Modifier.weight(1f).height(76.dp).clip(RoundedCornerShape(10.dp))
                            .then(if (si) Modifier.border(3.dp, t.luce, RoundedCornerShape(10.dp)) else Modifier)
                            .selectable(si, attivo, Role.RadioButton) { vm.regola(StorySettingsPatch(literaryStyle = a.id)) }
                    ) {
                        Fondale(a, Modifier.fillMaxSize())
                        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Transparent, a.fondo))))
                        Text(a.nome, Modifier.align(Alignment.BottomStart).padding(10.dp, 7.dp), style = titolo(16.sp))
                        if (si) Box(Modifier.fillMaxSize().border(3.dp, t.luce, RoundedCornerShape(10.dp)))
                    }
                }
            }
        }
    }
    if (r.literaryStyle == Atmosfera.PERSONALE.id) {
        Nota(r.customStylePrompt.ifBlank { "Scrivi tu come va raccontata." }, Modifier.padding(top = 12.dp))
        Legame("Cambia le istruzioni", attivo = attivo, colore = t.chiaro) { stile = true }
    }
    Capo("Voce narrante")
    Scelta(listOf("third_person" to "Terza", "first_person" to "Prima"), r.pov, attivo = attivo) { vm.regola(StorySettingsPatch(pov = it)) }
    Capo("Risposte")
    Scelta(listOf("short" to "Brevi", "medium" to "Medie", "long" to "Lunghe"), r.responseLength, attivo = attivo) { vm.regola(StorySettingsPatch(responseLength = it)) }
    Capo("Fantasia")
    Scelta(listOf("precise" to "Fedele", "balanced" to "Misurata", "vivid" to "Vivida"), r.creativity, attivo = attivo) { vm.regola(StorySettingsPatch(creativity = it)) }
    Capo("Colpi di scena")
    Scelta(listOf("mai" to "Mai", "low" to "Di rado", "medium" to "A volte", "high" to "Spesso"), if (r.loreEventsEnabled) r.loreEventsFrequency else "mai", attivo = attivo) {
        vm.regola(if (it == "mai") StorySettingsPatch(loreEventsEnabled = false) else StorySettingsPatch(loreEventsEnabled = true, loreEventsFrequency = it))
    }
    Leva("Modalità esplicita", if (r.explicitMode) "Attiva solo per questa storia." else "Spenta: le scene intime restano fuori campo.", r.explicitMode, Modifier.padding(top = 18.dp), attivo) { vm.regola(StorySettingsPatch(explicitMode = it)) }
    Leva("Controllo prima di ogni risposta", "Il Regista verifica posizioni, porte e abiti. Più coerenza, qualche secondo in più.", r.preTurnDirector, attiva = attivo) { vm.regola(StorySettingsPatch(preTurnDirector = it)) }
    Leva("Il Regista annota da solo", "Segreti, oggetti e svolte finiscono tra i ricordi.", r.autoLoreArchive, attiva = attivo) { vm.regola(StorySettingsPatch(autoLoreArchive = it)) }
    Contorno("Cambia titolo", Modifier.fillMaxWidth().padding(top = 16.dp), attivo) { nome = true }
    if (stile) FoglioTesto("Come va raccontata", r.customStylePrompt, { stile = false }) { vm.regola(StorySettingsPatch(customStylePrompt = it.trim())) }
    if (nome) FoglioTesto("Il titolo della storia", s.title, { nome = false }) { vm.regola(StorySettingsPatch(title = it.trim())) }
}

@Composable
private fun Spunta(testo: String, si: Boolean, cambia: (Boolean) -> Unit) = Row(
    Modifier.fillMaxWidth().toggleable(si, role = Role.Checkbox, onValueChange = cambia).heightIn(min = 52.dp),
    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)
) {
    Checkbox(si, null)
    Text(testo, fontSize = 16.sp)
}

@Composable
private fun FoglioAppunti(vm: CompanionViewModel, s: Story, chiudi: () -> Unit) {
    var riassunto by rememberSaveable { mutableStateOf(s.memory.summary) }
    var situazione by rememberSaveable { mutableStateOf(s.memory.directorNotes) }
    var fermi by rememberSaveable { mutableStateOf(s.memory.lockedByUser) }
    Foglio(chiudi) {
        Titolo("Gli appunti del Regista", 24.sp)
        Campo(riassunto, { riassunto = it }, "La storia fin qui", Modifier.padding(top = 12.dp), righe = 5)
        Campo(situazione, { situazione = it }, "In questo momento: luoghi, porte, abiti", Modifier.padding(top = 12.dp), righe = 4)
        Spunta("Non farli più cambiare dal Regista", fermi) { fermi = it }
        Nota("Quando togli la spunta, il Regista riparte da quel momento.")
        Pieno("Salva", Modifier.fillMaxWidth().padding(top = 12.dp)) {
            vm.appunti(riassunto, situazione, fermi)
            chiudi()
        }
    }
}

@Composable
private fun FoglioRicordo(vm: CompanionViewModel, e: LorebookEntry?, chiudi: () -> Unit) {
    var nome by rememberSaveable { mutableStateOf(e?.title.orEmpty()) }
    var testo by rememberSaveable { mutableStateOf(e?.content.orEmpty()) }
    var parole by rememberSaveable { mutableStateOf(e?.keywords.orEmpty().joinToString(", ")) }
    var sempre by rememberSaveable { mutableStateOf(e?.alwaysActive ?: false) }
    Foglio(chiudi) {
        Titolo(if (e == null) "Un nuovo ricordo" else "Correggi il ricordo", 24.sp)
        Campo(nome, { nome = it }, "Un luogo, un oggetto, un segreto", Modifier.padding(top = 12.dp), esempio = "La chiave della serra")
        Campo(testo, { testo = it }, "Che cosa va ricordato", Modifier.padding(top = 12.dp), righe = 4)
        Campo(parole, { parole = it }, "Torna in mente quando si parla di", Modifier.padding(top = 12.dp), esempio = "serra, chiave, cancello")
        Spunta("Tienilo sempre presente", sempre) { sempre = it }
        Pieno("Salva", Modifier.fillMaxWidth().padding(top = 12.dp), nome.isNotBlank() && testo.isNotBlank()) {
            vm.salvaRicordo(e, LorebookInput(nome.trim(), parole.split(',').map { it.trim() }.filter { it.isNotEmpty() }, testo.trim(), e?.enabled ?: true, sempre))
            chiudi()
        }
    }
}
