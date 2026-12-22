package it.lucamaiolini.aicharaplay.companion.ui.scena

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.text.style.Hyphens
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.TextUnit
import it.lucamaiolini.aicharaplay.companion.Virgolette
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.CompanionViewModel
import it.lucamaiolini.aicharaplay.companion.InAttesa
import it.lucamaiolini.aicharaplay.companion.Modo
import it.lucamaiolini.aicharaplay.companion.Penna
import it.lucamaiolini.aicharaplay.companion.Rete
import it.lucamaiolini.aicharaplay.companion.Stato
import it.lucamaiolini.aicharaplay.companion.Vista
import it.lucamaiolini.aicharaplay.companion.network.Character
import it.lucamaiolini.aicharaplay.companion.network.Message
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.ui.comune.Cammeo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Foglio
import it.lucamaiolini.aicharaplay.companion.ui.comune.FoglioTesto
import it.lucamaiolini.aicharaplay.companion.ui.comune.Fondale
import it.lucamaiolini.aicharaplay.companion.ui.comune.Legame
import it.lucamaiolini.aicharaplay.companion.ui.comune.Nota
import it.lucamaiolini.aicharaplay.companion.ui.comune.Pieno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Segni
import it.lucamaiolini.aicharaplay.companion.ui.comune.Titolo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Tondo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Voce
import it.lucamaiolini.aicharaplay.companion.ui.comune.nomeCorto
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalLettura
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte

fun compagnia(u: Stato, s: Story): List<Character> = s.activeCharacterIds.mapNotNull { id -> u.personaggi.firstOrNull { it.id == id } }

/** I turni da mostrare: quelli salvati, con la risposta in arrivo al suo posto. */
private fun turni(u: Stato, s: Story): List<Message> {
    val v = u.viva ?: return s.messages
    if (s.messages.any { it.id == v.id }) return s.messages
    val c = u.personaggi.firstOrNull { it.id == v.personaggio }
    return s.messages + Message(v.id, "assistant", v.personaggio, v.nome, avatarAccent = c?.avatarAccent ?: "#A39A8C", variants = listOf(""))
}

private sealed interface Aperto {
    data class Menu(val id: String) : Aperto
    data class Modifica(val id: String) : Aperto
    data object Taccuino : Aperto
    data object Risponde : Aperto

    companion object {
        val Salva = Saver<Aperto?, String>(
            { a -> when (a) { null -> ""; Taccuino -> "t"; Risponde -> "r"; is Menu -> "m" + a.id; is Modifica -> "e" + a.id } },
            { x -> when (x.firstOrNull()) { 't' -> Taccuino; 'r' -> Risponde; 'm' -> Menu(x.drop(1)); 'e' -> Modifica(x.drop(1)); else -> null } }
        )
    }
}

