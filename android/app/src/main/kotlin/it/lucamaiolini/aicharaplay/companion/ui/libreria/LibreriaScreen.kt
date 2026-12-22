package it.lucamaiolini.aicharaplay.companion.ui.libreria

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.toMutableStateList
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.CompanionViewModel
import it.lucamaiolini.aicharaplay.companion.Rete
import it.lucamaiolini.aicharaplay.companion.Stato
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.ui.comune.Campo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Chiaro
import it.lucamaiolini.aicharaplay.companion.ui.comune.Foglio
import it.lucamaiolini.aicharaplay.companion.ui.comune.Fondale
import it.lucamaiolini.aicharaplay.companion.ui.comune.Nota
import it.lucamaiolini.aicharaplay.companion.ui.comune.Pastiglia
import it.lucamaiolini.aicharaplay.companion.ui.comune.Pieno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Titolo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Voce
import it.lucamaiolini.aicharaplay.companion.ui.comune.elenca
import it.lucamaiolini.aicharaplay.companion.ui.comune.nomeCorto
import it.lucamaiolini.aicharaplay.companion.ui.comune.quanti
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo
import it.lucamaiolini.aicharaplay.companion.ui.scena.anteprima
import it.lucamaiolini.aicharaplay.companion.ui.scena.compagnia
import it.lucamaiolini.aicharaplay.companion.ui.theme.Atmosfera
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte

@Composable
fun LibreriaScreen(u: Stato, vm: CompanionViewModel, modifier: Modifier = Modifier) {
    val t = LocalTinte.current
    val storie = u.storie.filter { it.id !in u.nascosti }
    var nuova by rememberSaveable { mutableStateOf(false) }
    var cerca by rememberSaveable { mutableStateOf("") }
    val trovate = if (cerca.isBlank()) storie else storie.filter { it.title.contains(cerca.trim(), ignoreCase = true) }
    var scelta by remember { mutableStateOf<Story?>(null) }

    if (storie.isEmpty() && u.rete != Rete.OK) {
        Attesa(u, vm, modifier)
        return
    }
    LazyVerticalGrid(
        GridCells.Adaptive(150.dp), modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = 26.dp)
    ) {
        val tutta: androidx.compose.foundation.lazy.grid.LazyGridItemSpanScope.() -> GridItemSpan = { GridItemSpan(maxLineSpan) }
        item(span = tutta) { Copertina(storie.firstOrNull { it.id == u.storia?.id } ?: storie.firstOrNull(), { nuova = true }, vm::apri) }
        item(span = tutta) { Titolo("Le tue storie", 22.sp, Modifier.padding(start = 20.dp, top = 16.dp, bottom = 4.dp)) }
        if (storie.size > 6 || cerca.isNotEmpty()) item(span = tutta) {
            val c = t.chiaro
            OutlinedTextField(
                cerca, { cerca = it }, Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 8.dp),
                label = { Text("Cerca una storia") }, singleLine = true,
                supportingText = if (trovate.isEmpty()) ({ Text("Nessuna storia con questo titolo.") }) else null,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedTextColor = c, unfocusedTextColor = c, cursorColor = c, focusedBorderColor = c, unfocusedBorderColor = c.copy(alpha = .55f),
                    focusedLabelColor = c, unfocusedLabelColor = c, focusedSupportingTextColor = c, unfocusedSupportingTextColor = c
                )
            )
        }
        items(trovate, { it.id }) { s -> Libro(u, s, { vm.apri(s.id) }) { scelta = s } }
        item {
            Box(
                Modifier.padding(10.dp).padding(horizontal = 6.dp).fillMaxWidth().aspectRatio(.75f).clip(RoundedCornerShape(7.dp))
                    .border(2.dp, t.chiaro.copy(alpha = .45f), RoundedCornerShape(7.dp))
                    .clickable(u.rete == Rete.OK, role = Role.Button) { nuova = true }.padding(14.dp),
                contentAlignment = Alignment.Center
            ) { Text("Comincia una nuova storia", style = titolo(18.sp), textAlign = TextAlign.Center) }
        }
    }
    if (nuova) NuovaStoria(u, vm) { nuova = false }
    scelta?.let { s ->
        Foglio({ scelta = null }) {
            Titolo(s.title, 22.sp, Modifier.padding(bottom = 8.dp))
            Voce("Apri") { scelta = null; vm.apri(s.id) }
            Voce("Elimina la storia", "Per qualche secondo si può annullare", u.rete == Rete.OK) { scelta = null; vm.eliminaStoria(s) }
        }
    }
}

@Composable
private fun Copertina(s: Story?, nuova: () -> Unit, apri: (String) -> Unit) {
    val t = LocalTinte.current
    Box(Modifier.fillMaxWidth().height(470.dp)) {
        Fondale(t.atmosfera, Modifier.fillMaxWidth().fillMaxHeight(.66f))
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(.36f to Color.Transparent, .52f to t.fondo.copy(alpha = .62f), .66f to t.fondo)))
        Column(Modifier.align(Alignment.BottomStart).padding(20.dp)) {
            if (s == null) {
                Titolo("La libreria è vuota", 34.sp)
                Text("Manca solo la prima parola.", Modifier.padding(top = 8.dp, bottom = 16.dp), style = titolo(17.sp, corsivo = true))
                Chiaro("Comincia una nuova storia", azione = nuova)
            } else {
                Titolo(s.title, 34.sp)
                Text(
                    when {
                        s.settings.explicitMode -> "Il testo resta chiuso finché non la riprendi."
                        s.messages.isEmpty() -> "Manca solo la prima parola."
                        else -> anteprima(s.messages.last().testo)
                    },
                    Modifier.padding(top = 8.dp, bottom = 16.dp), style = titolo(17.sp, corsivo = true), maxLines = 4, overflow = TextOverflow.Ellipsis
                )
                Chiaro("Riprendi la storia") { apri(s.id) }
            }
        }
    }
}

