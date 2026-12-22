package it.lucamaiolini.aicharaplay.companion.ui.comune

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.LocalSaveableStateRegistry
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.toPath
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import it.lucamaiolini.aicharaplay.companion.Avviso
import it.lucamaiolini.aicharaplay.companion.ui.theme.Atmosfera
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte
import kotlinx.coroutines.delay

// ---------------------------------------------------------------- disegni

private fun segno(nome: String, d: String, pieno: Boolean = false): ImageVector =
    ImageVector.Builder(nome, 24.dp, 24.dp, 24f, 24f).addPath(
        pathData = addPathNodes(d),
        fill = if (pieno) SolidColor(Color.Black) else null,
        stroke = SolidColor(Color.Black),
        strokeLineWidth = 1.8f,
        strokeLineCap = StrokeCap.Round,
        strokeLineJoin = StrokeJoin.Round
    ).build()

object Segni {
    val Indietro = segno("indietro", "M15 5l-7 7 7 7")
    val Taccuino = segno("taccuino", "M6 3h11a2 2 0 0 1 2 2v16H8a2 2 0 0 1-2-2zM6 3v16M10 8h5M10 12h5")
    val Sipario = segno("sipario", "M3 4h18M5 4v16q6-4 6-16M19 4v16q-6-4-6-16")
    val Libreria = segno("libreria", "M5 4h4v16H5zM9 4h4v16H9zM14 5l4-1 4 15-4 1z")
    val Scena = segno("scena", "M4 20C7 12 12 5 21 3c-1 9-6 14-13 14M4 20 14 10")
    val Pc = segno("pc", "M3 5h18v11H3zM9 20h6M12 16v4")
    val Manda = segno("manda", "M12 19V5M6 11l6-6 6 6")
    val Ferma = segno("ferma", "M7 7h10v10H7z", pieno = true)
    val Impronta = segno("impronta", "M5 8a8 8 0 0 1 14 0M4 13a8 8 0 0 1 16 0v2M8 19c-1-2-1-4-1-6a5 5 0 0 1 10 0c0 3 0 5-1 7M12 13c0 4 0 6-1 8")
}

@Composable
fun Fondale(atmosfera: Atmosfera, modifier: Modifier = Modifier) {
    Image(
        painter = painterResource(atmosfera.scena),
        contentDescription = null,
        modifier = modifier,
        contentScale = ContentScale.Crop,
        alignment = Alignment.BottomCenter
    )
}

private fun via(d: String): Path = addPathNodes(d).toPath()
private val BUSTO = via("M5 42q0-13 15-13t15 13z")
private val COLLO = via("M17 24h6v8q-3 3-6 0z")
private val CAPELLI = listOf(
    "M12 21q-2-13 8-13t8 13q3 3-1 7l-2-11q-6 0-9-3-3 4-2 13-4-2-2-6zM16.4 7.5a3.6 3.6 0 1 0 7.2 0a3.6 3.6 0 1 0-7.2 0z",
    "M13 17q-1-9 7-9t7 9l-2-4q-5 1-9-1z",
    "M11 31q-1-23 9-23t9 23l-4-2q1-9 0-13-6 0-9-3-2 5-1 16z",
    "M13 16q0-9 8-8 6 0 6 8l-3-4h-8zM15 23q5 9 10 0l-1 6q-4 3-8 0z"
).map(::via)

