package it.lucamaiolini.aicharaplay.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Test

class PennaTest {
    @Test
    fun aMessageTakenBackKeepsItsSymbols() {
        val prima = Penna(pezzi = listOf(Pezzo(Modo.PARLO, "Ciao")), modo = Modo.PENSO, bozza = "spero")
        val testo = prima.componi()
        assertEquals(testo, Penna(modo = Modo.PENSO).riprendi(testo).componi())
    }


    @Test
    fun composesActionSpeechAndThoughtInOneTurn() {
        val p = Penna(Modo.AGISCO, bozza = "apro la porta").cambia(Modo.PARLO).copy(bozza = "C'è nessuno?").cambia(Modo.PENSO).copy(bozza = "Ho paura")
        assertEquals("*apro la porta*\n«C'è nessuno?»\n((Ho paura))", p.componi())
    }

    @Test
    fun switchingModeWithoutTextAddsNothing() {
        assertTrue(Penna().cambia(Modo.PENSO).cambia(Modo.AGISCO).vuota)
    }

    @Test
    fun takingBackAPieceKeepsWhatWasBeingWritten() {
        val p = Penna(Modo.PARLO, listOf(Pezzo(Modo.AGISCO, "sorrido")), "Ciao").ripesca(0)
        assertEquals(Modo.AGISCO, p.modo)
        assertEquals("sorrido", p.bozza)
        assertEquals(listOf(Pezzo(Modo.PARLO, "Ciao")), p.pezzi)
    }

    @Test
    fun aThoughtCanNeverEscapeItsBrackets() {
        fun penso(x: String) = Penna.vesti(Pezzo(Modo.PENSO, x))
        assertEquals("((lo so (forse) già))", penso("lo so (forse) già"))
        assertEquals("((lo so ]] e parla))", penso("lo so )) e parla"))
        assertEquals("((che strano :[))", penso("che strano :("))
        assertEquals("((prima dopo))", penso("prima\n\ndopo"))
    }

    @Test
    fun textThatAlreadyHasSymbolsIsLeftAlone() {
        assertEquals("*annuisce* «Va bene»", Penna.vesti(Pezzo(Modo.PARLO, "*annuisce* «Va bene»")))
    }

    @Test
    fun speechIsShownAsItWillBeSent() {
        listOf("", "ciao", "ciao\n", "uno\n\ndue", "\n\n a \n  \nb").forEach { testo ->
            val v = Virgolette(testo)
            assertEquals(Penna.vesti(Pezzo(Modo.PARLO, testo)).lines().filter(String::isNotBlank),
                v.mostrato.lines().filter(String::isNotBlank).map { "«" + it.removeSurrounding("«", "»").trim() + "»" })
            var prima = -1
            for (o in 0..testo.length) {
                val t = v.verso(o)
                assertTrue(t > prima && t <= v.mostrato.length)
                assertEquals(o, v.indietro(t))
                prima = t
            }
            for (t in 0..v.mostrato.length) assertTrue(v.indietro(t) in 0..testo.length)
        }
        assertEquals(1, Virgolette("ciao").verso(0))
        assertEquals(5, Virgolette("ciao").verso(4))
    }

    @Test
    fun nothingIsAddedWhenTheSymbolsAreAlreadyThere() {
        assertFalse(Penna.aggiunge(Modo.PARLO, "«ciao»"))
        assertFalse(Penna.aggiunge(Modo.AGISCO, "*entro*"))
        assertTrue(Penna.aggiunge(Modo.PENSO, "*"))
        assertTrue(Penna.aggiunge(Modo.PARLO, "ciao"))
    }
}
