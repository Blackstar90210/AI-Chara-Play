package it.lucamaiolini.aicharaplay.companion

import android.graphics.Color as ColoreAndroid
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK
import android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import android.hardware.biometrics.BiometricPrompt
import android.os.Bundle
import android.os.CancellationSignal
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import it.lucamaiolini.aicharaplay.companion.ui.Sipario
import it.lucamaiolini.aicharaplay.companion.ui.collega.CollegaScreen
import it.lucamaiolini.aicharaplay.companion.ui.comune.AvvisoInFondo
import it.lucamaiolini.aicharaplay.companion.ui.comune.Segni
import it.lucamaiolini.aicharaplay.companion.ui.libreria.LibreriaScreen
import it.lucamaiolini.aicharaplay.companion.ui.pc.PcScreen
import it.lucamaiolini.aicharaplay.companion.ui.scena.ScenaScreen
import it.lucamaiolini.aicharaplay.companion.ui.theme.AICharaPlayTheme
import it.lucamaiolini.aicharaplay.companion.ui.theme.Atmosfera
import it.lucamaiolini.aicharaplay.companion.ui.theme.LocalTinte
import it.lucamaiolini.aicharaplay.companion.ui.updates.UpdatesDialog

class MainActivity : ComponentActivity() {

    private val vm: CompanionViewModel by viewModels()
    private var chiedoImpronta = false

    /** Impronta, volto o blocco schermo: senza nessuno dei tre il sipario si riapre con un tocco. */
    private val haBlocco: Boolean
        get() = getSystemService(BiometricManager::class.java)
            .canAuthenticate(BIOMETRIC_WEAK or DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS

    private val protetta: Boolean get() = vm.ui.value.siparioAutomatico && haBlocco

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setRecentsScreenshotEnabled(false)
        if (vm.ui.value.nienteSchermate) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        if (vm.coperto && !protetta) vm.coperto = false
        setContent {
            val u by vm.ui.collectAsStateWithLifecycle()
            val notte = when (u.lettura.luce) { "giorno" -> false; "notte" -> true; else -> isSystemInDarkTheme() }
            val storia = if (u.vista == Vista.SCENA) u.storia else (u.storia?.takeIf { it.id !in u.nascosti } ?: u.storie.firstOrNull { it.id !in u.nascosti })
            val paginaInFondo = u.vista == Vista.SCENA && u.rete != Rete.NUOVO && !vm.coperto
            LaunchedEffect(notte, paginaInFondo) {
                val scura = SystemBarStyle.dark(ColoreAndroid.TRANSPARENT)
                enableEdgeToEdge(scura, if (paginaInFondo && !notte) SystemBarStyle.light(ColoreAndroid.TRANSPARENT, ColoreAndroid.TRANSPARENT) else scura)
            }
            LaunchedEffect(u.nienteSchermate) {
                if (u.nienteSchermate) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
                else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
            }
            AICharaPlayTheme(notte, Atmosfera.di(storia?.settings?.literaryStyle), u.lettura.serifFont) {
                // Sotto il sipario non resta disegnato nulla; testi in corso, fogli aperti e punto di lettura si ritrovano dopo.
                val ripostiglio = rememberSaveableStateHolder()
                if (vm.coperto) Sipario(protetta, ::riapri) else ripostiglio.SaveableStateProvider("tutto") { Tutto(u, vm, haBlocco) }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        if (vm.coperto && protetta) riapri()
        vm.tornaInPrimoPiano()
    }

    override fun onStop() {
        super.onStop()
        if (isChangingConfigurations) return
        vm.concludiCancellazioni()
        if (vm.ui.value.sessione != null && protetta) vm.coperto = true
    }

    private fun riapri() {
        if (!protetta) {
            vm.coperto = false
            return
        }
        if (chiedoImpronta) return
        chiedoImpronta = true
        BiometricPrompt.Builder(this)
            .setTitle("Riapri il sipario")
            .setAllowedAuthenticators(BIOMETRIC_WEAK or DEVICE_CREDENTIAL)
            .build()
            .authenticate(CancellationSignal(), mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) {
                    chiedoImpronta = false
                    vm.coperto = false
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) {
                    chiedoImpronta = false
                }
            })
    }
}