@Composable
fun ScenaScreen(u: Stato, vm: CompanionViewModel, cala: () -> Unit) {
    val s = u.storia ?: return
    val t = LocalTinte.current
    val lista = rememberLazyListState()
    val righe = turni(u, s)
    var aperto by rememberSaveable(s.id, stateSaver = Aperto.Salva) { mutableStateOf(null) }

    val trascina by lista.interactionSource.collectIsDraggedAsState()
    var segue by rememberSaveable(s.id) { mutableStateOf(true) }
    var letti by rememberSaveable(s.id) { mutableIntStateOf(-1) }
    LaunchedEffect(trascina, lista.isScrollInProgress) {
        if (trascina) segue = false
        if (lista.layoutInfo.totalItemsCount > 0 && !lista.isScrollInProgress && !lista.canScrollForward) segue = true
    }
    LaunchedEffect(s.id, righe.size) {
        if (letti == righe.size) return@LaunchedEffect
        letti = righe.size
        if (segue || righe.lastOrNull()?.role == "user") {
            segue = true
            lista.scrollToItem(righe.size + 1)
            lista.scrollBy(100_000f)
        }
    }
    LaunchedEffect(u.viva?.testo, u.attesa, u.inAttesa) { if (segue) lista.scrollBy(100_000f) }

    CompositionLocalProvider(LocalContentColor provides t.inchiostro) { Column(Modifier.fillMaxSize().background(t.carta)) {
        Box(Modifier.weight(1f)) {
            LazyColumn(Modifier.fillMaxSize(), lista) {
                item("quadro") { Quadro(s.title, u.luoghi.firstOrNull { it.id == s.scenarioId }?.title ?: "Scena libera") }
                itemsIndexed(righe, { _, m -> m.id }) { i, m ->
                    Turno(u, vm, m, i == righe.lastIndex) { aperto = Aperto.Menu(m.id) }
                }
                item("coda") { Coda(u, vm, s, righe) }
            }
            Testata(s.title, remember { derivedStateOf { lista.firstVisibleItemIndex > 0 || lista.firstVisibleItemScrollOffset > 420 } }.value, vm, cala) { aperto = Aperto.Taccuino }
        }
        PennaInFondo(u, vm, s) { aperto = Aperto.Risponde }
    } }

    when (val a = aperto) {
        null -> Unit
        Aperto.Taccuino -> Taccuino(u, vm, s) { aperto = null }
        Aperto.Risponde -> ChiRisponde(u, vm, s) { aperto = null }
        is Aperto.Menu -> s.messages.firstOrNull { it.id == a.id }?.let { m ->
            MenuTurno(u, vm, m, m.id == s.messages.last().id, { aperto = Aperto.Modifica(m.id) }) { aperto = null }
        }
        is Aperto.Modifica -> s.messages.firstOrNull { it.id == a.id }?.let { m ->
            // Una bozza ritrovata dopo il sipario resta legata al suo turno.
            key(m.id) { FoglioTesto("Modifica il testo", m.testo, { aperto = null }, "*azione*, «battuta», ((pensiero che vedi solo tu))") { vm.modifica(m.id, it) } }
        }
    }
}

@Composable
private fun Testata(nome: String, piena: Boolean, vm: CompanionViewModel, cala: () -> Unit, taccuino: () -> Unit) {
    val t = LocalTinte.current
    val sfondo by animateColorAsState(if (piena) t.fondo else Color.Transparent, label = "testata")
    val tondo = Modifier.background(t.fondo.copy(alpha = if (piena) 0f else .72f), CircleShape)
    CompositionLocalProvider(LocalContentColor provides t.chiaro) {
        Row(
            Modifier.fillMaxWidth().background(sfondo).statusBarsPadding().padding(6.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Tondo(Segni.Indietro, "Torna alla libreria", tondo) { vm.vai(Vista.LIBRERIA) }
            Text(if (piena) nome else "", Modifier.weight(1f), style = titolo(17.sp), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Tondo(Segni.Sipario, "Cala il sipario", tondo, cala)
            Tondo(Segni.Taccuino, "Apri il taccuino", tondo, taccuino)
        }
    }
}

@Composable
private fun Quadro(nome: String, luogo: String) {
    val t = LocalTinte.current
    Box(Modifier.fillMaxWidth().height(290.dp)) {
        Fondale(t.atmosfera, Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color.Transparent, .5f to t.fondo.copy(alpha = .5f), .85f to t.fondo)))
        Column(Modifier.align(Alignment.BottomStart).padding(start = 20.dp, end = 20.dp, bottom = 40.dp)) {
            CompositionLocalProvider(LocalContentColor provides t.chiaro) {
                Titolo(nome, 30.sp)
                if (luogo != nome) Text(luogo, style = titolo(16.sp, corsivo = true), modifier = Modifier.padding(top = 4.dp))
            }
        }
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(20.dp).background(t.carta, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp)))
    }
}

// ---------------------------------------------------------------- pagina

