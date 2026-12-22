package it.lucamaiolini.aicharaplay.companion

import android.app.Application
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import it.lucamaiolini.aicharaplay.companion.network.Character
import it.lucamaiolini.aicharaplay.companion.network.Message
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.ui.collega.CollegaScreen
import it.lucamaiolini.aicharaplay.companion.ui.scena.ScenaScreen
import it.lucamaiolini.aicharaplay.companion.ui.theme.AICharaPlayTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class CompanionUiTest {

    @get:Rule
    val composeRule = createComposeRule()

    private fun vm() = CompanionViewModel(ApplicationProvider.getApplicationContext<Application>())

    @Test
    fun pairingStartsFromTheCode() {
        val vm = vm()
        composeRule.setContent { AICharaPlayTheme { CollegaScreen(Stato(), vm) {} } }
        composeRule.onNodeWithText("Inquadra il codice").assertIsDisplayed()
        composeRule.onNodeWithText("Scrivi l'indirizzo a mano").assertIsDisplayed()
    }

    @Test
    fun composerBuildsATurnWithoutTypingSymbols() {
        val vm = vm()
        val storia = Story(
            id = "s1", title = "Notte a Venezia", activeCharacterIds = listOf("c1"),
            messages = listOf(Message("m1", "assistant", "c1", "Elena", variants = listOf("«Eccomi.»")))
        )
        val stato = Stato(vista = Vista.SCENA, rete = Rete.OK, prova = true, storia = storia, storie = listOf(storia), personaggi = listOf(Character("c1", "Elena")))
        composeRule.setContent { AICharaPlayTheme { ScenaScreen(stato, vm) {} } }

        composeRule.onNodeWithText("Agisco").performClick()
        composeRule.onNodeWithContentDescription("Che cosa fai?").performTextInput("sorrido")
        composeRule.onNodeWithText("Parlo").performClick()
        composeRule.onNodeWithContentDescription("Che cosa dici?").performTextInput("Ciao")
        composeRule.onNodeWithText("«Eccomi.»").assertExists()
        assertEquals("*sorrido*\n«Ciao»", vm.penna("s1").componi())
    }
}
