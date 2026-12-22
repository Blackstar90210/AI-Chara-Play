package it.lucamaiolini.aicharaplay.companion.ui.scena

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class TestoTest {

    @Test
    fun separatesActionsSpeechAndThoughts() {
        assertEquals(
            listOf(
                Capoverso.Prosa(listOf(Tratto("Chiude la porta", true), Tratto(" «Siediti.»"))),
                Capoverso.Pensiero("È nervosa (molto)"),
                Capoverso.Prosa(listOf(Tratto("Silenzio.")))
            ),
            leggi("*Chiude la porta* «Siediti.»\n\n((È nervosa (molto)))\nSilenzio.")
        )
    }

    @Test
    fun keepsUnfinishedOrDoubleMarkersAsText() {
        assertEquals(listOf(Capoverso.Prosa(listOf(Tratto("*sta ancora scriv")))), leggi("*sta ancora scriv"))
        assertEquals(listOf(Capoverso.Prosa(listOf(Tratto("**forte**")))), leggi("**forte**"))
        assertEquals(emptyList<Capoverso>(), leggi("  \n "))
    }

    @Test
    fun anActionNeverHidesTheStartOfAThought() {
        val righe = leggi("*Entro ((piano* ((spero (tanto)) che non lo scopra)) «Ciao.»")
        assertEquals(Capoverso.Pensiero("piano* ((spero (tanto"), righe[1])
    }

    @Test
    fun unbalancedThoughtsStayPrivate() {
        val ciao = Capoverso.Prosa(listOf(Tratto("«Ciao»")))
        assertEquals(listOf(Capoverso.Pensiero("spero di no :("), ciao, Capoverso.Pensiero("due")), leggi("((spero di no :( )) «Ciao» ((due))"))
        assertEquals(listOf(Capoverso.Pensiero("mai chiuso"), ciao), leggi("((mai chiuso\n«Ciao»"))
    }

    @Test
    fun hidesTheOpenMarkerWhileTheReplyIsArriving() {
        assertEquals(listOf(Capoverso.Prosa(listOf(Tratto("«Vieni.» "), Tratto("sorride", true)))), leggi("«Vieni.» *sorride", vivo = true))
        assertEquals(listOf(Capoverso.Prosa(listOf(Tratto("sorride", true)))), leggi("*sorride*", vivo = true))
    }

    @Test
    fun previewsNeverShowPrivateThoughts() {
        assertFalse(anteprima("((segreto)) «Ciao»").contains("segreto"))
        assertEquals("«Ciao»", anteprima("((segreto)) «Ciao»"))
    }
}
