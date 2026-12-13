package it.lucamaiolini.aicharaplay.companion.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

val LocalSalottoDarkTheme = compositionLocalOf { true }

val SalottoShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(8.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(14.dp),
    extraLarge = RoundedCornerShape(18.dp)
)

@Composable
fun AICharaPlayTheme(
    darkTheme: Boolean = true,
    explicitMode: Boolean = false,
    content: @Composable () -> Unit
) {
    val accent = when {
        darkTheme && explicitMode -> SalottoColors.DarkAccentExplicit
        darkTheme -> SalottoColors.DarkAccentStandard
        explicitMode -> SalottoColors.LightAccentExplicit
        else -> SalottoColors.LightAccentStandard
    }

    val colorScheme = if (darkTheme) {
        darkColorScheme(
            primary = accent,
            onPrimary = if (explicitMode) Color(0xFFFFF7F8) else Color(0xFF161310),
            primaryContainer = accent.copy(alpha = 0.2f),
            onPrimaryContainer = accent,
            secondary = SalottoColors.DarkTextSecondary,
            background = SalottoColors.DarkBgApp,
            onBackground = SalottoColors.DarkTextPrimary,
            surface = SalottoColors.DarkBgSurface,
            onSurface = SalottoColors.DarkTextPrimary,
            surfaceVariant = SalottoColors.DarkBgElevated,
            onSurfaceVariant = SalottoColors.DarkTextSecondary,
            outline = SalottoColors.DarkBorder,
            outlineVariant = SalottoColors.DarkBorderSubtle,
            error = SalottoColors.StatusDanger
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = accent.copy(alpha = 0.14f),
            onPrimaryContainer = accent,
            secondary = SalottoColors.LightTextSecondary,
            background = SalottoColors.LightBgApp,
            onBackground = SalottoColors.LightTextPrimary,
            surface = SalottoColors.LightBgSurface,
            onSurface = SalottoColors.LightTextPrimary,
            surfaceVariant = SalottoColors.LightBgElevated,
            onSurfaceVariant = SalottoColors.LightTextSecondary,
            outline = SalottoColors.LightBorder,
            outlineVariant = SalottoColors.LightBorderSubtle,
            error = SalottoColors.StatusDanger
        )
    }

    CompositionLocalProvider(LocalSalottoDarkTheme provides darkTheme) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = SalottoTypography,
            shapes = SalottoShapes,
            content = content
        )
    }
}