@Composable
private fun Tutto(u: Stato, vm: CompanionViewModel, haBlocco: Boolean) {
    val t = LocalTinte.current
    var aggiornamenti by rememberSaveable { mutableStateOf(false) }
    val scena = u.vista == Vista.SCENA && u.storia != null && u.storia.id !in u.nascosti
    if (u.rete != Rete.NUOVO && u.vista != Vista.LIBRERIA) BackHandler { vm.vai(Vista.LIBRERIA) }

    CompositionLocalProvider(LocalContentColor provides t.chiaro) {
        Box(Modifier.fillMaxSize().background(t.fondo)) {
            when {
                u.rete == Rete.NUOVO -> CollegaScreen(u, vm) { aggiornamenti = true }
                scena -> ScenaScreen(u, vm) { vm.coperto = true }
                else -> Column(Modifier.fillMaxSize()) {
                    if (u.vista == Vista.PC) PcScreen(u, vm, haBlocco, { aggiornamenti = true }, Modifier.weight(1f))
                    else LibreriaScreen(u, vm, Modifier.weight(1f))
                    Navigazione(u, vm)
                }
            }
            // Dietro orologio e batteria il testo che scorre non deve vedersi.
            if (!scena && u.rete != Rete.NUOVO) Box(
                Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).background(t.fondo.copy(alpha = if (u.vista == Vista.PC) 1f else .55f))
            )
            AvvisoInFondo(
                u.avviso, vm::togliAvviso,
                Modifier.align(Alignment.BottomCenter).navigationBarsPadding().imePadding().padding(bottom = if (scena) 118.dp else 76.dp)
            )
        }
    }
    if (aggiornamenti) {
        val a by vm.aggiornamenti.ui.collectAsStateWithLifecycle()
        UpdatesDialog(
            updateState = a,
            onDismiss = { aggiornamenti = false },
            onToggleIncludePrereleases = vm.aggiornamenti::setIncludePrereleases,
            onCheckUpdates = vm.aggiornamenti::checkForAppUpdates,
            onDownloadAndInstall = vm.aggiornamenti::downloadAndInstallAppUpdate,
            onCancelDownload = vm.aggiornamenti::cancelAppUpdateDownload,
            onInstallDownloaded = vm.aggiornamenti::installDownloadedAppUpdate,
            onOpenInstallPermissionSettings = vm.aggiornamenti::openInstallPermissionSettings
        )
    }
}

@Composable
private fun Navigazione(u: Stato, vm: CompanionViewModel) {
    val t = LocalTinte.current
    Row(
        Modifier.fillMaxWidth().background(lerp(t.fondo, Color.Black, .2f)).navigationBarsPadding().padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        listOf(Triple(Vista.LIBRERIA, "Libreria", Segni.Libreria), Triple(Vista.SCENA, "Scena", Segni.Scena), Triple(Vista.PC, "Il tuo PC", Segni.Pc)).forEach { (v, nome, segno) ->
            val si = if (v == Vista.LIBRERIA) u.vista != Vista.PC else u.vista == v
            Column(
                Modifier.weight(1f).heightIn(min = 58.dp)
                    .selectable(si, v != Vista.SCENA || u.storia != null, Role.Tab) { vm.vai(v) }
                    .alpha(if (si) 1f else .78f),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically)
            ) {
                Box(Modifier.width(58.dp).background(if (si) t.luce.copy(alpha = .26f) else Color.Transparent, CircleShape).padding(vertical = 3.dp), contentAlignment = Alignment.Center) {
                    Icon(segno, null)
                }
                Text(nome, fontSize = 13.sp, fontWeight = if (si) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
    }
}
