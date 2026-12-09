/* ==========================================================================
   AI Chara-Play v2.0 — Logica Interfaccia "Salotto Letterario" (Fase 1)
   Zero script inline, zero CDN, salvataggio preferenze locale.
   ========================================================================== */
(function (global, doc) {
  "use strict";

  var STORAGE_PREFIX = "acp_v2_";
  var FONT_SIZE_MIN = 15;
  var FONT_SIZE_MAX = 21;
  var NARROW_BREAKPOINT = 980;

  var STYLE_SAMPLES = {
    classico: {
      label: "Classico",
      banner: "Atmosfera letteraria equilibrata — dialoghi limpidi, ritmo disteso e descrizioni misurate.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Classico",
      initials: "EV",
      action1: "Scosta leggermente la tenda di velluto mentre la pioggia ticchetta sui vetri alti della biblioteca. Poi si volta verso di te con un sorriso calmo.",
      dialogue: "«Avevo il presentimento che saresti arrivato prima della mezzanotte. Accomodati pure: il fuoco ha appena ripreso vigore e questa pagina attende solo la tua prima battuta.»",
      action2: "Posa la penna stilografica sul taccuino aperto, lasciando lo spazio bianco pronto per il turno successivo.",
      explicitDialogue: "«Avevo il presentimento che non avresti saputo resistere fino a mezzanotte. Chiudi pure la porta dietro di te: qui dentro non c'è nessuno che possa interromperci.»"
    },
    gotico: {
      label: "Gotico",
      banner: "Atmosfera gotica — chiaroscuri netti, dettagli sensoriali intensi e tensione sospesa.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Gotico",
      initials: "EV",
      action1: "La fiamma del candelabro trema lungo gli scaffali scuri, disegnando ombre lunghe sul pavimento di pietra mentre Elena inclina appena il capo.",
      dialogue: "«Ogni casa custodisce una voce che riaffiora soltanto quando il vento cambia. Hai sentito anche tu il passo lungo la galleria, oppure sei venuto a risvegliare ciò che dorme qui dentro?»",
      action2: "Le sue dita sfiorano la rilegatura consumata del diario, in attesa della tua risposta.",
      explicitDialogue: "«Le ombre di questa sala perdonano tutto, tranne l'esitazione. Avvicinati alla luce del camino e dimmi esattamente che cosa sei venuto a cercare stanotte.»"
    },
    noir: {
      label: "Noir",
      banner: "Atmosfera noir — frasi asciutte, ritmo teso, sottotesto tagliente e luci notturne.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Noir",
      initials: "EV",
      action1: "Spegne la lampada da tavolo lasciando filtrare solo il bagliore ambrato della strada bagnata attraverso le veneziane.",
      dialogue: "«Non mi raccontare che sei passato di qui per caso. A quest'ora chi bussa alla mia porta ha già deciso da che parte stare… o sta cercando qualcuno che gli copra le spalle.»",
      action2: "Fa scivolare una cartellina chiusa sul bordo della scrivania senza staccarti gli occhi di dosso.",
      explicitDialogue: "«Niente giri di parole stanotte. Hai attraversato metà città sotto la pioggia solo per trovarmi sveglia: adesso vedi di non sprecare il tempo di nessuno dei due.»"
    },
    fantasy: {
      label: "Fantasy",
      banner: "Atmosfera fantasy — respiro evocativo, senso di meraviglia e cura per il mondo narrativo.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Fantasy",
      initials: "EV",
      action1: "Un filo di polvere dorata si solleva dalla mappa stellare distesa sul tavolo di quercia, illuminando i confini delle terre ancora inesplorate.",
      dialogue: "«I sigilli della torre hanno risposto al tuo arrivo, viaggiatore. Se hai percorso le strade d'inverno fino a questo salotto, significa che l'accordo tra le nostre casate sta per ricominciare.»",
      action2: "Solleva una lanterna d'ottone e indica il passaggio inciso nella pietra.",
      explicitDialogue: "«I giuramenti della corte restano fuori da questa soglia. Stanotte non siamo né emissari né custodi: siamo solo due anime chiuse nella torre prima dell'alba.»"
    },
    intimista: {
      label: "Intimista",
      banner: "Atmosfera intimista — attenzione ai silenzi, agli sguardi e alle sfumature emotive.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Intimista",
      initials: "EV",
      action1: "Stringe fra le mani la tazza di tè ancora caldo, osservando per un istante la luce soffusa posarsi sul bordo del tavolo prima di cercare il tuo sguardo.",
      dialogue: "«È strano come certe stanze sembrino cambiare respiro appena entra la persona giusta. Non c'è fretta di spiegare nulla: restiamo un momento qui e lasciamo che la storia trovi il suo ritmo.»",
      action2: "Si sposta leggermente sul divano di velluto per farti spazio accanto a sé.",
      explicitDialogue: "«Non serve dire altro, davvero. Resta qui vicino: è da tutta la sera che aspettavo il momento in cui il resto del mondo smettesse di fare rumore.»"
    },
    contemporaneo: {
      label: "Contemporaneo",
      banner: "Atmosfera contemporanea — italiano vivo, diretto e naturale, con dialoghi brillanti.",
      character: "Elena Valeri",
      role: "Personaggio · Stile Contemporaneo",
      initials: "EV",
      action1: "Chiude il portatile con un gesto secco, poggia i gomiti sul bancone di legno e ti lancia un'occhiata complice sopra gli occhiali.",
      dialogue: "«Puntuale al secondo, come sempre. Ho già preparato tutto per la nuova scena: dimmi tu da dove vuoi iniziare, io ti seguo a ruota.»",
      action2: "Tamburella distrattamente le dita sul tavolo, pronta a cogliere la prima battuta.",
      explicitDialogue: "«Finalmente sei arrivato. Metti il telefono in silenzioso e vieni qui: per il resto della serata non voglio distrazioni di nessun tipo.»"
    }
  };

  var state = {
    theme: "dark",
    font: "serif",
    fontSize: 17,
    explicit: false,
    style: "classico",
    activeTab: "storie",
    leftCollapsed: false,
    rightCollapsed: false,
    isMaximized: false
  };

  function readStorage(key, fallback) {
    try {
      var val = global.localStorage.getItem(STORAGE_PREFIX + key);
      return val === null ? fallback : val;
    } catch (_err) {
      return fallback;
    }
  }

  function writeStorage(key, value) {
    try {
      global.localStorage.setItem(STORAGE_PREFIX + key, String(value));
    } catch (_err) {
      // Ignora silenziosamente se localStorage non disponibile
    }
  }

  function hasOwn(obj, key) {
    return typeof key === "string" && Object.prototype.hasOwnProperty.call(obj, key);
  }

  function loadPreferences() {
    var savedTheme = readStorage("theme", "dark");
    state.theme = savedTheme === "light" ? "light" : "dark";

    var savedFont = readStorage("font", "serif");
    state.font = savedFont === "sans" ? "sans" : "serif";

    var savedSize = parseInt(readStorage("font_size", "17"), 10);
    if (!isNaN(savedSize) && savedSize >= FONT_SIZE_MIN && savedSize <= FONT_SIZE_MAX) {
      state.fontSize = savedSize;
    }

    state.explicit = readStorage("explicit", "false") === "true";

    var savedStyle = readStorage("style", "classico");
    state.style = hasOwn(STYLE_SAMPLES, savedStyle) ? savedStyle : "classico";

    state.leftCollapsed = readStorage("left_collapsed", "false") === "true";
    state.rightCollapsed = readStorage("right_collapsed", "false") === "true";
  }

  function byId(id) {
    return doc.getElementById(id);
  }

  function setText(id, text) {
    var el = byId(id);
    if (el) {
      el.textContent = text;
    }
  }

  function showToast(message) {
    var container = byId("toastContainer");
    if (!container) {
      return;
    }
    var toast = doc.createElement("div");
    toast.className = "toast";
    toast.setAttribute("role", "status");
    toast.textContent = message;
    container.appendChild(toast);

    setTimeout(function () {
      if (toast.parentNode) {
        toast.parentNode.removeChild(toast);
      }
    }, 2600);
  }

  function applyThemeAndTypography() {
    doc.body.setAttribute("data-theme", state.theme);
    doc.body.setAttribute("data-font", state.font);
    doc.body.setAttribute("data-font-size", String(state.fontSize));
    doc.body.setAttribute("data-explicit", state.explicit ? "true" : "false");

    var btnDark = byId("btnThemeDark");
    var btnLight = byId("btnThemeLight");
    if (btnDark && btnLight) {
      btnDark.classList.toggle("active", state.theme === "dark");
      btnLight.classList.toggle("active", state.theme === "light");
      btnDark.setAttribute("aria-pressed", String(state.theme === "dark"));
      btnLight.setAttribute("aria-pressed", String(state.theme === "light"));
    }

    var btnSerif = byId("btnFontSerif");
    var btnSans = byId("btnFontSans");
    if (btnSerif && btnSans) {
      btnSerif.classList.toggle("active", state.font === "serif");
      btnSans.classList.toggle("active", state.font === "sans");
      btnSerif.setAttribute("aria-pressed", String(state.font === "serif"));
      btnSans.setAttribute("aria-pressed", String(state.font === "sans"));
    }

    setText("fontSizeReadout", state.fontSize + "px");
    var btnDec = byId("btnFontDec");
    var btnInc = byId("btnFontInc");
    if (btnDec) {
      btnDec.disabled = state.fontSize <= FONT_SIZE_MIN;
    }
    if (btnInc) {
      btnInc.disabled = state.fontSize >= FONT_SIZE_MAX;
    }

    var explicitToggle = byId("toggleExplicit");
    if (explicitToggle) {
      explicitToggle.checked = state.explicit;
    }
    setText("explicitStateText", state.explicit ? "Attiva (accento bordeaux)" : "Disattivata (accento oro)");
    setText(
      "explicitHelpText",
      state.explicit
        ? "Modalità adulta attiva: nella Fase 3 l'AI Attore e il Regista adotteranno i paletti narrativi espliciti senza censure."
        : "Modalità standard: tono narrativo letterario classico. Puoi commutarla in qualsiasi momento."
    );

    var explicitPill = byId("headerExplicitPill");
    if (explicitPill) {
      explicitPill.textContent = state.explicit ? "Esplicito ON" : "Esplicito OFF";
      explicitPill.classList.toggle("pill-accent", state.explicit);
    }

    var explicitCard = byId("cardExplicit");
    if (explicitCard) {
      explicitCard.classList.toggle("panel-card-explicit", state.explicit);
    }

    updateNarrativePreview();
  }

  function updateNarrativePreview() {
    var sample = hasOwn(STYLE_SAMPLES, state.style) ? STYLE_SAMPLES[state.style] : STYLE_SAMPLES.classico;

    var chips = doc.querySelectorAll("[data-style-option]");
    for (var i = 0; i < chips.length; i += 1) {
      var chip = chips[i];
      var isSelected = chip.getAttribute("data-style-option") === state.style;
      chip.classList.toggle("active", isSelected);
      chip.setAttribute("aria-pressed", String(isSelected));
    }

    setText("previewStyleBadge", "Stile: " + sample.label);
    setText("previewBannerText", sample.banner);
    setText("previewCharInitials", sample.initials);
    setText("previewCharName", sample.character);
    setText("previewCharRole", sample.role);
    setText("previewAction1", sample.action1);
    setText("previewDialogue", state.explicit ? sample.explicitDialogue : sample.dialogue);
    setText("previewAction2", sample.action2);
    setText(
      "previewTypographyMeta",
      (state.theme === "dark" ? "Tema Scuro" : "Tema Chiaro") +
        " · " +
        (state.font === "serif" ? "Serif" : "Sans-serif") +
        " " +
        state.fontSize +
        "px"
    );
  }

  function isNarrowViewport() {
    return global.innerWidth <= NARROW_BREAKPOINT;
  }

  function applySidebars() {
    var left = byId("sidebarLeft");
    var right = byId("sidebarRight");
    var backdrop = byId("drawerBackdrop");
    var btnLeft = byId("btnToggleLeft");
    var btnRight = byId("btnToggleRight");

    if (!left || !right) {
      return;
    }

    if (isNarrowViewport()) {
      left.classList.remove("collapsed");
      right.classList.remove("collapsed");
      var anyOpen = left.classList.contains("drawer-open") || right.classList.contains("drawer-open");
      if (backdrop) {
        backdrop.classList.toggle("open", anyOpen);
      }
      if (btnLeft) {
        btnLeft.setAttribute("aria-expanded", String(left.classList.contains("drawer-open")));
      }
      if (btnRight) {
        btnRight.setAttribute("aria-expanded", String(right.classList.contains("drawer-open")));
      }
    } else {
      left.classList.remove("drawer-open");
      right.classList.remove("drawer-open");
      if (backdrop) {
        backdrop.classList.remove("open");
      }
      left.classList.toggle("collapsed", state.leftCollapsed);
      right.classList.toggle("collapsed", state.rightCollapsed);
      if (btnLeft) {
        btnLeft.setAttribute("aria-expanded", String(!state.leftCollapsed));
      }
      if (btnRight) {
        btnRight.setAttribute("aria-expanded", String(!state.rightCollapsed));
      }
    }
  }

  function toggleSidebar(side) {
    var left = byId("sidebarLeft");
    var right = byId("sidebarRight");
    if (!left || !right) {
      return;
    }

    if (isNarrowViewport()) {
      if (side === "left") {
        var openLeft = !left.classList.contains("drawer-open");
        right.classList.remove("drawer-open");
        left.classList.toggle("drawer-open", openLeft);
      } else {
        var openRight = !right.classList.contains("drawer-open");
        left.classList.remove("drawer-open");
        right.classList.toggle("drawer-open", openRight);
      }
    } else {
      if (side === "left") {
        state.leftCollapsed = !state.leftCollapsed;
        writeStorage("left_collapsed", state.leftCollapsed);
      } else {
        state.rightCollapsed = !state.rightCollapsed;
        writeStorage("right_collapsed", state.rightCollapsed);
      }
    }
    applySidebars();
  }

  function closeDrawers() {
    var left = byId("sidebarLeft");
    var right = byId("sidebarRight");
    if (left) {
      left.classList.remove("drawer-open");
    }
    if (right) {
      right.classList.remove("drawer-open");
    }
    applySidebars();
  }

  function setArchiveTab(tabName) {
    state.activeTab = tabName;
    var buttons = doc.querySelectorAll("[data-archive-tab]");
    for (var i = 0; i < buttons.length; i += 1) {
      var btn = buttons[i];
      var active = btn.getAttribute("data-archive-tab") === tabName;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", String(active));
    }

    var panels = doc.querySelectorAll("[data-archive-panel]");
    for (var j = 0; j < panels.length; j += 1) {
      var panel = panels[j];
      panel.classList.toggle("active", panel.getAttribute("data-archive-panel") === tabName);
    }
  }

  function updateMaximizeButtonUI(maximized) {
    state.isMaximized = Boolean(maximized);
    doc.body.classList.toggle("window-maximized", state.isMaximized);

    var iconMax = byId("iconWinMax");
    var iconRestore = byId("iconWinRestore");
    var btnMax = byId("btnWinMaximize");

    if (iconMax) {
      iconMax.classList.toggle("win-ctrl-icon-hidden", state.isMaximized);
    }
    if (iconRestore) {
      iconRestore.classList.toggle("win-ctrl-icon-hidden", !state.isMaximized);
    }
    if (btnMax) {
      var label = state.isMaximized ? "Ripristina finestra" : "Ingrandisci finestra";
      btnMax.setAttribute("title", label);
      btnMax.setAttribute("aria-label", label);
    }
  }

  async function syncMaximizedState() {
    if (!global.CharaTauri) {
      return;
    }
    var maximized = await global.CharaTauri.windowIsMaximized();
    updateMaximizeButtonUI(maximized);
  }

  function formatRam(ramMb) {
    if (!ramMb || ramMb <= 0) {
      return "Rilevata all'avvio .exe";
    }
    var gb = ramMb / 1024;
    if (gb >= 10) {
      return Math.round(gb) + " GB RAM";
    }
    return gb.toFixed(1) + " GB RAM";
  }

  function formatOs(osName) {
    if (!osName) {
      return "Windows";
    }
    var raw = String(osName).trim();
    var lower = raw.toLowerCase();
    if (lower === "windows x86_64" || lower === "windows x64" || lower === "win64") {
      return "Windows (64 bit)";
    }
    if (lower === "windows aarch64" || lower === "windows arm64") {
      return "Windows (ARM64)";
    }
    if (lower === "windows") {
      return "Windows";
    }
    return raw;
  }

  function formatRuntimeMode(mode) {
    var labels = {
      "tauri-native-portable": "App desktop nativa portatile",
      "preview-browser": "Anteprima browser"
    };
    if (!mode) {
      return "";
    }
    var key = String(mode).trim();
    return hasOwn(labels, key) ? labels[key] : key;
  }

  function formatAiStatus(status) {
    var labels = {
      standby: "In attesa · Collegamento nella Fase 3",
      not_configured: "Non configurato · Collegamento nella Fase 3",
      disabled: "Disattivato nelle preferenze",
      ready: "Pronto all'uso",
      running: "Attivo"
    };
    if (!status) {
      return "In attesa · Collegamento nella Fase 3";
    }
    var raw = String(status).trim();
    var normalized = raw.toLowerCase();
    return hasOwn(labels, normalized) ? labels[normalized] : raw;
  }

  function renderAppInfo(info) {
    var version = info && info.version ? String(info.version) : "2.0.0-alpha.1";
    var versionLabel = version.charAt(0) === "v" ? version : "v" + version;
    var isNative = Boolean(info && !info._is_fallback && global.CharaTauri && global.CharaTauri.isTauriRuntime());

    setText("versionBadge", versionLabel);
    setText("diagVersion", versionLabel + (info && info.phase ? " · " + info.phase : ""));

    setText("nativeIndicatorText", isNative ? "Finestra Nativa Windows" : "Anteprima Browser");
    setText("storyWindowState", isNative ? "Finestra Nativa Windows (Tauri v2)" : "Modalità Anteprima Browser");

    var nativeDot = byId("nativeIndicatorDot");
    if (nativeDot) {
      nativeDot.className = isNative ? "dot dot-ok" : "dot dot-warn";
    }

    setText("diagPortableRoot", (info && info.portable_root) || "Non disponibile");

    var paths = (info && info.paths) || {};
    setText("pathDataDir", paths.data_dir || "./data");
    setText("pathModelsDir", paths.models_dir || "./models");
    setText("pathRuntimeDir", paths.runtime_dir || "./runtime");
    setText("pathWebviewDir", paths.webview_data_dir || "./data/webview2");

    var hw = (info && info.hardware) || {};
    var threadsText = hw.cpu_threads && hw.cpu_threads > 0 ? hw.cpu_threads + " thread CPU" : "CPU rilevata all'avvio .exe";
    var ramText = formatRam(hw.ram_total_mb);
    setText("diagHardware", threadsText + " · " + ramText);
    var modeText = formatRuntimeMode(info && info.runtime_mode);
    setText("diagOs", formatOs(hw.os) + (modeText ? " · " + modeText : ""));

    // Rilevamento database V1 legacy (sia nella diagnostica centrale sia nell'Archivio sinistro)
    var legacyDetected = Boolean(info && info.legacy_db_detected);
    var legacyName = info && info.legacy_db_name ? String(info.legacy_db_name) : "ai_chara_play.db";

    if (legacyDetected) {
      setText("diagLegacyStatus", "Trovato archivio V1 (" + legacyName + ") — pronto per la migrazione in Fase 2");
      setText("archiveMigrationTitle", "Database V1 rilevato");
      setText(
        "archiveMigrationDesc",
        "È stato individuato «" +
          legacyName +
          "» nella cartella data/. In Fase 2 potrai importare storie, personaggi e memorie senza perdere nulla."
      );
    } else {
      setText("diagLegacyStatus", "Nessun database V1 in data/ — nuova installazione pulita (migrazione pronta per Fase 2)");
      setText("archiveMigrationTitle", "Archivio V1 non ancora presente");
      setText(
        "archiveMigrationDesc",
        "Quando copierai un database precedente (ai_chara_play.db o project_master.db) nella cartella data/, verrà rilevato automaticamente per la Fase 2."
      );
    }

    var migrationCard = byId("archiveMigrationCard");
    if (migrationCard) {
      migrationCard.classList.toggle("detected", legacyDetected);
    }
    var migrationDot = byId("archiveMigrationDot");
    if (migrationDot) {
      migrationDot.className = legacyDetected ? "dot dot-ok" : "dot dot-warn";
    }

    // Schede Doppia AI Locale
    var dualAi = (info && info.dual_ai) || {};
    setText("actorDevice", dualAi.actor_device || "GPU CUDA — 16 GB VRAM");
    setText("actorStatus", formatAiStatus(dualAi.actor_status));

    setText("directorDevice", dualAi.director_device || "CPU + RAM — 32 GB RAM");
    var directorText = formatAiStatus(dualAi.director_status);
    if (dualAi.director_enabled === false) {
      directorText = "Disattivato nelle preferenze (Fase 3)";
    }
    setText("directorStatus", directorText);
  }

  function bindWindowControls() {
    var btnMin = byId("btnWinMinimize");
    var btnMax = byId("btnWinMaximize");
    var btnClose = byId("btnWinClose");

    if (btnMin) {
      btnMin.addEventListener("click", function () {
        if (global.CharaTauri) {
          global.CharaTauri.windowMinimize();
        }
      });
    }

    if (btnMax) {
      btnMax.addEventListener("click", async function () {
        if (!global.CharaTauri) {
          return;
        }
        var nowMax = await global.CharaTauri.windowToggleMaximize();
        updateMaximizeButtonUI(nowMax);
      });
    }

    if (btnClose) {
      btnClose.addEventListener("click", function () {
        if (global.CharaTauri) {
          global.CharaTauri.windowClose();
        }
      });
    }

    if (global.CharaTauri) {
      global.CharaTauri.onWindowResized(function () {
        syncMaximizedState();
        applySidebars();
      });
    }
  }

  function bindUIEvents() {
    // Colonne richiudibili
    var btnLeft = byId("btnToggleLeft");
    var btnRight = byId("btnToggleRight");
    var backdrop = byId("drawerBackdrop");

    if (btnLeft) {
      btnLeft.addEventListener("click", function () {
        toggleSidebar("left");
      });
    }

    if (btnRight) {
      btnRight.addEventListener("click", function () {
        toggleSidebar("right");
      });
    }

    if (backdrop) {
      backdrop.addEventListener("click", closeDrawers);
    }

    doc.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape") {
        closeDrawers();
      }
    });

    // Tab Archivio
    var archiveTabs = doc.querySelectorAll("[data-archive-tab]");
    for (var i = 0; i < archiveTabs.length; i += 1) {
      archiveTabs[i].addEventListener("click", function (ev) {
        var target = ev.currentTarget.getAttribute("data-archive-tab");
        if (target) {
          setArchiveTab(target);
        }
      });
    }

    // Switch Modalità Esplicita
    var toggleExplicit = byId("toggleExplicit");
    if (toggleExplicit) {
      toggleExplicit.addEventListener("change", function (ev) {
        state.explicit = Boolean(ev.currentTarget.checked);
        writeStorage("explicit", state.explicit);
        applyThemeAndTypography();
        showToast(state.explicit ? "Modalità Esplicita attivata (accento bordeaux)" : "Modalità Esplicita disattivata (accento oro)");
      });
    }

    // Selettore Stile Letterario
    var styleChips = doc.querySelectorAll("[data-style-option]");
    for (var j = 0; j < styleChips.length; j += 1) {
      styleChips[j].addEventListener("click", function (ev) {
        var styleKey = ev.currentTarget.getAttribute("data-style-option");
        if (hasOwn(STYLE_SAMPLES, styleKey)) {
          state.style = styleKey;
          writeStorage("style", state.style);
          updateNarrativePreview();
          showToast("Stile narrativo impostato su " + STYLE_SAMPLES[styleKey].label);
        }
      });
    }

    // Tema Scuro / Chiaro
    var btnDark = byId("btnThemeDark");
    var btnLight = byId("btnThemeLight");
    if (btnDark) {
      btnDark.addEventListener("click", function () {
        state.theme = "dark";
        writeStorage("theme", "dark");
        applyThemeAndTypography();
      });
    }
    if (btnLight) {
      btnLight.addEventListener("click", function () {
        state.theme = "light";
        writeStorage("theme", "light");
        applyThemeAndTypography();
      });
    }

    // Font Serif / Sans
    var btnSerif = byId("btnFontSerif");
    var btnSans = byId("btnFontSans");
    if (btnSerif) {
      btnSerif.addEventListener("click", function () {
        state.font = "serif";
        writeStorage("font", "serif");
        applyThemeAndTypography();
      });
    }
    if (btnSans) {
      btnSans.addEventListener("click", function () {
        state.font = "sans";
        writeStorage("font", "sans");
        applyThemeAndTypography();
      });
    }

    // Dimensione carattere A- / A+
    var btnDec = byId("btnFontDec");
    var btnInc = byId("btnFontInc");
    if (btnDec) {
      btnDec.addEventListener("click", function () {
        if (state.fontSize > FONT_SIZE_MIN) {
          state.fontSize -= 1;
          writeStorage("font_size", state.fontSize);
          applyThemeAndTypography();
        }
      });
    }
    if (btnInc) {
      btnInc.addEventListener("click", function () {
        if (state.fontSize < FONT_SIZE_MAX) {
          state.fontSize += 1;
          writeStorage("font_size", state.fontSize);
          applyThemeAndTypography();
        }
      });
    }

    // Pulsanti rapidi apertura cartelle portatili
    var folderButtons = doc.querySelectorAll("[data-open-folder]");
    var folderLabels = {
      data: "Cartella dati (data/)",
      models: "Cartella modelli (models/)",
      runtime: "Cartella motore (runtime/)",
      root: "Cartella principale portatile"
    };
    for (var k = 0; k < folderButtons.length; k += 1) {
      folderButtons[k].addEventListener("click", async function (ev) {
        var kind = ev.currentTarget.getAttribute("data-open-folder") || "root";
        if (!global.CharaTauri) {
          return;
        }
        var res = await global.CharaTauri.openPortableFolder(kind);
        if (res && res.ok) {
          var label = hasOwn(folderLabels, kind) ? folderLabels[kind] : kind;
          showToast("Aperta: " + label);
        } else if (res && res.fallback) {
          showToast("Disponibile nell'eseguibile nativo AI-Chara-Play.exe");
        } else {
          showToast(res && res.error ? res.error : "Impossibile aprire la cartella richiesta");
        }
      });
    }
  }

  async function init() {
    loadPreferences();
    applyThemeAndTypography();
    setArchiveTab(state.activeTab);
    applySidebars();
    bindWindowControls();
    bindUIEvents();

    if (global.CharaTauri) {
      var info = await global.CharaTauri.getAppInfo();
      renderAppInfo(info);
      await syncMaximizedState();
    }
  }

  if (doc.readyState === "loading") {
    doc.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})(window, document);