@Composable
fun Narrato(testo: String, vivo: Boolean, corpo: Int) {
    val t = LocalTinte.current
    val capoversi = remember(testo, vivo) { leggi(testo, vivo) }
    val stile = TextStyle(
        fontFamily = LocalLettura.current, fontSize = corpo.sp, lineHeight = (corpo * 1.6f).sp, color = t.inchiostro,
        hyphens = Hyphens.Auto, localeList = LocaleList("it"), lineBreak = if (vivo) LineBreak.Simple else LineBreak.Paragraph
    )
    Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
        capoversi.forEachIndexed { i, c ->
            when (c) {
                is Capoverso.Pensiero -> Column(
                    Modifier.fillMaxWidth().tratteggio(t.tenue).padding(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Text("Pensiero, lo vedi solo tu", fontSize = 13.sp, color = t.tenue)
                    Text(c.testo, style = stile.copy(fontStyle = FontStyle.Italic, fontSize = (corpo - 1).sp, color = t.tenue))
                }
                is Capoverso.Prosa -> Text(
                    buildAnnotatedString {
                        c.tratti.forEach { x ->
                            if (x.azione) withStyle(SpanStyle(fontStyle = FontStyle.Italic, color = t.inchiostro.copy(alpha = .78f))) { append(x.testo) } else append(x.testo)
                        }
                        if (vivo && i == capoversi.lastIndex) withStyle(SpanStyle(color = t.voce)) { append("▏") }
                    },
                    style = stile
                )
            }
        }
        if (vivo && capoversi.isEmpty()) Text("▏", style = stile.copy(color = t.voce))
    }
}

@Composable
private fun Turno(u: Stato, vm: CompanionViewModel, m: Message, ultimo: Boolean, menu: () -> Unit) {
    val t = LocalTinte.current
    val io = m.role == "user"
    val viva = u.viva?.takeIf { it.id == m.id }
    val nome = nomeCorto(m.speakerName)
    Column(
        Modifier.fillMaxWidth()
            .clickable(viva == null, "Apri le opzioni del turno di $nome", Role.Button, onClick = menu)
            .padding(horizontal = 20.dp, vertical = 12.dp)
    ) {
        if (m.eventTitle.isNotBlank()) Text(
            "Colpo di scena: ${m.eventTitle}", Modifier.fillMaxWidth().padding(bottom = 12.dp),
            style = titolo(16.sp, corsivo = true), color = t.voce, textAlign = TextAlign.Center
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp), modifier = Modifier.padding(bottom = 6.dp)) {
            Cammeo(m.speakerId, m.avatarAccent, 34.dp)
            Text(nome, style = titolo(15.sp), color = if (io) t.tenue else t.voce)
        }
        Narrato(viva?.testo ?: m.testo, viva != null, u.lettura.fontSizeSp)
        if (viva == null && !io && m.variants.size > 1) Row(verticalAlignment = Alignment.CenterVertically) {
            val a = m.activeVariant
            Freccia("‹", "Versione precedente", a > 0 && !u.occupata) { vm.versione(m.id, a - 1) }
            Text("${a + 1} di ${m.variants.size}", fontSize = 14.sp, color = t.tenue)
            Freccia("›", "Versione successiva", a < m.variants.lastIndex && !u.occupata) { vm.versione(m.id, a + 1) }
        }
        if (viva == null && m.interrupted && ultimo) Riga("Si è interrotto qui. Quello che c'era è rimasto.", "Fai continuare", u.libera, vm::continua)
    }
}

@Composable
private fun Freccia(segno: String, nome: String, attiva: Boolean, azione: () -> Unit) =
    IconButton(azione, Modifier.size(48.dp), attiva) { Text(segno, Modifier.semantics { contentDescription = nome }, fontSize = 24.sp) }

@Composable
private fun Riga(testo: String, azione: String, attiva: Boolean, f: () -> Unit) {
    Column(Modifier.padding(top = 6.dp)) {
        Nota(testo, colore = LocalTinte.current.tenue)
        Legame(azione, attivo = attiva, azione = f)
    }
}

