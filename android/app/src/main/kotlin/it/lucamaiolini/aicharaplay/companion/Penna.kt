package it.lucamaiolini.aicharaplay.companion

import kotlinx.serialization.Serializable

/** I tre modi di scrivere: i simboli li mette l'app, il PC li riconosce. */
enum class Modo(val nome: String, val invito: String, val apre: String, val chiude: String) {
    PARLO("Parlo", "Che cosa dici?", "«", "»"),
    AGISCO("Agisco", "Che cosa fai?", "*", "*"),
    PENSO("Penso", "Lo vedrai solo tu", "((", "))")
}

data class Pezzo(val modo: Modo, val testo: String)

/** Quello che si sta scrivendo in una storia: i pezzi già pronti e quello in corso. */
data class Penna(
    val modo: Modo = Modo.PARLO,
    val pezzi: List<Pezzo> = emptyList(),
    val bozza: String = "",
    val mira: String? = null
) {
    val vuota: Boolean get() = pezzi.isEmpty() && bozza.isBlank()

    fun tutti(): List<Pezzo> = if (bozza.isBlank()) pezzi else pezzi + Pezzo(modo, bozza.trim())

    fun cambia(nuovo: Modo): Penna = if (nuovo == modo) this else copy(modo = nuovo, pezzi = tutti(), bozza = "")

    fun ripesca(indice: Int): Penna {
        val scelto = pezzi.getOrNull(indice) ?: return this
        val resto = pezzi.filterIndexed { i, _ -> i != indice }
        return copy(
            modo = scelto.modo,
            pezzi = if (bozza.isBlank()) resto else resto + Pezzo(modo, bozza.trim()),
            bozza = scelto.testo
        )
    }

    /** Un messaggio già composto torna modificabile: ha già i suoi simboli, il modo non deve aggiungerne altri. */
    fun riprendi(testo: String): Penna = Penna(bozza = listOf(testo, componi()).filter(String::isNotBlank).joinToString("\n"), mira = mira)

    fun componi(): String = tutti().joinToString("\n") { vesti(it) }

    companion object {
        /**
         * Aggiunge i simboli al testo. Un pensiero non deve mai chiudersi a metà e finire all'AI:
         * se ha parentesi doppie o spaiate, diventano quadre.
         */
        fun vesti(pezzo: Pezzo): String {
            val righe = pezzo.testo.lines().map { it.trim() }.filter { it.isNotEmpty() }
            if (pezzo.modo == Modo.PENSO) {
                val x = righe.joinToString(" ")
                var aperte = 0
                var pari = "((" !in x && "))" !in x
                for (c in x) {
                    if (c == '(') aperte++
                    if (c == ')' && --aperte < 0) pari = false
                }
                val sicuro = if (pari && aperte == 0) x else x.replace('(', '[').replace(')', ']')
                return "(($sicuro))"
            }
            if (pezzo.testo.any { it in "«»*" } || "((" in pezzo.testo) return righe.joinToString("\n")
            return righe.joinToString("\n") { pezzo.modo.apre + it + pezzo.modo.chiude }
        }
    }
}

/** Un messaggio scritto mentre il PC non rispondeva. `dopo` è l'ultimo turno che si leggeva. */
@Serializable
data class InAttesa(
    val storia: String,
    val testo: String,
    val mira: String? = null,
    val dopo: String? = null,
    /** La storia è andata avanti nel frattempo: prima di mandarlo decide chi scrive. */
    val ferma: Boolean = false
)
