package it.lucamaiolini.aicharaplay.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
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
}