/** Quello che sta dopo l'ultimo turno: chi comincia, messaggi in attesa, che cosa sta succedendo. */
@Composable
private fun Coda(u: Stato, vm: CompanionViewModel, s: Story, righe: List<Message>) {
    val t = LocalTinte.current
    val m = u.inAttesaPer(s.id)
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(top = 6.dp, bottom = 18.dp)) {
        if (righe.isEmpty() && m == null) {
            val primo = compagnia(u, s).firstOrNull()
            Titolo("La scena è pronta. Chi comincia?", 25.sp, Modifier.padding(top = 8.dp))
            Nota("Scrivi tu la prima azione" + (primo?.let { ", oppure lascia aprire ${nomeCorto(it.name)}." } ?: "."), Modifier.padding(top = 6.dp, bottom = 16.dp), t.tenue)
            if (primo != null) Pieno("Comincia ${nomeCorto(primo.name)}", attivo = u.libera, azione = vm::apre)
        } else if (righe.lastOrNull()?.role == "user" && !u.occupata && m == null) {
            Riga("Nessuno ha ancora risposto.", "Fai rispondere", u.libera, vm::continua)
        }
        if (m != null) {
            Narrato(m.testo, false, u.lettura.fontSizeSp)
            if (m.ferma) {
                Nota("Non è ancora partito: nel frattempo sul PC la storia è cambiata. Rileggi e decidi.", Modifier.padding(top = 8.dp), t.tenue)
                Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                    Legame("Manda adesso", attivo = u.libera) { vm.mandaInAttesa(m) }
                    Legame("Riprendi per correggere") { vm.riprendiInAttesa(m) }
                }
            } else {
                Riga("In attesa del PC. Partirà da solo appena torna.", "Riprendi per correggere", true) { vm.riprendiInAttesa(m) }
            }
        }
        Text(
            u.attesa ?: u.nota.orEmpty(), Modifier.heightIn(min = 28.dp).padding(top = 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
            style = titolo(16.sp, corsivo = true), color = t.tenue
        )
    }
}

// ---------------------------------------------------------------- penna

private fun Modifier.tratteggio(colore: Color) = drawBehind {
    drawRoundRect(
        colore.copy(alpha = .55f), cornerRadius = CornerRadius(10.dp.toPx()),
        style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(9f, 9f)))
    )
}

/** Lo stesso aspetto che il testo avrà in pagina: azioni in corsivo sfumato, pensieri in corsivo tenue. */
@Composable
private fun stileVeste(veste: Modo?, corpo: TextUnit, riga: TextUnit): TextStyle {
    val t = LocalTinte.current
    return TextStyle(
        fontFamily = FontFamily.Serif, fontSize = corpo, lineHeight = riga,
        fontStyle = if (veste == Modo.AGISCO || veste == Modo.PENSO) FontStyle.Italic else FontStyle.Normal,
        color = when (veste) { Modo.AGISCO -> t.inchiostro.copy(alpha = .78f); Modo.PENSO -> t.tenue; else -> t.inchiostro }
    )
}

private val VestiParlato = VisualTransformation { testo ->
    val v = Virgolette(testo.text)
    TransformedText(AnnotatedString(v.mostrato), object : OffsetMapping {
        override fun originalToTransformed(offset: Int) = v.verso(offset)
        override fun transformedToOriginal(offset: Int) = v.indietro(offset)
    })
}

@Composable
private fun PennaInFondo(u: Stato, vm: CompanionViewModel, s: Story, rispondi: () -> Unit) {
    val t = LocalTinte.current
    Column(Modifier.fillMaxWidth().background(t.carta).windowInsetsPadding(WindowInsets.ime.union(WindowInsets.navigationBars))) {
        HorizontalDivider(color = t.riga)
        Column(Modifier.padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 10.dp)) {
            CompositionLocalProvider(LocalContentColor provides t.inchiostro) {
                if (u.rete == Rete.OK && !u.pronti) SiparioChiuso(u, vm) else {
                    if (u.rete != Rete.OK) Avvertenza(
                        if (u.rete == Rete.CERCO) "Cerco il PC…" else "PC non raggiungibile",
                        "Puoi leggere e scrivere: invio tutto quando torna.", "Riprova", vm::riprovaOra
                    ) else if (u.prova) Avvertenza("Prova senza AI", "Le risposte sono finte.", "Torna alle AI vere") { vm.prova(false) }
                    Scrittura(u, vm, s, rispondi)
                }
            }
        }
    }
}

