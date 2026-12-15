package it.lucamaiolini.aicharaplay.companion

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import it.lucamaiolini.aicharaplay.companion.network.Story
import it.lucamaiolini.aicharaplay.companion.ui.chat.ChatScreen
import it.lucamaiolini.aicharaplay.companion.ui.pairing.PairingScreen
import it.lucamaiolini.aicharaplay.companion.ui.theme.AICharaPlayTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class CompanionUiTest {

    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun pairingScreenShowsQrAndPinStepsInItalian() {
        composeRule.setContent {
            AICharaPlayTheme {
                PairingScreen(
                    state = CompanionUiState(),
                    onEndpointChange = {},
                    onPinChange = {},
                    onQrScanned = {},
                    onCheckPing = {},
                    onPair = {},
                    onUseEmulatorPreset = {}
                )
            }
        }

        composeRule.onNodeWithText("Inquadra QR Code dal PC").assertIsDisplayed()
        composeRule.onNodeWithText("2. Inserisci il PIN a 6 cifre").assertIsDisplayed()
        composeRule.onNodeWithText("Collega ed entra").assertIsDisplayed()
    }

    @Test
    fun chatScreenComposerInsertsActionAndDialogueWithCenteredCursor() {
        val sentMessages = mutableListOf<String>()
        val sampleStory = Story(id = "story_1", title = "Notte a Venezia")
        composeRule.setContent {
            AICharaPlayTheme {
                ChatScreen(
                    state = CompanionUiState(
                        destination = AppDestination.CHAT,
                        activeStory = sampleStory
                    ),
                    onBack = {},
                    onToggleExplicit = {},
                    onStartWithAi = {},
                    onTriggerLoreEvent = {},
                    onSendMessage = { sentMessages.add(it) },
                    onStopGeneration = {},
                    onRegenerateVariant = {},
                    onSwitchVariant = { _, _ -> },
                    onEditMessage = { _, _ -> },
                    onRewindToMessage = {},
                    onExtractLorebookFromMessage = {},
                    onSelectTargetCharacter = {},
                    onPatchSettings = { _, _ -> },
                    onToggleGlobalDirector = {},
                    onUpdateMemory = { _, _, _ -> },
                    onAddLorebookEntry = { _, _, _, _ -> },
                    onToggleLorebookEntry = {},
                    onDeleteLorebookEntry = {},
                    onToggleSimulationMode = {},
                    onUpdateReaderPrefs = {}
                )
            }
        }

        composeRule.onNodeWithText("*Azione*").performClick()
        composeRule.onNodeWithText("**").assertIsDisplayed()
        composeRule.onNodeWithText("**").performTextInput("sorride")
        composeRule.onNodeWithText("*sorride*").assertIsDisplayed()

        composeRule.onNodeWithText("Invia").performClick()
        assertEquals(listOf("*sorride*"), sentMessages)

        composeRule.onNodeWithText("«Dialogo»").performClick()
        composeRule.onNodeWithText("«»").performTextInput("Eccomi")
        composeRule.onNodeWithText("«Eccomi»").assertIsDisplayed()

        composeRule.onNodeWithText("((Pensiero))").performClick()
        composeRule.onNodeWithText("«Eccomi» (())").assertIsDisplayed()
    }
}
