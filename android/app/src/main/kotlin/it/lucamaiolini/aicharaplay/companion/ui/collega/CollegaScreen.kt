package it.lucamaiolini.aicharaplay.companion.ui.collega

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.Collegamento
import it.lucamaiolini.aicharaplay.companion.CompanionViewModel
import it.lucamaiolini.aicharaplay.companion.Passo
import it.lucamaiolini.aicharaplay.companion.R
import it.lucamaiolini.aicharaplay.companion.Stato
import it.lucamaiolini.aicharaplay.companion.ui.comune.Chiaro
import it.lucamaiolini.aicharaplay.companion.ui.comune.Contorno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Legame
import it.lucamaiolini.aicharaplay.companion.ui.comune.Titolo
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo
import it.lucamaiolini.aicharaplay.companion.ui.qr.QrScannerSheet
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte

@Composable
fun CollegaScreen(u: Stato, vm: CompanionViewModel, aggiornamenti: () -> Unit) {
    val c = u.collega
    var fotocamera by rememberSaveable { mutableStateOf(false) }
    if (c.passo != Passo.QR) BackHandler { vm.passo(if (c.passo == Passo.CODICE) Passo.INDIRIZZO else Passo.QR) }
    Column(
        Modifier.fillMaxSize().systemBarsPadding().imePadding().verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Spacer(Modifier.height(24.dp))
        when (c.passo) {
            Passo.QR -> {
                Image(painterResource(R.drawable.ic_brand_logo), null, Modifier.padding(bottom = 26.dp).size(84.dp))
                Testa("Porta il salotto in poltrona", if (c.vecchio) "Da questa versione tutto quello che passa tra telefono e PC è cifrato: il collegamento va rifatto una volta." else "Le storie restano sul PC di casa. Il telefono le legge e le continua, solo sulla tua rete Wi-Fi.")
                Text("Sul PC apri Quinte, poi Telefono, e accendi il collegamento.", Modifier.padding(vertical = 26.dp).widthIn(max = 320.dp), style = titolo(18.sp, corsivo = true), textAlign = TextAlign.Center)
                Chiaro("Inquadra il codice", Modifier.fillMaxWidth(), !c.occupato) { fotocamera = true }
                Problema(c)
                Legame("Scrivi l'indirizzo a mano", Modifier.padding(top = 14.dp), colore = LocalTinte.current.chiaro) { vm.passo(Passo.INDIRIZZO) }
                Legame("Cerca aggiornamenti dell'app", colore = LocalTinte.current.chiaro, azione = aggiornamenti)
            }
            Passo.INDIRIZZO -> {
                Testa("L'indirizzo del PC", "Lo trovi in Quinte, Telefono, «Senza fotocamera».")
                val b = LocalTinte.current.chiaro
                OutlinedTextField(
                    c.indirizzo, vm::scriviIndirizzo, Modifier.fillMaxWidth().padding(top = 26.dp), singleLine = true,
                    label = { Text("Indirizzo") }, placeholder = { Text("192.168.1.42:8780") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = b, unfocusedTextColor = b, cursorColor = b, focusedBorderColor = b, unfocusedBorderColor = b.copy(alpha = .6f),
                        focusedLabelColor = b, unfocusedLabelColor = b, focusedPlaceholderColor = b.copy(alpha = .6f), unfocusedPlaceholderColor = b.copy(alpha = .6f)
                    )
                )
                Problema(c)
                Chiaro("Cerca il PC", Modifier.fillMaxWidth().padding(top = 18.dp), !c.occupato && c.indirizzo.isNotBlank(), vm::cercaIndirizzo)
                Legame("Torna al codice da inquadrare", Modifier.padding(top = 14.dp), colore = b) { vm.passo(Passo.QR) }
            }
            Passo.CODICE -> {
                Testa("È lo stesso codice?", "Confrontalo con quello che il PC mostra sotto l'indirizzo. Se è uguale, stai parlando proprio con il tuo PC.")
                Text(c.pc?.securityCode.orEmpty(), Modifier.padding(vertical = 30.dp), fontFamily = FontFamily.Monospace, fontSize = 24.sp, lineHeight = 36.sp, textAlign = TextAlign.Center)
                Chiaro("Sì, è uguale", Modifier.fillMaxWidth(), !c.occupato, vm::codiceUguale)
                Contorno("No, è diverso", Modifier.fillMaxWidth().padding(top = 12.dp)) { vm.passo(Passo.INDIRIZZO) }
                Problema(c)
            }
            Passo.PIN -> Pin(c, vm)
        }
    }
    if (fotocamera) QrScannerSheet({ fotocamera = false; vm.inquadrato(it) }) { fotocamera = false }
}

@Composable
private fun Testa(nome: String, nota: String) {
    Text(nome, style = titolo(31.sp), textAlign = TextAlign.Center)
    Text(nota, Modifier.padding(top = 12.dp).widthIn(max = 340.dp), textAlign = TextAlign.Center, fontSize = 15.sp, lineHeight = 22.sp)
}

@Composable
private fun Problema(c: Collegamento) {
    if (c.occupato) LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 16.dp), color = LocalTinte.current.luce)
    if (c.errore != null) Text(
        c.errore, Modifier.padding(top = 16.dp).widthIn(max = 340.dp).semantics { liveRegion = LiveRegionMode.Polite },
        color = Color(0xFFFFC3B8), textAlign = TextAlign.Center, lineHeight = 22.sp
    )
}

@Composable
private fun Pin(c: Collegamento, vm: CompanionViewModel) {
    val t = LocalTinte.current
    Titolo("Scrivi il PIN che vedi sul PC", 28.sp)
    Row(
        Modifier.padding(top = 34.dp, bottom = 10.dp).clearAndSetSemantics { contentDescription = "${c.pin.length} cifre su 6" },
        horizontalArrangement = Arrangement.spacedBy(9.dp)
    ) {
        repeat(6) { i ->
            Column(Modifier.width(40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(c.pin.getOrNull(i)?.toString() ?: " ", style = titolo(30.sp))
                Box(Modifier.padding(top = 6.dp).fillMaxWidth().height(3.dp).background(if (i <= c.pin.length) t.luce else Color(0x66FFFFFF)))
            }
        }
    }
    Problema(c)
    Column(Modifier.padding(top = 28.dp), Arrangement.spacedBy(10.dp)) {
        listOf("123", "456", "789").forEach { r -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { r.forEach { Tasto(it.toString(), !c.occupato) { vm.cifra(it) } } } }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Tasto("Indietro", !c.occupato, true) { vm.passo(Passo.QR) }
            Tasto("0", !c.occupato) { vm.cifra('0') }
            Tasto("Cancella", !c.occupato, true, vm::togliCifra)
        }
    }
}

@Composable
private fun Tasto(testo: String, attivo: Boolean, parola: Boolean = false, tocca: () -> Unit) = FilledTonalButton(
    tocca, Modifier.size(92.dp, 62.dp), attivo, CircleShape,
    colors = ButtonDefaults.filledTonalButtonColors(
        if (parola) Color.Transparent else Color(0x1FFFFFFF), LocalTinte.current.chiaro, if (parola) Color.Transparent else Color(0x11FFFFFF), Color(0x88FFFFFF)
    ),
    contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)
) { Text(testo, fontSize = if (parola) 14.sp else 24.sp) }