@Composable
private fun Avvertenza(nome: String, nota: String, azione: String, f: () -> Unit) = Row(
    Modifier.fillMaxWidth().padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically
) {
    Column(Modifier.weight(1f)) {
        Text(nome, style = titolo(17.sp))
        Nota(nota, colore = LocalTinte.current.tenue)
    }
    Legame(azione, azione = f)
}

@Composable
private fun SiparioChiuso(u: Stato, vm: CompanionViewModel) = Column(Modifier.padding(6.dp)) {
    Text(if (u.siSvegliano) "La compagnia si sta preparando" else "Il sipario è chiuso", style = titolo(18.sp))
    if (u.siSvegliano) {
        Nota("Puoi continuare a leggere. La prima volta può volerci un minuto.", Modifier.padding(top = 2.dp, bottom = 14.dp), LocalTinte.current.tenue)
        LinearProgressIndicator(Modifier.fillMaxWidth().padding(bottom = 8.dp))
    } else {
        Nota("Attore e Regista riposano sul tuo PC. Puoi svegliarli da qui.", Modifier.padding(top = 2.dp, bottom = 12.dp), LocalTinte.current.tenue)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            Pieno("Alza il sipario", azione = vm::alzaSipario)
            Legame("Prova senza AI") { vm.prova(true) }
        }
    }
}

/** Un testo rimesso dal programma (un pezzo ripreso, un messaggio da correggere) si continua dal fondo. */
internal fun inFondo(campo: TextFieldValue, testo: String): TextFieldValue =
    if (campo.text == testo) campo else TextFieldValue(testo, TextRange(testo.length))

@Composable
private fun Scrittura(u: Stato, vm: CompanionViewModel, s: Story, rispondi: () -> Unit) {
    val t = LocalTinte.current
    val p = vm.penna(s.id)
    val fuoco = remember { FocusRequester() }
    val tastiera = LocalSoftwareKeyboardController.current
    val mira = compagnia(u, s).let { c -> c.singleOrNull() ?: c.firstOrNull { it.id == p.mira } }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.clip(CircleShape).background(t.inchiostro.copy(alpha = .08f)).padding(3.dp)) {
            Modo.entries.forEach { m ->
                val si = p.modo == m
                Box(
                    Modifier.heightIn(min = 48.dp).clip(CircleShape).background(if (si) t.carta else Color.Transparent)
                        .selectable(si, role = Role.RadioButton) { vm.penna(s.id) { it.cambia(m) } }.padding(horizontal = 14.dp),
                    contentAlignment = Alignment.Center
                ) { Text(m.nome, style = titolo(16.sp, corsivo = m == Modo.AGISCO), color = if (si) t.voce else t.inchiostro) }
            }
        }
        Spacer(Modifier.weight(1f))
        Row(
            Modifier.clip(CircleShape).clickable(onClickLabel = "Scegli chi risponde", role = Role.Button, onClick = rispondi).heightIn(min = 48.dp).padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            if (mira != null) Cammeo(mira.id, mira.avatarAccent, 30.dp)
            Text(mira?.let { nomeCorto(it.name) } ?: "Chi vuole", Modifier.semantics { contentDescription = "Risponde: " + (mira?.name ?: "chi vuole") }, fontSize = 14.sp, color = t.tenue, maxLines = 1)
        }
    }
    // I pezzi già pronti sono disegnati come la pagina.
    p.pezzi.forEachIndexed { i, x ->
        Box(
            Modifier.fillMaxWidth().clickable(onClickLabel = "Riprendi per correggere") {
                vm.penna(s.id) { it.ripesca(i) }
                // Chi riprende un pezzo vuole correggerlo: casella attiva e tastiera già su.
                fuoco.requestFocus()
                tastiera?.show()
            }
                .heightIn(min = 48.dp, max = 112.dp).clipToBounds().padding(horizontal = 6.dp, vertical = 6.dp)
        ) { Narrato(Penna.vesti(x), false, 16) }
    }
    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 4.dp)) {
        val veste = p.modo.takeIf { Penna.aggiunge(it, p.bozza) }
        val stile = stileVeste(veste, 18.sp, 25.sp)
        var scritto by remember(s.id) { mutableStateOf(TextFieldValue()) }
        val valore = inFondo(scritto, p.bozza)
        SideEffect { scritto = valore }
        BasicTextField(
            valore, { v ->
                // La casella avvisa anche se si sposta solo il cursore: la bozza si tocca quando cambia il testo.
                val cambiato = v.text != scritto.text
                scritto = v
                if (cambiato) vm.penna(s.id) { it.copy(bozza = v.text) }
            },
            Modifier.weight(1f).heightIn(min = 52.dp).focusRequester(fuoco).semantics { contentDescription = p.modo.invito },
            textStyle = stile, maxLines = 6, cursorBrush = SolidColor(t.voce),
            visualTransformation = if (veste == Modo.PARLO) VestiParlato else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            decorationBox = { campo ->
                Column(if (veste == Modo.PENSO) Modifier.tratteggio(t.tenue) else Modifier) {
                    if (veste == Modo.PENSO) Text("Pensiero, lo vedi solo tu", Modifier.padding(start = 8.dp, top = 6.dp), fontSize = 13.sp, color = t.tenue)
                    Box(Modifier.padding(horizontal = 8.dp, vertical = if (veste == Modo.PENSO) 8.dp else 13.dp)) {
                        if (p.bozza.isEmpty()) Text(if (veste == Modo.PARLO) "«${p.modo.invito}»" else p.modo.invito, style = stile, color = t.tenue)
                        campo()
                    }
                }
            }
        )
        val colori = IconButtonDefaults.filledIconButtonColors(t.voce, t.suVoce, t.inchiostro.copy(alpha = .12f), t.tenue)
        if (u.occupata) androidx.compose.material3.FilledIconButton(vm::ferma, Modifier.size(52.dp), u.attesa != "Interrompo…", colors = colori) { Icon(Segni.Ferma, "Ferma") }
        else androidx.compose.material3.FilledIconButton(vm::invia, Modifier.size(52.dp), !p.vuota, colors = colori) { Icon(Segni.Manda, "In scena") }
    }
}

