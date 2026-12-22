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
        /** I simboli li aggiunge l'app, tranne quando chi scrive li ha già messi. */
        fun aggiunge(modo: Modo, testo: String): Boolean = modo == Modo.PENSO || !(testo.any { it in "«»*" } || "((" in testo)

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
            if (!aggiunge(pezzo.modo, pezzo.testo)) return righe.joinToString("\n")
            return righe.joinToString("\n") { pezzo.modo.apre + it + pezzo.modo.chiude }
        }
    }
}

/** Il testo di «Parlo» come si vede mentre si scrive: ogni riga piena tra «virgolette», senza toccare quello scritto. */
class Virgolette(private val testo: String) {
    private val apre = mutableListOf<Int>()
    private val chiude = mutableListOf<Int>()
    val mostrato: String

    init {
        var inizio = 0
        mostrato = testo.split('\n').joinToString("\n") { riga ->
            val da = inizio
            inizio += riga.length + 1
            if (riga.isBlank()) riga else {
                apre += da
                chiude += da + riga.length
                "«$riga»"
            }
        }
    }

    /** Dove cade a video il cursore che nel testo è in `o`: dopo «, prima di ». */
    fun verso(o: Int): Int = o + apre.count { it <= o } + chiude.count { it < o }

    fun indietro(t: Int): Int {
        var da = 0
        var a = testo.length
        while (da < a) {
            val meta = (da + a + 1) / 2
            if (verso(meta) <= t) da = meta else a = meta - 1
        }
        return da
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
