package it.lucamaiolini.aicharaplay.companion.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalSalottoDarkTheme
import it.lucamaiolini.aicharaplay.companion.ui.theme.SalottoColors

@Composable
@ReadOnlyComposable
fun salottoDarkThemeActive(): Boolean = LocalSalottoDarkTheme.current

@Composable
@ReadOnlyComposable
fun salottoInputBackground(): Color =
    if (salottoDarkThemeActive()) SalottoColors.DarkBgInput else SalottoColors.LightBgInput

@Composable
@ReadOnlyComposable
fun salottoBorderSubtle(): Color =
    if (salottoDarkThemeActive()) SalottoColors.DarkBorderSubtle else SalottoColors.LightBorderSubtle

@Composable
@ReadOnlyComposable
fun salottoBorderMedium(): Color =
    if (salottoDarkThemeActive()) SalottoColors.DarkBorder else SalottoColors.LightBorder

@Composable
@ReadOnlyComposable
fun salottoTextMuted(): Color =
    if (salottoDarkThemeActive()) SalottoColors.DarkTextMuted else SalottoColors.LightTextMuted

@Composable
@ReadOnlyComposable
fun salottoExplicitAccent(): Color =
    if (salottoDarkThemeActive()) SalottoColors.DarkAccentExplicit else SalottoColors.LightAccentExplicit

@Composable
fun salottoTextFieldColors(): TextFieldColors {
    val inputBg = salottoInputBackground()
    val border = salottoBorderMedium()
    val muted = salottoTextMuted()
    return OutlinedTextFieldDefaults.colors(
        focusedContainerColor = inputBg,
        unfocusedContainerColor = inputBg,
        disabledContainerColor = inputBg.copy(alpha = 0.6f),
        focusedBorderColor = MaterialTheme.colorScheme.primary,
        unfocusedBorderColor = border,
        cursorColor = MaterialTheme.colorScheme.primary,
        focusedLabelColor = MaterialTheme.colorScheme.primary,
        unfocusedLabelColor = MaterialTheme.colorScheme.onSurfaceVariant,
        focusedPlaceholderColor = muted,
        unfocusedPlaceholderColor = muted
    )
}

@Composable
fun SalottoVersionPill(
    version: String,
    modifier: Modifier = Modifier
) {
    val label = if (version.startsWith("v")) version else "v$version"
    val accent = MaterialTheme.colorScheme.primary
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(999.dp),
        color = accent.copy(alpha = 0.14f),
        border = BorderStroke(1.dp, accent.copy(alpha = 0.44f))
    ) {
        Text(
            text = label,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.SemiBold,
            fontSize = 11.sp,
            color = accent,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp)
        )
    }
}

@Composable
fun SalottoPanelCard(
    modifier: Modifier = Modifier,
    highlighted: Boolean = false,
    content: @Composable () -> Unit
) {
    val borderColor = if (highlighted) {
        MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)
    } else {
        salottoBorderSubtle()
    }
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(14.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, borderColor)
    ) {
        content()
    }
}

@Composable
fun SalottoGhostHelperChip(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable RowScope.() -> Unit
) {
    val shape = RoundedCornerShape(6.dp)
    Surface(
        modifier = modifier
            .clip(shape)
            .clickable(onClick = onClick),
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceVariant,
        border = BorderStroke(1.dp, salottoBorderSubtle())
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            content = content
        )
    }
}