// ---------------------------------------------------------------- fogli

@Composable
private fun MenuTurno(u: Stato, vm: CompanionViewModel, m: Message, ultimo: Boolean, modifica: () -> Unit, chiudi: () -> Unit) = Foglio(chiudi) {
    val si = u.rete == Rete.OK && !u.occupata
    fun fai(f: () -> Unit): () -> Unit = { chiudi(); f() }
    Text(anteprima(m.testo, 90), style = titolo(16.sp, corsivo = true), color = LocalTinte.current.tenue, modifier = Modifier.padding(bottom = 8.dp))
    if (!u.pronti && u.rete == Rete.OK) Nota("Per riscrivere o annotare serve il sipario alzato.", colore = LocalTinte.current.tenue)
    if (m.role != "user") Voce("Riscrivi", if (ultimo) "Quella di adesso resta, puoi confrontarle" else null, u.libera, fai { vm.riscrivi(m.id) })
    Voce("Modifica il testo", attiva = si, azione = modifica)
    Voce("Annota nel taccuino", "Il Regista ne fa un ricordo", u.libera, fai { vm.annota(m.id) })
    if (!ultimo) Voce("Torna qui", "Toglie i turni seguenti e i ricordi nati dopo", si, fai { vm.tornaQui(m.id) })
}

@Composable
private fun ChiRisponde(u: Stato, vm: CompanionViewModel, s: Story, chiudi: () -> Unit) = Foglio(chiudi) {
    Titolo("Chi risponde?", 24.sp, Modifier.padding(bottom = 8.dp))
    val scegli = { id: String? -> vm.penna(s.id) { p: Penna -> p.copy(mira = id) }; chiudi() }
    val c = compagnia(u, s)
    if (c.size != 1) Voce("Chi vuole", "Decide la scena") { scegli(null) }
    c.forEach { x ->
        Row(
            Modifier.fillMaxWidth().clickable(role = Role.Button) { scegli(x.id) }.padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Cammeo(x.id, x.avatarAccent, 46.dp)
            Text(x.name, style = titolo(17.sp))
        }
    }
}
