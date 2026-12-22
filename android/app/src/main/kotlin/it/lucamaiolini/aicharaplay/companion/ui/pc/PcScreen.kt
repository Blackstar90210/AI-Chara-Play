package it.lucamaiolini.aicharaplay.companion.ui.pc

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.BuildConfig
import it.lucamaiolini.aicharaplay.companion.CompanionViewModel
import it.lucamaiolini.aicharaplay.companion.Rete
import it.lucamaiolini.aicharaplay.companion.Stato
import it.lucamaiolini.aicharaplay.companion.ui.comune.Contorno
import it.lucamaiolini.aicharaplay.companion.ui.comune.Leva
import it.lucamaiolini.aicharaplay.companion.ui.comune.Nota
import it.lucamaiolini.aicharaplay.companion.ui.comune.Scelta
import it.lucamaiolini.aicharaplay.companion.ui.comune.Titolo
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte

@Composable
private fun Blocco(nome: String, contenuto: @Composable ColumnScope.() -> Unit) {
    HorizontalDivider(Modifier.padding(top = 26.dp, bottom = 18.dp), color = Color(0x44FFFFFF))
    Titolo(nome, 21.sp, Modifier.padding(bottom = 8.dp))
    Column(content = contenuto)
}

@Composable
private fun Motore(nome: String, stato: String, modello: String) {
    val (colore, frase) = when (stato) {
        "ready" -> Color(0xFF7FD6A4) to "Pronto"
        "starting" -> LocalTinte.current.luce to "Si prepara…"
        "missing_model" -> Color(0xFFE9A08F) to "Manca il modello"
        "missing_runtime" -> Color(0xFFE9A08F) to "Manca il motore"
        "error" -> Color(0xFFE9A08F) to "Non è partito"
        else -> Color(0xFFE9A08F) to "A riposo"
    }
    Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(10.dp).background(colore, CircleShape))
        Column {
            Text("$nome: ${frase.lowercase()}", style = titolo(17.sp))
            Text(modello, fontSize = 13.sp, lineHeight = 18.sp)
        }
    }
}

@Composable
fun PcScreen(u: Stato, vm: CompanionViewModel, blocco: Boolean, aggiornamenti: () -> Unit, modifier: Modifier = Modifier) {
    var sicuro by remember { mutableStateOf(false) }
    Column(modifier.fillMaxSize().verticalScroll(rememberScrollState()).statusBarsPadding().padding(start = 20.dp, end = 20.dp, top = 26.dp, bottom = 30.dp)) {
        Titolo("Il tuo PC", 34.sp)
        Nota(
            when (u.rete) {
                Rete.OK -> "Collegato sulla rete di casa. Tutto quello che passa è cifrato."
                Rete.CERCO -> "Lo sto cercando…"
                else -> u.problema ?: "Non risponde. Controlla che sia acceso e sulla stessa rete Wi-Fi."
            }, Modifier.padding(top = 8.dp)
        )
        if (u.rete == Rete.VIA) Contorno("Riprova adesso", Modifier.padding(top = 14.dp), azione = vm::riprovaOra)

        if (u.rete == Rete.OK) Blocco("La compagnia") {
            Motore("L'Attore", u.attore, u.motori.actorModelName)
            Motore("Il Regista", u.regista, u.motori.directorModelName)
            if (u.siSvegliano) LinearProgressIndicator(Modifier.fillMaxWidth().padding(vertical = 14.dp), color = LocalTinte.current.luce)
            else if (u.attore != "ready" || u.regista != "ready") Contorno("Alza il sipario", Modifier.padding(top = 10.dp), azione = vm::alzaSipario)
            Leva("Prova senza AI", "Risposte finte, per provare l'app senza svegliare i motori.", u.prova, Modifier.padding(top = 10.dp)) { vm.prova(it) }
        }

        Blocco("Lettura") {
            Nota("Luce della pagina", Modifier.padding(bottom = 8.dp))
            Scelta(listOf("auto" to "Auto", "giorno" to "Giorno", "notte" to "Notte"), u.lettura.luce) { v -> vm.lettura { it.copy(luce = v) } }
            Nota("Grandezza del testo", Modifier.padding(top = 16.dp, bottom = 8.dp))
            val misure = listOf(16 to "Piccolo", 18 to "Medio", 21 to "Grande", 24 to "Enorme")
            Scelta(misure, misure.minBy { kotlin.math.abs(it.first - u.lettura.fontSizeSp) }.first) { v -> vm.lettura { it.copy(fontSizeSp = v) } }
            Nota("Carattere", Modifier.padding(top = 16.dp, bottom = 8.dp))
            Scelta(listOf(true to "Da libro", false to "Lineare"), u.lettura.serifFont) { v -> vm.lettura { it.copy(serifFont = v) } }
        }

        Blocco("Riservatezza") {
            Leva(
                "Sipario automatico",
                if (blocco) "Quando esci dall'app, per rientrare serve l'impronta o il blocco del telefono." else "Prima imposta un blocco schermo nelle impostazioni del telefono.",
                u.siparioAutomatico && blocco, attiva = blocco
            ) { vm.siparioAutomatico(it) }
            Leva("Niente schermate", "Nessuno può fotografare o registrare lo schermo mentre leggi.", u.nienteSchermate) { vm.nienteSchermate(it) }
        }

        Blocco("L'app") {
            Nota("Versione ${BuildConfig.VERSION_NAME}")
            Contorno("Cerca aggiornamenti", Modifier.padding(top = 12.dp), azione = aggiornamenti)
        }

        Blocco("Collegamento") {
            u.sessione?.let { Nota("PC ${it.endpoint.host}, codice di sicurezza ${it.endpoint.securityCode}") }
            if (sicuro) {
                Nota("Per tornare serviranno di nuovo il QR e il PIN. I messaggi in attesa andranno persi.", Modifier.padding(top = 12.dp))
                Row(Modifier.padding(top = 12.dp), Arrangement.spacedBy(10.dp)) {
                    Contorno("Annulla") { sicuro = false }
                    Contorno("Scollega", azione = vm::scollega)
                }
            } else Contorno("Scollega il telefono", Modifier.padding(top = 12.dp)) { sicuro = true }
        }
    }
}
