package it.lucamaiolini.aicharaplay.companion.ui.chat

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.assertEquals
import org.junit.Test

class ComposerFormattingTest {

    @Test
    fun actionButtonInsertsEmptyAsterisksWithCenteredCursor() {
        val result = insertFormattingPair(TextFieldValue(""), "*", "*")
        assertEquals("**", result.text)
        assertEquals(TextRange(1), result.selection)
    }

    @Test
    fun dialogueButtonInsertsEmptyGuillemetsWithCenteredCursor() {
        val result = insertFormattingPair(TextFieldValue(""), "«", "»")
        assertEquals("«»", result.text)
        assertEquals(TextRange(1), result.selection)
    }

    @Test
    fun dialogueAfterCompletedActionAddsLeadingSpaceAndCentersCursor() {
        val current = TextFieldValue("*sorride*", selection = TextRange(9))
        val result = insertFormattingPair(current, "«", "»")
        assertEquals("*sorride* «»", result.text)
        assertEquals(TextRange(11), result.selection)
    }

    @Test
    fun selectedTextIsWrappedWithSymbols() {
        val current = TextFieldValue("si avvicina", selection = TextRange(0, 11))
        val result = insertFormattingPair(current, "*", "*")
        assertEquals("*si avvicina*", result.text)
        assertEquals(TextRange(13), result.selection)
    }
}