/** Il ritratto di un personaggio: stesso colore e stessi capelli dell'edizione PC. */
@Composable
fun Cammeo(seme: String, colore: String, lato: Dp, modifier: Modifier = Modifier) {
    val tinta = remember(colore) { runCatching { Color(android.graphics.Color.parseColor(colore)) }.getOrDefault(Color(0xFFA39A8C)) }
    val capelli = remember(seme) { CAPELLI[(seme.fold(0u) { n, c -> n * 31u + c.code.toUInt() } % 4u).toInt()] }
    val tondo = remember { Path().apply { addOval(androidx.compose.ui.geometry.Rect(0f, 0f, 40f, 40f)) } }
    Canvas(modifier.size(lato)) {
        scale(size.width / 40f, size.height / 40f, androidx.compose.ui.geometry.Offset.Zero) {
            clipPath(tondo) {
                drawPath(tondo, tinta)
                drawPath(BUSTO, Color(0xFF1F1B22))
                drawPath(COLLO, Color(0xFFE9CDB8))
                drawOval(Color(0xFFF3DCCB), androidx.compose.ui.geometry.Offset(14f, 11.4f), androidx.compose.ui.geometry.Size(12f, 15.2f))
                drawPath(capelli, Color(0xFF2B2029))
            }
        }
    }
}

// ---------------------------------------------------------------- testi e pulsanti

fun titolo(corpo: TextUnit, corsivo: Boolean = false) = TextStyle(
    fontFamily = FontFamily.Serif,
    fontWeight = if (corsivo) FontWeight.Normal else FontWeight.SemiBold,
    fontStyle = if (corsivo) FontStyle.Italic else FontStyle.Normal,
    fontSize = corpo,
    lineHeight = corpo * (if (corsivo) 1.42f else 1.14f)
)

@Composable
fun Titolo(testo: String, corpo: TextUnit, modifier: Modifier = Modifier) =
    Text(testo, modifier.semantics { heading() }, style = titolo(corpo))

@Composable
fun Nota(testo: String, modifier: Modifier = Modifier, colore: Color = Color.Unspecified) =
    Text(testo, modifier, color = colore, fontSize = 14.sp, lineHeight = 20.sp)

private val Dentro = PaddingValues(horizontal = 22.dp, vertical = 12.dp)

@Composable
fun Pieno(testo: String, modifier: Modifier = Modifier, attivo: Boolean = true, azione: () -> Unit) =
    Button(azione, modifier.heightIn(min = 50.dp), attivo, contentPadding = Dentro) {
        Text(testo, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
    }

@Composable
fun Chiaro(testo: String, modifier: Modifier = Modifier, attivo: Boolean = true, azione: () -> Unit) =
    Button(
        azione, modifier.heightIn(min = 50.dp), attivo, contentPadding = Dentro,
        colors = ButtonDefaults.buttonColors(
            containerColor = Color(0xFFF7F2EE), contentColor = Color(0xFF201C20),
            disabledContainerColor = Color(0x66F7F2EE), disabledContentColor = Color(0xFF201C20)
        )
    ) { Text(testo, fontSize = 16.sp, fontWeight = FontWeight.SemiBold) }

@Composable
fun Contorno(testo: String, modifier: Modifier = Modifier, attivo: Boolean = true, colore: Color = LocalTinte.current.chiaro, azione: () -> Unit) =
    OutlinedButton(
        azione, modifier.heightIn(min = 48.dp), attivo, contentPadding = PaddingValues(horizontal = 18.dp, vertical = 10.dp),
        border = BorderStroke(1.dp, colore.copy(alpha = if (attivo) .8f else .3f)),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = colore, disabledContentColor = colore.copy(alpha = .45f))
    ) { Text(testo, fontSize = 16.sp) }

@Composable
fun Legame(testo: String, modifier: Modifier = Modifier, attivo: Boolean = true, colore: Color = LocalTinte.current.voce, azione: () -> Unit) =
    TextButton(
        azione, modifier.heightIn(min = 48.dp), attivo, contentPadding = PaddingValues(horizontal = 4.dp),
        colors = ButtonDefaults.textButtonColors(contentColor = colore, disabledContentColor = colore.copy(alpha = .45f))
    ) { Text(testo, fontSize = 15.sp, textDecoration = TextDecoration.Underline) }

@Composable
fun Tondo(segno: ImageVector, nome: String, modifier: Modifier = Modifier, azione: () -> Unit) =
    IconButton(azione, modifier.size(48.dp)) { Icon(segno, nome) }

