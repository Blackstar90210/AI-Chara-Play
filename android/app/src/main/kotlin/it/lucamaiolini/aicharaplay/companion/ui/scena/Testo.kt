package it.lucamaiolini.aicharaplay.companion.ui.scena

/** Un tratto di narrazione: battute e descrizioni, azioni in corsivo, pensieri privati. */
data class Tratto(val testo: String, val azione: Boolean = false)

sealed interface Capoverso {
    data class Prosa(val tratti: List<Tratto>) : Capoverso
    data class Pensiero(val testo: String) : Capoverso
}

/**
 * Dove finisce il testo del pensiero e dove riprende la pagina. Stesse regole del PC
 * (private_thought_end): nel dubbio nasconde, così quello che si vede come pensiero non parte mai.
 */
private fun finePensiero(t: String, da: Int): Pair<Int, Int> {
    var i = da + 2
    var dentro = 1
    var tonde = 0
    while (i < t.length) {
        val due = t.getOrNull(i + 1) == t[i]
        when {
            t[i] == '(' && due -> { dentro++; i++ }
            t[i] == '(' -> tonde++
            t[i] == ')' && tonde > 0 -> tonde--
            t[i] == ')' && due -> { i++; if (--dentro == 0) return i - 1 to i + 1 }
        }
        i++
    }
    val chiude = t.indexOf("))", da + 2)
    val riga = t.indexOf('\n', da + 2)
    return when { chiude >= 0 -> chiude to chiude + 2; riga >= 0 -> riga to riga; else -> t.length to t.length }
}

/** Stesse regole dell'edizione PC (base.js): `*azione*`, `((pensiero))`, tutto il resto è prosa. */
fun leggi(testo: String, vivo: Boolean = false): List<Capoverso> {
    val esito = mutableListOf<Capoverso>()
    var riga = mutableListOf<Tratto>()
    fun aCapo() {
        if (riga.any { it.testo.isNotBlank() }) esito += Capoverso.Prosa(riga.pulita())
        riga = mutableListOf()
    }
    fun metti(x: String, azione: Boolean) = x.split(Regex("\\n+")).forEachIndexed { i, r ->
        if (i > 0) aCapo()
        if (r.isNotEmpty()) riga += Tratto(r, azione)
    }

    var i = 0
    var da = 0
    while (i < testo.length) {
        if (testo.startsWith("((", i)) {
            val (fine, dopo) = finePensiero(testo, i)
            metti(testo.substring(da, i), false)
            aCapo()
            testo.substring(i + 2, fine).trim().takeIf { it.isNotEmpty() }?.let { esito += Capoverso.Pensiero(it) }
            i = dopo
            da = dopo
            continue
        } else if (testo[i] == '*' && testo.getOrNull(i + 1) != '*' && testo.getOrNull(i - 1) != '*') {
            val f = testo.indexOf('*', i + 1)
            if (f > i + 1 && testo.getOrNull(f + 1) != '*' && "((" !in testo.substring(i + 1, f)) {
                metti(testo.substring(da, i), false)
                metti(testo.substring(i + 1, f), true)
                i = f + 1
                da = i
                continue
            }
        }
        i++
    }
    // Mentre la risposta arriva, un'azione aperta è già un'azione: l'asterisco non si deve vedere.
    val aperta = if (vivo) testo.indexOf('*', da).takeIf { it >= 0 && testo.indexOf('*', it + 1) < 0 } else null
    metti(testo.substring(da, aperta ?: testo.length), false)
    if (aperta != null) metti(testo.substring(aperta + 1), true)
    aCapo()
    return esito
}

private fun List<Tratto>.pulita(): List<Tratto> = mapIndexed { i, t ->
    var x = t.testo
    if (i == 0) x = x.trimStart()
    if (i == lastIndex) x = x.trimEnd()
    t.copy(testo = x)
}.filter { it.testo.isNotEmpty() }

/** Il testo senza simboli e senza pensieri, per le anteprime. */
fun anteprima(testo: String, lettere: Int = 110): String {
    val x = leggi(testo).filterIsInstance<Capoverso.Prosa>().joinToString(" ") { p -> p.tratti.joinToString("") { it.testo } }.trim()
    return if (x.length <= lettere) x else x.take(lettere).substringBeforeLast(' ') + "…"
}
