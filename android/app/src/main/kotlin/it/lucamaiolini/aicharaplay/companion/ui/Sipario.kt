package it.lucamaiolini.aicharaplay.companion.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.ui.comune.Segni
import it.lucamaiolini.aicharaplay.companion.ui.comune.titolo

/** Copre tutto: sotto, dell'app non resta disegnato niente. */
@Composable
fun Sipario(serveImpronta: Boolean, riapri: () -> Unit) {
    val velluto = Color(0xFFF8ECE6)
    Box(
        Modifier.fillMaxSize().drawBehind {
            drawRect(
                Brush.linearGradient(
                    0f to Color(0xFF4C0F1C), .24f to Color(0xFF4C0F1C), .45f to Color(0xFF7B1C2F), .59f to Color(0xFF8E2437), .81f to Color(0xFF661627), 1f to Color(0xFF4C0F1C),
                    start = Offset.Zero, end = Offset(58.dp.toPx(), 0f), tileMode = TileMode.Repeated
                )
            )
        }.clickable(onClickLabel = "Riapri il sipario", role = Role.Button, onClick = riapri),
        contentAlignment = Alignment.Center
    ) {
        Column(
            Modifier.background(Color(0xFF3A0A14), RoundedCornerShape(14.dp)).padding(horizontal = 28.dp, vertical = 22.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp), horizontalAlignment = Alignment.CenterHorizontally
        ) {
            if (serveImpronta) Icon(Segni.Impronta, null, Modifier.size(46.dp), velluto)
            Text("Sipario calato", style = titolo(22.sp), color = velluto)
            Text(if (serveImpronta) "Tocca per riaprire con impronta, volto o PIN" else "Tocca per riaprire", color = velluto, fontSize = 15.sp)
        }
    }
}