/** Scelta fra poche voci, sempre tutte in vista. */
@Composable
fun <T> Scelta(voci: List<Pair<T, String>>, ora: T, modifier: Modifier = Modifier, attivo: Boolean = true, scegli: (T) -> Unit) {
    Row(modifier.fillMaxWidth().clip(CircleShape).background(Color(0x44000000)).padding(3.dp)) {
        voci.forEach { (v, nome) ->
            val si = v == ora
            Box(
                Modifier.weight(1f).heightIn(min = 46.dp).clip(CircleShape)
                    .background(if (si) Color.White else Color.Transparent)
                    .selectable(si, attivo, Role.RadioButton) { if (!si) scegli(v) },
                contentAlignment = Alignment.Center
            ) {
                Text(
                    nome, fontSize = 15.sp, maxLines = 1,
                    color = if (si) Color(0xFF201C20) else LocalTinte.current.chiaro,
                    fontWeight = if (si) FontWeight.SemiBold else FontWeight.Normal
                )
            }
        }
    }
}

@Composable
fun Leva(nome: String, nota: String, accesa: Boolean, modifier: Modifier = Modifier, attiva: Boolean = true, cambia: (Boolean) -> Unit) {
    val t = LocalTinte.current
    Row(
        modifier.fillMaxWidth().heightIn(min = 60.dp).toggleable(accesa, attiva, Role.Switch, onValueChange = cambia).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        Switch(
            accesa, null, enabled = attiva,
            colors = SwitchDefaults.colors(
                checkedTrackColor = t.accento, checkedThumbColor = Color.White,
                uncheckedTrackColor = Color(0x33FFFFFF), uncheckedThumbColor = Color.White, uncheckedBorderColor = Color(0x66FFFFFF),
                disabledUncheckedTrackColor = Color(0x1AFFFFFF), disabledUncheckedThumbColor = Color(0x66FFFFFF), disabledUncheckedBorderColor = Color(0x44FFFFFF),
                disabledCheckedTrackColor = t.accento.copy(alpha = .5f), disabledCheckedThumbColor = Color(0xAAFFFFFF)
            )
        )
        Column(Modifier.weight(1f)) {
            Text(nome, style = titolo(17.sp))
            Text(nota, fontSize = 13.sp, lineHeight = 18.sp, modifier = Modifier.padding(top = 2.dp))
        }
    }
}

// ---------------------------------------------------------------- fogli e avvisi

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Foglio(
    chiudi: () -> Unit,
    scuro: Boolean = false,
    avviso: Avviso? = null,
    togli: (Long) -> Unit = {},
    contenuto: @Composable ColumnScope.() -> Unit
) {
    val t = LocalTinte.current
    // Il foglio è una finestra a parte: così anche quello che contiene si ritrova dopo il sipario.
    val memoria = LocalSaveableStateRegistry.current
    ModalBottomSheet(
        onDismissRequest = chiudi,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = if (scuro) t.fondo else t.carta,
        contentColor = if (scuro) t.chiaro else t.inchiostro
    ) { CompositionLocalProvider(LocalSaveableStateRegistry provides memoria) {
        Box {
            Column(
                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 28.dp),
                content = contenuto
            )
            if (avviso != null) AvvisoInFondo(avviso, togli, Modifier.align(Alignment.BottomCenter))
        }
    } }
}

/** Un solo campo da scrivere o correggere. */
@Composable
fun FoglioTesto(nome: String, valore: String, chiudi: () -> Unit, aiuto: String? = null, salva: (String) -> Unit) {
    var v by rememberSaveable { mutableStateOf(valore) }
    Foglio(chiudi) {
        Titolo(nome, 24.sp)
        Campo(v, { v = it }, "Testo", Modifier.padding(top = 12.dp), righe = 6)
        if (aiuto != null) Nota(aiuto, Modifier.padding(top = 8.dp), LocalTinte.current.tenue)
        Pieno("Salva", Modifier.fillMaxWidth().padding(top = 18.dp), v.isNotBlank()) {
            salva(v)
            chiudi()
        }
    }
}

