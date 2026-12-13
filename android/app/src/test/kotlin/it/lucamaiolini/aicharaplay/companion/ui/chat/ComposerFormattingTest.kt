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

    @Test
    fun thoughtButtonInsertsDoubleParensWithCenteredCursor() {
        val result = insertFormattingPair(TextFieldValue(""), "((", "))")
        assertEquals("(())", result.text)
        assertEquals(TextRange(2), result.selection)
    }

    @Test
    fun thoughtAfterActionAddsLeadingSpaceAndCentersCursor() {
        val current = TextFieldValue("*sorride*", selection = TextRange(9))
        val result = insertFormattingPair(current, "((", "))")
        assertEquals("*sorride* (())", result.text)
        assertEquals(TextRange(12), result.selection)
    }

    @Test
    fun formatLiteraryTextRendersPrivateThoughtsDistinctly() {
        val styled = formatLiteraryText(
            raw = "((Pensiero privato (con inciso))) «Ciao.»",
            actionColor = androidx.compose.ui.graphics.Color.Gray,
            dialogueColor = androidx.compose.ui.graphics.Color.White,
            thoughtColor = androidx.compose.ui.graphics.Color.LightGray,
            thoughtBackground = androidx.compose.ui.graphics.Color.DarkGray
        )
        assertEquals(" ◦ Pensiero privato (con inciso)  «Ciao.»", styled.text)
        assertEquals(2, styled.spanStyles.size)

        val afterEmpty = formatLiteraryText(
            raw = "(()) ((Secondo pensiero))",
            actionColor = androidx.compose.ui.graphics.Color.Gray,
            dialogueColor = androidx.compose.ui.graphics.Color.White,
            thoughtColor = androidx.compose.ui.graphics.Color.LightGray,
            thoughtBackground = androidx.compose.ui.graphics.Color.DarkGray
        )
        assertEquals("(())  ◦ Secondo pensiero ", afterEmpty.text)
        assertEquals(1, afterEmpty.spanStyles.size)
    }
}
