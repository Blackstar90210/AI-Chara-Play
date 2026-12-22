package it.lucamaiolini.aicharaplay.companion.ui.theme

import androidx.annotation.DrawableRes
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import it.lucamaiolini.aicharaplay.companion.R

/** Ogni stile letterario ha la sua stanza: gli stessi colori e disegni dell'edizione PC (css/tema.css). */
enum class Atmosfera(
    val id: String,
    val nome: String,
    @param:DrawableRes val scena: Int,
    val stanza: Color,
    val fondo: Color,
    val luce: Color,
    val accento: Color
) {
    GOTICO("gotico", "Gotico", R.drawable.scena_gotico, Color(0xFF17434C), Color(0xFF0C2A31), Color(0xFFF6C49B), Color(0xFFD9774A)),
    CLASSICO("classico", "Classico", R.drawable.scena_classico, Color(0xFF742839), Color(0xFF481422), Color(0xFFF6DCB4), Color(0xFFB8435A)),
    NOIR("noir", "Noir", R.drawable.scena_noir, Color(0xFF3A3D43), Color(0xFF1D1F23), Color(0xFFF0ECE4), Color(0xFFC93A3E)),
    FANTASY("fantasy_epico", "Fantasy epico", R.drawable.scena_fantasy_epico, Color(0xFF35508A), Color(0xFF1D2F58), Color(0xFFD5E6FF), Color(0xFF5B82D8)),
    INTIMISTA("intimista", "Intimista", R.drawable.scena_intimista, Color(0xFF7A5265), Color(0xFF4C303E), Color(0xFFFFDCCB), Color(0xFFC9687C)),
    CONTEMPORANEO("contemporaneo", "Contemporaneo", R.drawable.scena_contemporaneo, Color(0xFF33698C), Color(0xFF1B4059), Color(0xFFFFD9A8), Color(0xFFE0643B)),
    EROTICO("erotico", "Erotico", R.drawable.scena_erotico, Color(0xFF5D1844), Color(0xFF380C29), Color(0xFFFAC1BA), Color(0xFFC83F70)),
    PERSONALE("personalizzato", "Tuo stile", R.drawable.scena_personalizzato, Color(0xFF4A4768), Color(0xFF2C2A43), Color(0xFFDFD9FF), Color(0xFF8076CF));

    companion object {
        fun di(id: String?): Atmosfera = entries.firstOrNull { it.id == id } ?: GOTICO
    }
}

@Immutable
data class Tinte(val atmosfera: Atmosfera, val notte: Boolean) {
    val stanza = atmosfera.stanza
    val fondo = atmosfera.fondo
    val luce = atmosfera.luce
    val accento = atmosfera.accento
    val chiaro = Color(0xFFF6F1EE)
    val carta = if (notte) Color(0xFF19191E) else Color(0xFFFBFAF8)
    val inchiostro = if (notte) Color(0xFFEBE6E2) else Color(0xFF201C20)
    val tenue = if (notte) Color(0xFFAAA3A6) else Color(0xFF655E66)
    val riga = if (notte) Color(0xFF36343B) else Color(0xFFDEDADE)
    val voce = if (notte) lerp(Color.White, atmosfera.accento, .58f) else lerp(Color.Black, atmosfera.accento, .78f)
    val suVoce = if (notte) Color(0xFF17151A) else Color.White
}

val LocalTinte = staticCompositionLocalOf { Tinte(Atmosfera.GOTICO, true) }

/** Carattere scelto per leggere la storia. */
val LocalLettura = staticCompositionLocalOf<FontFamily> { FontFamily.Serif }

private val Forme = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(22.dp)
)

@Composable
fun AICharaPlayTheme(
    notte: Boolean = true,
    atmosfera: Atmosfera = Atmosfera.GOTICO,
    serif: Boolean = true,
    content: @Composable () -> Unit
) {
    val t = Tinte(atmosfera, notte)
    val base = if (notte) darkColorScheme() else lightColorScheme()
    val schema = base.copy(
        primary = t.voce,
        onPrimary = t.suVoce,
        primaryContainer = t.accento.copy(alpha = .16f),
        onPrimaryContainer = t.voce,
        secondary = t.voce,
        secondaryContainer = t.accento.copy(alpha = .18f),
        onSecondaryContainer = t.voce,
        background = t.carta,
        onBackground = t.inchiostro,
        surface = t.carta,
        onSurface = t.inchiostro,
        surfaceVariant = lerp(t.carta, t.inchiostro, .07f),
        onSurfaceVariant = t.tenue,
        surfaceContainerLowest = t.carta,
        surfaceContainerLow = t.carta,
        surfaceContainer = t.carta,
        surfaceContainerHigh = t.carta,
        surfaceContainerHighest = lerp(t.carta, t.inchiostro, .1f),
        surfaceTint = Color.Transparent,
        outline = t.tenue,
        outlineVariant = t.riga,
        error = if (notte) Color(0xFFFFB4A8) else Color(0xFFA3261F)
    )
    CompositionLocalProvider(
        LocalTinte provides t,
        LocalLettura provides if (serif) FontFamily.Serif else FontFamily.SansSerif
    ) {
        MaterialTheme(colorScheme = schema, typography = SalottoTypography, shapes = Forme, content = content)
    }
}
