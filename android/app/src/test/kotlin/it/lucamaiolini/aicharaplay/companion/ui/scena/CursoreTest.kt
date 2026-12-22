package it.lucamaiolini.aicharaplay.companion.ui.scena

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class CursoreTest {
    @Test
    fun aTextPutBackByTheAppContinuesFromItsEnd() {
        assertEquals(TextFieldValue("mi siedo", TextRange(8)), inFondo(TextFieldValue(), "mi siedo"))
        assertEquals(TextRange(2), inFondo(TextFieldValue("un testo lungo", TextRange(14)), "no").selection)
    }

    @Test
    fun theCursorStaysWhereTheWriterPutIt() {
        val campo = TextFieldValue("mi siedo", TextRange(2))
        assertSame(campo, inFondo(campo, "mi siedo"))
    }
}