@Composable
fun Campo(valore: String, cambia: (String) -> Unit, nome: String, modifier: Modifier = Modifier, righe: Int = 1, esempio: String = "") =
    OutlinedTextField(
        valore, cambia, modifier.fillMaxWidth(),
        label = { Text(nome) },
        placeholder = if (esempio.isEmpty()) null else ({ Text(esempio) }),
        singleLine = righe == 1, minLines = righe, maxLines = if (righe == 1) 1 else 12,
        textStyle = TextStyle(fontFamily = FontFamily.Serif, fontSize = 17.sp, lineHeight = 25.sp)
    )

@Composable
fun AvvisoInFondo(avviso: Avviso?, togli: (Long) -> Unit, modifier: Modifier = Modifier) {
    var ultimo by remember { mutableStateOf(avviso) }
    if (avviso != null) ultimo = avviso
    LaunchedEffect(avviso?.numero) {
        val a = avviso ?: return@LaunchedEffect
        delay(if (a.annulla != null) 9000 else 4000)
        togli(a.numero)
    }
    AnimatedVisibility(avviso != null, modifier, enter = fadeIn(), exit = fadeOut()) {
        val a = ultimo ?: return@AnimatedVisibility
        Row(
            Modifier.padding(12.dp).fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Color(0xFFF7F2EE))
                .heightIn(min = 52.dp).padding(start = 18.dp, end = 10.dp).semantics { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(a.testo, Modifier.weight(1f).padding(vertical = 12.dp), color = Color(0xFF201C20), fontSize = 15.sp, lineHeight = 20.sp)
            if (a.annulla != null) Legame("Annulla", colore = Color(0xFF201C20)) {
                togli(a.numero)
                a.annulla.invoke()
            }
        }
    }
}

/** Una voce in un elenco di scelte dentro un foglio. */
@Composable
fun Voce(nome: String, nota: String? = null, attiva: Boolean = true, azione: () -> Unit) {
    Column(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable(attiva, role = Role.Button, onClick = azione).padding(vertical = 12.dp),
        verticalArrangement = Arrangement.Center
    ) {
        Text(nome, fontSize = 17.sp, color = LocalTinte.current.inchiostro.copy(alpha = if (attiva) 1f else .45f))
        if (nota != null) Text(nota, fontSize = 13.sp, color = LocalTinte.current.tenue)
    }
}

@Composable
fun Pastiglia(testo: String, scelta: Boolean, tocca: () -> Unit) {
    val t = LocalTinte.current
    Box(
        Modifier.heightIn(min = 48.dp).clip(CircleShape)
            .background(if (scelta) t.accento.copy(alpha = .16f) else Color.Transparent)
            .border(1.5.dp, if (scelta) t.voce else t.riga, CircleShape)
            .toggleable(scelta, role = Role.Checkbox) { tocca() }
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center
    ) { Text(testo, style = titolo(16.sp), color = if (scelta) t.voce else t.inchiostro) }
}

private val TITOLI = Regex("^(contessa?|barone(ssa)?|don(na)?|dott(or|\\.)?(essa)?|suor|padre|fra|signor[ae]?|capitano|lord|lady|re|regina|principe(ssa)?)$", RegexOption.IGNORE_CASE)

/** «Contessa Elena Valenti» in scena è Elena. */
fun nomeCorto(nome: String): String {
    val p = nome.trim().split(Regex("\\s+"))
    return if (p.size > 1 && TITOLI.matches(p[0])) p[1] else p[0]
}

fun quanti(n: Int, uno: String, tanti: String) = "$n ${if (n == 1) uno else tanti}"

fun elenca(nomi: List<String>): String = when (nomi.size) {
    0 -> ""
    1 -> nomi[0]
    else -> nomi.dropLast(1).joinToString(", ") + " e " + nomi.last()
}