@Composable
private fun Libro(u: Stato, s: Story, apri: () -> Unit, opzioni: () -> Unit) {
    val a = Atmosfera.di(s.settings.literaryStyle)
    val forma = RoundedCornerShape(topStart = 2.dp, bottomStart = 2.dp, topEnd = 7.dp, bottomEnd = 7.dp)
    Column(Modifier.padding(10.dp).padding(horizontal = 6.dp).clip(forma).combinedClickable(onClickLabel = "Apri la storia", onLongClickLabel = "Altre opzioni", onLongClick = opzioni, onClick = apri)) {
        Box(Modifier.fillMaxWidth().aspectRatio(.75f).clip(forma).background(a.stanza)) {
            Fondale(a, Modifier.align(Alignment.BottomCenter).fillMaxWidth().fillMaxHeight(.6f))
            Text(s.title, Modifier.padding(start = 18.dp, top = 14.dp, end = 10.dp), style = titolo(18.sp), maxLines = 4, overflow = TextOverflow.Ellipsis)
            Box(Modifier.fillMaxHeight().width(8.dp).background(Color(0x33000000)))
        }
        val con = elenca(compagnia(u, s).map { nomeCorto(it.name) })
        Text(quanti(s.turni, "turno", "turni") + if (con.isEmpty()) "" else ", con $con", Modifier.padding(top = 8.dp, bottom = 4.dp), fontSize = 13.sp, lineHeight = 18.sp)
    }
}

/** Il PC è collegato ma non risponde, e non c'è ancora nulla da leggere. */
@Composable
private fun Attesa(u: Stato, vm: CompanionViewModel, modifier: Modifier) = Column(
    modifier.fillMaxSize().statusBarsPadding().padding(28.dp),
    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally
) {
    if (u.rete == Rete.CERCO) {
        CircularProgressIndicator(color = LocalTinte.current.luce)
        Text("Cerco il tuo PC…", Modifier.padding(top = 20.dp), style = titolo(22.sp))
    } else {
        Text("Il PC non risponde", style = titolo(28.sp), textAlign = TextAlign.Center)
        Text(u.problema ?: "Controlla che sia acceso e sulla stessa rete Wi-Fi.", Modifier.padding(top = 10.dp, bottom = 22.dp), textAlign = TextAlign.Center, lineHeight = 22.sp)
        Chiaro("Riprova adesso", azione = vm::riprovaOra)
        Nota("Intanto continuo a provare da solo.", Modifier.padding(top = 14.dp))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NuovaStoria(u: Stato, vm: CompanionViewModel, chiudi: () -> Unit) {
    val t = LocalTinte.current
    var io by rememberSaveable { mutableStateOf((u.identita.firstOrNull { it.isDefault } ?: u.identita.firstOrNull())?.id) }
    var luogo by rememberSaveable { mutableStateOf(u.luoghi.firstOrNull()?.id) }
    val con = rememberSaveable(saver = listSaver({ it.toList() }, { it.toMutableStateList() })) { mutableStateListOf<String>().apply { u.personaggi.firstOrNull()?.let { add(it.id) } } }
    var nome by rememberSaveable { mutableStateOf("") }
    @Composable
    fun Domanda(testo: String) = Text(testo, Modifier.padding(top = 18.dp, bottom = 8.dp), color = t.tenue, fontSize = 15.sp)
    Foglio(chiudi) {
        Titolo("Una nuova storia", 24.sp)
        if (u.identita.isNotEmpty()) {
            Domanda("Io sarò")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                u.identita.forEach { p -> Pastiglia(p.name, io == p.id) { io = p.id } }
            }
        }
        Domanda("Nel luogo chiamato")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            u.luoghi.forEach { l -> Pastiglia(l.title, luogo == l.id) { luogo = l.id } }
            Pastiglia("Scena libera", luogo == null) { luogo = null }
        }
        Domanda("Insieme a")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            u.personaggi.forEach { c -> Pastiglia(c.name, c.id in con) { if (!con.remove(c.id)) con.add(c.id) } }
        }
        if (u.personaggi.isEmpty()) Nota("Prima serve almeno un personaggio: si crea dal PC, in Libreria.", colore = t.tenue)
        Campo(nome, { nome = it }, "Titolo, se ne hai già uno", Modifier.padding(top = 18.dp))
        Pieno("Entra in scena", Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(top = 18.dp), con.isNotEmpty()) {
            vm.creaStoria(io, luogo, con.toList(), nome.ifBlank { u.luoghi.firstOrNull { it.id == luogo }?.title.orEmpty() })
            chiudi()
        }
    }
}
