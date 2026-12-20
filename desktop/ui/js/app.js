/* ==========================================================================
   AI Chara-Play v2.0 — Controller "Salotto Letterario" (Fase 3+4)
   Persistenza SQLite + Gestore Modelli .gguf + Doppia AI Streaming via Tauri IPC
   Rendering DOM puro conforme a CSP rigorosa (zero innerHTML / style= / eval).
   ========================================================================== */
(function (global, doc) {
  "use strict";

  var FONT_SIZE_UI_MIN = 14;
  var FONT_SIZE_UI_MAX = 22;
  var FONT_SIZE_SAFE_MIN = 12;
  var FONT_SIZE_SAFE_MAX = 28;
  var NARROW_BREAKPOINT = 980;
  var LEGACY_STORAGE_PREFIX = "acp_v2_";
  var SIM_MODE_STORAGE_KEY = "acp_v2_simulation_mode";

  var LITERARY_STYLES = [
    {
      id: "classico",
      label: "Classico",
      hint: "Prosa elegante, ritmo posato, lessico colto e descrizioni atmosferiche."
    },
    {
      id: "gotico",
      label: "Gotico",
      hint: "Luci fioche, ombre, tensione psicologica e dettagli sensoriali carichi di mistero."
    },
    {
      id: "noir",
      label: "Noir",
      hint: "Frasi asciutte, dialoghi taglienti, pioggia, segreti e cinismo misurato."
    },
    {
      id: "fantasy_epico",
      label: "Fantasy Epico",
      hint: "Tono solenne, senso del mondo, giuramenti antichi e descrizioni evocative."
    },
    {
      id: "intimista",
      label: "Intimista",
      hint: "Focus su sguardi, silenzi, sfumature emotive e ritmo ravvicinato."
    },
    {
      id: "contemporaneo",
      label: "Contemporaneo",
      hint: "Italiano naturale e moderno, dialoghi spontanei e diretti."
    },
    {
      id: "erotico",
      label: "Erotico",
      hint: "Tensione sensuale, desiderio che cresce, pelle, respiro e sguardi. L'esplicitezza resta regolata dall'interruttore Modalità Esplicita."
    },
    {
      id: "personalizzato",
      label: "Personalizzato",
      hint: "Usa le tue istruzioni di stile scritte a mano nel riquadro sotto."
    }
  ];

  var state = {
    appInfo: null,
    migration: null,
    preferences: {
      theme: "dark",
      font_family: "serif",
      font_size_px: 17,
      line_height: 1.75,
      left_collapsed: false,
      right_collapsed: false,
      active_story_id: null
    },
    directorEnabled: true,
    personas: [],
    characters: [],
    scenarios: [],
    stories: [],
    activeStoryId: null,
    activeStory: null,
    composerTargetCharId: "",
    archiveTab: "storie",
    rightTab: "regia",
    editingMsgId: null,
    lastScrollAnchorMsgId: null,
    pendingScrollToBottom: false,
    autoFollowBottom: false,
    lastAppliedBottomScrollTop: 0,
    isBusy: false,
    regeneratingMemory: false,
    isMaximized: false,
    runtimeStatus: null,
    runtimeInstallProgress: null,
    isUninstallingRuntime: false,
    models: [],
    modelsFilter: "all",
    modelDownloads: {},
    deletingModelIds: {},
    startingRoles: {
      actor: false,
      director: false,
      vision: false
    },
    activatingModelKey: null,
    importForm: {
      filePath: "",
      mmprojPath: "",
      role: "actor",
      displayName: ""
    },
    visionProgressCallback: null,
    visionPanelRefreshCallback: null,
    simulationMode: false,
    actorNeedsSetupAlert: false,
    streaming: null,
    streamCompleted: false,
    pendingSendDraft: null,
    pendingRegenMessageId: null,
    directorStreamStatus: null,
    lastLoreEvent: null,
    loreExtractingMsgId: null,
    updateState: {
      updatesInfo: null,
      isChecking: false,
      githubJob: null,
      localZipPath: "",
      localInspection: null,
      isInspectingZip: false,
      isApplying: false,
      applyingMessage: "",
      errorMsg: ""
    },
    chatImport: {
      selectedPath: "",
      selectedFilename: "",
      exportsList: [],
      isLoadingExports: false,
      isInspecting: false,
      isImporting: false,
      inspection: null,
      speakerRoles: {},
      selectedCharIds: [],
      errorMsg: ""
    },
    lanStatus: null,
    lanBusy: false,
    lanManualPortDraft: "8780",
    lanCustomPinDraft: "",
    lanErrorMsg: "",
    eventsBound: false,
    editorSubmitHandler: null,
    editorDeleteHandler: null,
    confirmHandler: null
  };

  function api() {
    return global.CharaTauri;
  }

  function byId(id) {
    return doc.getElementById(id);
  }

  function setText(id, text) {
    var node = byId(id);
    if (node) {
      node.textContent = text == null ? "" : String(text);
    }
  }

  function clearNode(node) {
    while (node && node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function el(tag, options, children) {
    var node = doc.createElement(tag);
    var opts = options || {};
    if (opts.className) {
      node.className = opts.className;
    }
    if (opts.id) {
      node.id = opts.id;
    }
    if (opts.text !== undefined) {
      node.textContent = String(opts.text);
    }
    if (opts.type) {
      node.type = opts.type;
    }
    if (opts.value !== undefined) {
      node.value = String(opts.value);
    }
    if (opts.placeholder !== undefined) {
      node.placeholder = String(opts.placeholder);
    }
    if (opts.rows !== undefined) {
      node.rows = opts.rows;
    }
    if (opts.title !== undefined) {
      node.title = String(opts.title);
    }
    if (opts.htmlFor !== undefined) {
      node.htmlFor = String(opts.htmlFor);
    }
    if (opts.name !== undefined) {
      node.name = String(opts.name);
    }
    if (opts.checked !== undefined) {
      node.checked = Boolean(opts.checked);
    }
    if (opts.disabled !== undefined) {
      node.disabled = Boolean(opts.disabled);
    }
    if (opts.required !== undefined) {
      node.required = Boolean(opts.required);
    }
    if (opts.selected !== undefined) {
      node.selected = Boolean(opts.selected);
    }
    if (opts.attrs) {
      Object.keys(opts.attrs).forEach(function (attrName) {
        if (attrName.toLowerCase() !== "style" && attrName.toLowerCase().indexOf("on") !== 0) {
          node.setAttribute(attrName, String(opts.attrs[attrName]));
        }
      });
    }
    if (opts.onClick) {
      node.addEventListener("click", opts.onClick);
    }
    if (opts.onChange) {
      node.addEventListener("change", opts.onChange);
    }
    if (Array.isArray(children)) {
      children.forEach(function (child) {
        if (child !== null && child !== undefined) {
          if (typeof child === "string") {
            node.appendChild(doc.createTextNode(child));
          } else {
            node.appendChild(child);
          }
        }
      });
    }
    return node;
  }

  function validateHexColor(raw, fallbackHex) {
    var candidate = typeof raw === "string" ? raw.trim() : "";
    if (/^#[0-9A-Fa-f]{6}$/.test(candidate)) {
      return candidate;
    }
    return fallbackHex || "#D4A359";
  }

  function applyAvatarAccent(avatarNode, hexColor, fallbackHex) {
    var safeHex = validateHexColor(hexColor, fallbackHex);
    avatarNode.classList.add("avatar-accented");
    avatarNode.style.backgroundColor = safeHex;
  }

  function normalizeStyleKey(raw) {
    var val = typeof raw === "string" ? raw.trim().toLowerCase() : "";
    if (val === "fantasy") {
      return "fantasy_epico";
    }
    var found = LITERARY_STYLES.some(function (s) { return s.id === val; });
    return found ? val : "gotico";
  }

  function getStyleMeta(styleId) {
    var normalized = normalizeStyleKey(styleId);
    return LITERARY_STYLES.find(function (s) { return s.id === normalized; }) || LITERARY_STYLES[1];
  }

  function showToast(message) {
    var container = byId("toastContainer");
    if (!container || !message) {
      return;
    }
    var toast = el("div", {
      className: "toast",
      text: String(message),
      attrs: { role: "status" }
    });
    container.appendChild(toast);
    setTimeout(function () {
      if (toast.parentNode) {
        toast.parentNode.removeChild(toast);
      }
    }, 3200);
  }

  function getErrorMessage(err) {
    if (typeof err === "string" && err.trim()) {
      return err;
    }
    if (err && typeof err.message === "string" && err.message.trim()) {
      return err.message;
    }
    return "Si è verificato un errore imprevisto.";
  }

  function clampInt(value, minVal, maxVal, fallback) {
    var parsed = parseInt(value, 10);
    if (isNaN(parsed)) {
      return fallback;
    }
    return Math.min(maxVal, Math.max(minVal, parsed));
  }

  function lineHeightToken(lh) {
    var num = Number(lh);
    if (isNaN(num)) {
      return "18";
    }
    var clamped = Math.min(2.4, Math.max(1.2, num));
    return String(Math.round(clamped * 10));
  }

  function readLegacyPhase1Style() {
    try {
      var val = global.localStorage.getItem(LEGACY_STORAGE_PREFIX + "style");
      if (val === "fantasy") {
        global.localStorage.setItem(LEGACY_STORAGE_PREFIX + "style", "fantasy_epico");
        return "fantasy_epico";
      }
      return val;
    } catch (_err) {
      return null;
    }
  }

  function loadSimulationPreference() {
    try {
      return global.localStorage.getItem(SIM_MODE_STORAGE_KEY) === "true";
    } catch (_err) {
      return false;
    }
  }

  function saveSimulationPreference(enabled) {
    try {
      global.localStorage.setItem(SIM_MODE_STORAGE_KEY, enabled ? "true" : "false");
    } catch (_err) {
      // Ignora errori storage in contesti ristretti
    }
  }

  function getDualAiState() {
    var base = Object.assign({}, (state.appInfo && state.appInfo.dual_ai) || {});
    if (state.startingRoles && state.startingRoles.actor && base.actor_status !== "ready") {
      base.actor_status = "starting";
      base.actor_status_message = "Caricamento modello in GPU VRAM in corso…";
    }
    if (state.startingRoles && state.startingRoles.director && base.director_status !== "ready") {
      base.director_status = "starting";
      base.director_status_message = "Caricamento modello in RAM/CPU in corso…";
    }
    return base;
  }

  function makeSpinnerNodes(label) {
    return [
      el("span", { className: "btn-spinner", attrs: { "aria-hidden": "true" } }),
      doc.createTextNode(label)
    ];
  }

  function isActorReady() {
    return getDualAiState().actor_status === "ready";
  }

  function isDirectorReady() {
    var dual = getDualAiState();
    return Boolean(state.directorEnabled && dual.director_enabled !== false && dual.director_status === "ready");
  }

  function isDualAiReady() {
    return isActorReady() && isDirectorReady();
  }

  function getMissingAiRolesText(actorReady, directorReady) {
    if (!actorReady && !directorReady) {
      return "sia l'AI Attore (GPU VRAM) sia l'AI Regista (CPU/RAM)";
    }
    if (!actorReady) {
      return "l'AI Attore (GPU VRAM)";
    }
    return "l'AI Regista (CPU/RAM)";
  }

  function updateAiNotReadyUI() {
    var dual = getDualAiState();
    var actorReady = isActorReady();
    var directorReady = isDirectorReady();
    var actorStarting = Boolean(state.startingRoles.actor || dual.actor_status === "starting");
    var directorStarting = Boolean(state.startingRoles.director || dual.director_status === "starting");
    var bothReady = actorReady && directorReady;
    var showAlert = Boolean(state.actorNeedsSetupAlert && !bothReady && !state.simulationMode);

    var alertBanner = byId("actorNotReadyBanner");
    if (alertBanner) {
      alertBanner.classList.toggle("is-hidden", !showAlert);
    }

    var titleText;
    var descText;
    if (!actorReady && !directorReady) {
      titleText = "Invio bloccato: AI Attore e AI Regista spente.";
      descText = "Per mantenere coerenza narrativa, avvia entrambe le AI prima di inviare un messaggio (oppure attiva la prova simulata).";
    } else if (!actorReady) {
      titleText = "Invio bloccato: AI Attore (GPU VRAM) spenta.";
      descText = "Avvia l'AI Attore prima di inviare un messaggio, oppure attiva la prova simulata.";
    } else {
      titleText = "Invio bloccato: AI Regista (CPU/RAM) spenta.";
      descText = "Avvia l'AI Regista prima di inviare un messaggio (evita falle logiche in chat), oppure attiva la prova simulata.";
    }

    setText("actorAlertTitle", titleText);
    setText("actorAlertText", descText);

    var btnBannerBoth = byId("btnAlertStartBoth");
    var btnBannerActor = byId("btnAlertStartActor");
    var btnBannerDirector = byId("btnAlertStartDirector");
    if (btnBannerBoth) {
      btnBannerBoth.classList.toggle("is-hidden", actorReady || directorReady);
      btnBannerBoth.disabled = actorStarting && directorStarting;
      btnBannerBoth.textContent = (actorStarting || directorStarting) ? "Avvio…" : "Avvia entrambe";
    }
    if (btnBannerActor) {
      btnBannerActor.classList.toggle("is-hidden", actorReady || !directorReady);
      btnBannerActor.disabled = actorStarting;
      btnBannerActor.textContent = actorStarting ? "Avvio Attore…" : "Avvia Attore";
    }
    if (btnBannerDirector) {
      btnBannerDirector.classList.toggle("is-hidden", directorReady || !actorReady);
      btnBannerDirector.disabled = directorStarting;
      btnBannerDirector.textContent = directorStarting ? "Avvio Regista…" : "Avvia Regista";
    }

    // Aggiorna la modale #modalAiNotReady se aperta
    if (isModalOpen("modalAiNotReady")) {
      if (bothReady || state.simulationMode) {
        state.actorNeedsSetupAlert = false;
        closeModal("modalAiNotReady");
        return;
      }
      setText(
        "modalAiNotReadyTitle",
        (!actorReady && !directorReady)
          ? "Invio bloccato: entrambe le AI sono spente"
          : (!actorReady ? "Invio bloccato: AI Attore spenta" : "Invio bloccato: AI Regista spenta")
      );
      setText(
        "modalAiNotReadyText",
        "Prima di inviare devi attivare " + getMissingAiRolesText(actorReady, directorReady) +
          ". Puoi avviarle subito qui sotto oppure usare la «Prova simulata»."
      );
      var statusHost = byId("modalAiNotReadyStatus");
      if (statusHost) {
        clearNode(statusHost);
        var actorBadge = actorReady ? "✓ Pronta" : (actorStarting ? "Avvio in corso…" : "Spenta");
        var dirBadge = directorReady ? "✓ Pronta" : (directorStarting ? "Avvio in corso…" : (state.directorEnabled ? "Spenta" : "Disattivata"));
        statusHost.appendChild(el("div", { className: "row-between" }, [
          el("strong", { text: "AI Attore (GPU VRAM)" }),
          el("span", { className: "pill pill-sm " + (actorReady ? "pill-ok" : (actorStarting ? "pill-accent" : "")), text: actorBadge })
        ]));
        statusHost.appendChild(el("div", { className: "row-between mt-sm" }, [
          el("strong", { text: "AI Regista (CPU/RAM)" }),
          el("span", { className: "pill pill-sm " + (directorReady ? "pill-ok" : (directorStarting ? "pill-accent" : "")), text: dirBadge })
        ]));
      }
      var btnModalBoth = byId("btnAiModalStartBoth");
      var btnModalActor = byId("btnAiModalStartActor");
      var btnModalDirector = byId("btnAiModalStartDirector");
      if (btnModalBoth) {
        btnModalBoth.classList.toggle("is-hidden", actorReady || directorReady);
        btnModalBoth.disabled = actorStarting && directorStarting;
        btnModalBoth.textContent = (actorStarting || directorStarting) ? "Avvio in corso…" : "Avvia entrambe";
      }
      if (btnModalActor) {
        btnModalActor.classList.toggle("is-hidden", actorReady || !directorReady);
        btnModalActor.disabled = actorStarting;
        btnModalActor.textContent = actorStarting ? "Avvio Attore…" : "Avvia Attore";
      }
      if (btnModalDirector) {
        btnModalDirector.classList.toggle("is-hidden", directorReady || !actorReady);
        btnModalDirector.disabled = directorStarting;
        btnModalDirector.textContent = directorStarting ? "Avvio Regista…" : "Avvia Regista";
      }
    }
  }

  function showDualAiBlockedWarning() {
    state.actorNeedsSetupAlert = true;
    openModal("modalAiNotReady");
    updateAiNotReadyUI();
    renderCenterStage();
    var actorReady = isActorReady();
    var directorReady = isDirectorReady();
    showToast("Invio bloccato: avvia prima " + getMissingAiRolesText(actorReady, directorReady) + ".");
  }

  function getActiveModelForRole(role) {
    var dual = getDualAiState();
    var targetId = role === "director" ? dual.director_model_id : dual.actor_model_id;
    var byIdMatch = targetId
      ? state.models.find(function (m) { return m.id === targetId; })
      : null;
    if (byIdMatch) {
      return byIdMatch;
    }
    return state.models.find(function (m) {
      var roles = Array.isArray(m.active_roles) ? m.active_roles : [];
      return m.status === "active" && (roles.indexOf(role) !== -1 || m.role === role);
    }) || null;
  }

  function formatMemGb(mb) {
    var num = Number(mb);
    if (!num || isNaN(num) || num <= 0) {
      return "";
    }
    return (num / 1024).toFixed(1) + " GB";
  }

  function formatMemPair(usedMb, totalMb, fallbackText) {
    var total = Number(totalMb);
    var used = Number(usedMb);
    if (total > 0) {
      if (used > 0) {
        return (used / 1024).toFixed(1) + " / " + (total / 1024).toFixed(1) + " GB";
      }
      return (total / 1024).toFixed(1) + " GB totali";
    }
    if (used > 0) {
      return (used / 1024).toFixed(1) + " GB stimati";
    }
    return fallbackText || "Non rilevato";
  }

  function computeEtaSeconds(payload) {
    if (!payload || typeof payload !== "object") {
      return null;
    }
    if (payload.eta_seconds != null && isFinite(Number(payload.eta_seconds)) && Number(payload.eta_seconds) >= 0) {
      return Number(payload.eta_seconds);
    }
    var dlMb = Number(payload.downloaded_mb);
    var totMb = Number(payload.total_mb);
    var speed = Number(payload.speed_mb_s);
    if (isFinite(totMb) && totMb > 0 && isFinite(dlMb) && dlMb >= 0 && isFinite(speed) && speed > 0) {
      return Math.max(0, Math.round((totMb - dlMb) / speed));
    }
    return null;
  }

  function formatEtaHoursMinutes(etaSeconds) {
    if (etaSeconds == null || !isFinite(Number(etaSeconds)) || Number(etaSeconds) < 0) {
      return "Tempo stimato: calcolo…";
    }
    var sec = Number(etaSeconds);
    if (sec === 0) {
      return "Tempo stimato: 0 ore 00 minuti";
    }
    if (sec < 60) {
      return "Tempo stimato: 0 ore 01 minuto (meno di 1 min)";
    }
    var totalMin = Math.ceil(sec / 60);
    var hours = Math.floor(totalMin / 60);
    var mins = totalMin % 60;
    return "Tempo stimato: " +
      hours + (hours === 1 ? " ora " : " ore ") +
      String(mins).padStart(2, "0") + (mins === 1 ? " minuto" : " minuti");
  }

  function formatCompactEta(etaSeconds) {
    if (etaSeconds == null || !isFinite(Number(etaSeconds)) || Number(etaSeconds) < 0) {
      return "";
    }
    var sec = Number(etaSeconds);
    if (sec === 0) {
      return "0h 00m";
    }
    if (sec < 60) {
      return "0h 01m";
    }
    var totalMin = Math.ceil(sec / 60);
    var hours = Math.floor(totalMin / 60);
    var mins = totalMin % 60;
    return hours + "h " + String(mins).padStart(2, "0") + "m";
  }

  function formatAiStatusLabel(status) {
    switch (status) {
      case "ready": return "Pronto";
      case "starting": return "In avvio…";
      case "updating": return "Aggiornamento memoria…";
      case "disabled": return "Disattivato";
      case "missing_runtime": return "Motore mancante";
      case "error": return "Errore";
      case "standby":
      case "stopped":
      default:
        return "In attesa";
    }
  }

  function statusDotClass(status) {
    if (status === "ready") {
      return "dot dot-ok";
    }
    if (status === "starting") {
      return "dot dot-starting";
    }
    if (status === "error") {
      return "dot dot-danger";
    }
    if (status === "disabled") {
      return "dot";
    }
    return "dot dot-warn";
  }

  function statusPillClass(status) {
    if (status === "ready") {
      return "pill pill-sm pill-ok";
    }
    if (status === "starting") {
      return "pill pill-sm pill-accent";
    }
    if (status === "error") {
      return "pill pill-sm pill-danger";
    }
    if (status === "disabled") {
      return "pill pill-sm";
    }
    return "pill pill-sm pill-warn";
  }

  function isModalOpen(id) {
    var modal = byId(id);
    return Boolean(modal && modal.classList.contains("open"));
  }

  function findMatchingThoughtEnd(text, openIdx) {
    var len = text.length;
    var j = openIdx + 2;
    var thoughtDepth = 1;
    var singleDepth = 0;
    while (j < len) {
      var ch = text.charAt(j);
      if (ch === "(" && text.charAt(j + 1) === "(") {
        thoughtDepth += 1;
        j += 2;
      } else if (ch === "(") {
        singleDepth += 1;
        j += 1;
      } else if (ch === ")") {
        if (singleDepth > 0) {
          singleDepth -= 1;
          j += 1;
        } else if (text.charAt(j + 1) === ")") {
          thoughtDepth -= 1;
          j += 2;
          if (thoughtDepth === 0) {
            return j;
          }
        } else {
          j += 1;
        }
      } else {
        j += 1;
      }
    }
    return -1;
  }

  function renderNarrativeTokens(container, rawText) {
    clearNode(container);
    var text = String(rawText == null ? "" : rawText);
    container.setAttribute("data-raw-text", text);
    var len = text.length;
    var lastThoughtClose = text.lastIndexOf("))");
    var lastGuillemetClose = text.lastIndexOf("»");
    var lastAsterisk = text.lastIndexOf("*");
    var cachedCloseG = -1;
    var plainStart = 0;
    var i = 0;

    function flushPlain(endIdx) {
      if (endIdx > plainStart) {
        container.appendChild(doc.createTextNode(text.slice(plainStart, endIdx)));
      }
    }

    while (i < len) {
      var ch = text.charAt(i);
      if (ch === "(" && text.charAt(i + 1) === "(" && i + 2 < lastThoughtClose) {
        var thoughtEnd = findMatchingThoughtEnd(text, i);
        if (thoughtEnd > i + 4) {
          flushPlain(i);
          container.appendChild(el("span", {
            className: "narrative-thought",
            text: text.slice(i + 2, thoughtEnd - 2),
            attrs: {
              title: "Pensiero privato — visibile solo a te, nascosto all'AI Attore",
              "data-open": "((",
              "data-close": "))"
            }
          }));
          i = thoughtEnd;
          plainStart = i;
          continue;
        }
        if (thoughtEnd === i + 4) {
          i = thoughtEnd;
          continue;
        }
        // Nessuna chiusura bilanciata rimanente: evita riscansioni O(N^2) su input malformati.
        lastThoughtClose = -1;
      } else if (ch === "«" && i < lastGuillemetClose) {
        if (cachedCloseG <= i) {
          cachedCloseG = text.indexOf("»", i + 1);
        }
        var closeG = cachedCloseG;
        var nextOpenG = text.indexOf("«", i + 1);
        if (closeG !== -1 && (nextOpenG === -1 || closeG < nextOpenG)) {
          flushPlain(i);
          container.appendChild(el("span", {
            className: "narrative-dialogue",
            text: text.slice(i, closeG + 1)
          }));
          i = closeG + 1;
          plainStart = i;
          continue;
        }
      } else if (ch === "*" && text.charAt(i + 1) !== "*" && (i === 0 || text.charAt(i - 1) !== "*") && i < lastAsterisk) {
        var closeA = text.indexOf("*", i + 1);
        if (closeA > i + 1 && text.charAt(closeA + 1) !== "*") {
          flushPlain(i);
          container.appendChild(el("span", {
            className: "narrative-action",
            text: text.slice(i + 1, closeA),
            attrs: {
              "data-open": "*",
              "data-close": "*"
            }
          }));
          i = closeA + 1;
          plainStart = i;
          continue;
        }
      }
      i += 1;
    }

    flushPlain(len);
  }

  function getClosestElement(node, selector) {
    if (!node) {
      return null;
    }
    var elNode = node.nodeType === 1 ? node : node.parentElement;
    return elNode && typeof elNode.closest === "function" ? elNode.closest(selector) : null;
  }

  function serializeFormattedFragment(rootNode) {
    var parts = [];
    function walk(node) {
      if (!node) {
        return;
      }
      if (node.nodeType === 3) {
        parts.push(node.nodeValue || "");
        return;
      }
      if (node.nodeType !== 1 && node.nodeType !== 11) {
        return;
      }
      if (node.nodeType === 1) {
        if (node.classList && (
          node.classList.contains("msg-footer") ||
          node.classList.contains("avatar") ||
          node.classList.contains("variant-pager") ||
          node.classList.contains("streaming-badge")
        )) {
          return;
        }
        if (node.classList && (node.classList.contains("narrative-action") || node.classList.contains("narrative-thought"))) {
          var sub = [];
          var child = node.firstChild;
          while (child) {
            sub.push(child.textContent || "");
            child = child.nextSibling;
          }
          var inner = sub.join("");
          if (inner.length > 0) {
            parts.push((node.getAttribute("data-open") || "") + inner + (node.getAttribute("data-close") || ""));
          }
          return;
        }
      }
      var isMsgArticle = node.nodeType === 1 && node.tagName === "ARTICLE" && node.classList && node.classList.contains("msg");
      if (isMsgArticle && parts.length > 0 && !/\n\n$/.test(parts[parts.length - 1])) {
        parts.push("\n\n");
      }
      var isHeader = node.nodeType === 1 && node.classList && node.classList.contains("msg-header");
      var cur = node.firstChild;
      while (cur) {
        walk(cur);
        cur = cur.nextSibling;
      }
      if (isHeader && parts.length > 0 && !/\n$/.test(parts[parts.length - 1])) {
        parts.push("\n");
      }
    }
    walk(rootNode);
    return parts.join("");
  }

  function extractFormattedSelectionText(sel, narrativeRoot) {
    if (!sel || sel.isCollapsed || sel.rangeCount === 0 || !narrativeRoot) {
      return null;
    }
    var active = doc.activeElement;
    if (active && (active.tagName === "TEXTAREA" || active.tagName === "INPUT")) {
      return null;
    }
    var range = sel.getRangeAt(0);
    var startInRoot = narrativeRoot.contains(range.startContainer);
    var endInRoot = narrativeRoot.contains(range.endContainer);
    if (!startInRoot && !endInRoot) {
      return null;
    }

    var startBody = getClosestElement(range.startContainer, ".msg-body-flow");
    var endBody = getClosestElement(range.endContainer, ".msg-body-flow");

    if (startBody && startBody === endBody) {
      var raw = startBody.getAttribute("data-raw-text");
      if (
        raw !== null &&
        sel.toString().replace(/\r\n/g, "\n") === (startBody.textContent || "").replace(/\r\n/g, "\n")
      ) {
        return raw;
      }
      var ancestorSpan = getClosestElement(range.commonAncestorContainer, ".narrative-action, .narrative-thought");
      if (ancestorSpan) {
        var selectedText = range.toString();
        if (!selectedText) {
          return null;
        }
        return (ancestorSpan.getAttribute("data-open") || "") + selectedText + (ancestorSpan.getAttribute("data-close") || "");
      }
      return serializeFormattedFragment(range.cloneContents());
    }

    var frag = range.cloneContents();
    if (frag.querySelector && frag.querySelector(".msg-body-flow, .narrative-action, .narrative-thought")) {
      return serializeFormattedFragment(frag);
    }
    return null;
  }

  function getActiveStory() {
    if (state.activeStory && state.activeStory.id === state.activeStoryId) {
      return state.activeStory;
    }
    if (state.activeStoryId) {
      var found = state.stories.find(function (s) { return s.id === state.activeStoryId; });
      if (found) {
        state.activeStory = found;
        return found;
      }
    }
    if (state.stories.length > 0) {
      state.activeStoryId = state.stories[0].id;
      state.activeStory = state.stories[0];
      return state.activeStory;
    }
    state.activeStoryId = null;
    state.activeStory = null;
    return null;
  }

  function getDefaultPersona() {
    return state.personas.find(function (p) { return p.is_default; }) || state.personas[0] || null;
  }

  function getPersonaById(id) {
    return state.personas.find(function (p) { return p.id === id; }) || getDefaultPersona();
  }

  function getCharacterById(id) {
    return state.characters.find(function (c) { return c.id === id; }) || null;
  }

  function getScenarioById(id) {
    if (!id) {
      return null;
    }
    return state.scenarios.find(function (sc) { return sc.id === id; }) || null;
  }

  function replaceStoryInList(story) {
    if (!story) {
      return;
    }
    var idx = state.stories.findIndex(function (s) { return s.id === story.id; });
    if (idx >= 0) {
      state.stories[idx] = story;
    } else {
      state.stories.unshift(story);
    }
    if (state.activeStoryId === story.id) {
      state.activeStory = story;
    }
  }

  /* ========================================================================
     Gestione Tema, Tipografia & Layout Colonne
     ======================================================================== */
  function applyVisualPreferences() {
    var prefs = state.preferences || {};
    var theme = prefs.theme === "light" ? "light" : "dark";
    var font = prefs.font_family === "sans" ? "sans" : "serif";
    var fontSize = clampInt(prefs.font_size_px, FONT_SIZE_SAFE_MIN, FONT_SIZE_SAFE_MAX, 17);
    var lhToken = lineHeightToken(prefs.line_height);
    var story = getActiveStory();
    var isExplicit = Boolean(story && story.settings && story.settings.explicit_mode);

    doc.body.setAttribute("data-theme", theme);
    doc.body.setAttribute("data-font", font);
    doc.body.setAttribute("data-font-size", String(fontSize));
    doc.body.setAttribute("data-line-height", lhToken);
    doc.body.setAttribute("data-explicit", isExplicit ? "true" : "false");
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
      var leftCollapsed = Boolean(state.preferences.left_collapsed);
      var rightCollapsed = Boolean(state.preferences.right_collapsed);
      left.classList.toggle("collapsed", leftCollapsed);
      right.classList.toggle("collapsed", rightCollapsed);
      if (btnLeft) {
        btnLeft.setAttribute("aria-expanded", String(!leftCollapsed));
      }
      if (btnRight) {
        btnRight.setAttribute("aria-expanded", String(!rightCollapsed));
      }
    }
  }

  async function toggleSidebar(side) {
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
      applySidebars();
      return;
    }

    var patch = {};
    if (side === "left") {
      state.preferences.left_collapsed = !state.preferences.left_collapsed;
      patch.left_collapsed = state.preferences.left_collapsed;
    } else {
      state.preferences.right_collapsed = !state.preferences.right_collapsed;
      patch.right_collapsed = state.preferences.right_collapsed;
    }
    applySidebars();
    try {
      state.preferences = await api().updatePreferences(patch);
    } catch (_err) {
      // Mantiene stato visivo locale se la persistenza fallisce
    }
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

  /* ========================================================================
     Modali & Conferme
     ======================================================================== */
  function openModal(id) {
    var modal = byId(id);
    if (modal) {
      modal.classList.add("open");
    }
  }

  function closeModal(id) {
    if (id === "modalEditor") {
      state.visionPanelRefreshCallback = null;
      if (typeof state.visionProgressCallback === "function") {
        state.visionProgressCallback = null;
        api().cancelVisionExtraction().catch(function () {});
      }
    }
    var modal = byId(id);
    if (modal) {
      modal.classList.remove("open");
    }
    if (id === "modalModels" && typeof state.visionPanelRefreshCallback === "function") {
      state.visionPanelRefreshCallback();
    }
  }

  function closeAllModals() {
    state.visionPanelRefreshCallback = null;
    if (typeof state.visionProgressCallback === "function") {
      state.visionProgressCallback = null;
      api().cancelVisionExtraction().catch(function () {});
    }
    var openOnes = doc.querySelectorAll(".modal-backdrop.open");
    for (var i = 0; i < openOnes.length; i += 1) {
      openOnes[i].classList.remove("open");
    }
  }

  function openConfirmModal(title, message, okLabel, onConfirm) {
    setText("modalConfirmTitle", title || "Conferma");
    setText("modalConfirmMessage", message || "Vuoi procedere?");
    var okBtn = byId("btnConfirmOk");
    if (okBtn) {
      okBtn.textContent = okLabel || "Conferma";
    }
    state.confirmHandler = onConfirm;
    openModal("modalConfirm");
  }

  function openDynamicEditor(title, bodyBuilder, onSubmit, deleteConfig) {
    setText("modalEditorTitle", title);
    var body = byId("modalEditorBody");
    clearNode(body);
    bodyBuilder(body);
    state.editorSubmitHandler = onSubmit;

    var delBtn = byId("btnEditorDelete");
    if (delBtn) {
      if (deleteConfig && typeof deleteConfig.onDelete === "function") {
        delBtn.classList.remove("is-hidden");
        delBtn.textContent = deleteConfig.label || "Elimina";
        delBtn.disabled = Boolean(deleteConfig.disabled);
        delBtn.title = deleteConfig.title || "";
        state.editorDeleteHandler = deleteConfig.onDelete;
      } else {
        delBtn.classList.add("is-hidden");
        state.editorDeleteHandler = null;
      }
    }

    openModal("modalEditor");
  }

  /* ========================================================================
     Diagnostica, Migrazione V1 & Finestra Nativa
     ======================================================================== */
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
    return raw;
  }

  function updateModelsButtonState() {
    var modelsBtn = byId("btnOpenModels");
    var modelsDot = byId("modelsBtnDot");
    var modelsLabel = byId("modelsBtnLabel") || (modelsBtn ? modelsBtn.querySelector(".desktop-only-label") : null);
    var actorReady = isActorReady();
    var actorModel = getActiveModelForRole("actor");

    var activeDownload = null;
    var downloadKeys = Object.keys(state.modelDownloads || {});
    for (var i = 0; i < downloadKeys.length; i += 1) {
      var candidate = state.modelDownloads[downloadKeys[i]];
      if (candidate && candidate.status === "downloading") {
        activeDownload = candidate;
        break;
      }
    }
    if (!activeDownload && Array.isArray(state.models)) {
      for (var j = 0; j < state.models.length; j += 1) {
        if (state.models[j] && state.models[j].status === "downloading") {
          activeDownload = {
            percent: state.models[j].download_progress || 0,
            eta_seconds: null
          };
          break;
        }
      }
    }

    var rtProg = state.runtimeInstallProgress;
    var rtStatus = state.runtimeStatus;
    var runtimeInstalling = Boolean(
      (rtProg && (rtProg.status === "running" || rtProg.status === "installing")) ||
      (rtStatus && (rtStatus.status === "running" || rtStatus.status === "installing"))
    );

    if (activeDownload || runtimeInstalling) {
      var rawPct = activeDownload
        ? activeDownload.percent
        : (rtProg && rtProg.percent != null ? rtProg.percent : (rtStatus ? rtStatus.install_percent : 0));
      var pct = clampInt(rawPct, 0, 100, 0);
      var etaSec = activeDownload
        ? activeDownload.eta_seconds
        : (rtProg ? rtProg.eta_seconds : null);
      var compactEta = formatCompactEta(etaSec);
      var fullEta = formatEtaHoursMinutes(etaSec);

      if (modelsDot) {
        modelsDot.className = "dot dot-warn";
      }
      if (modelsLabel) {
        modelsLabel.textContent = "Modelli AI · " + pct + "%" + (compactEta ? " (" + compactEta + ")" : "");
      }
      if (modelsBtn) {
        modelsBtn.title = (activeDownload
          ? "Download modello in corso (" + pct + "%)"
          : "Installazione motore AI in corso (" + pct + "%)") + " — " + fullEta;
      }
      return;
    }

    var dualState = getDualAiState();
    var anyStarting = Boolean(
      dualState.actor_status === "starting" ||
      dualState.director_status === "starting"
    );

    if (anyStarting) {
      if (modelsDot) {
        modelsDot.className = "dot dot-starting";
      }
      if (modelsLabel) {
        modelsLabel.textContent = "Avvio AI…";
      }
      if (modelsBtn) {
        modelsBtn.title = "Caricamento modello AI in corso…";
      }
      return;
    }

    if (modelsDot) {
      modelsDot.className = actorReady ? "dot dot-ok" : "dot dot-warn";
    }
    if (modelsLabel) {
      modelsLabel.textContent = "Modelli AI";
    }
    if (modelsBtn) {
      modelsBtn.title = actorReady
        ? "AI Attore pronta: " + (dualState.actor_model_name || (actorModel && actorModel.name) || "Modello attivo")
        : "Apri Gestore Modelli AI (.gguf) e Motore Locale";
    }
  }

  function renderAppAndMigrationInfo() {
    var info = state.appInfo || {};
    var mig = state.migration || info.migration || {};
    var version = info.version ? String(info.version) : "2.3.0-alpha.6";
    var versionLabel = version.charAt(0) === "v" ? version : "v" + version;
    var isNative = Boolean(!info._is_fallback && api() && api().isTauriRuntime());

    setText("versionBadge", versionLabel);
    setText("nativeIndicatorText", isNative ? "Finestra Nativa Windows" : "Anteprima Browser");

    var nativeDot = byId("nativeIndicatorDot");
    if (nativeDot) {
      nativeDot.className = isNative ? "dot dot-ok" : "dot dot-warn";
    }

    updateModelsButtonState();
    updateUpdatesButtonState();
    updateLanTopbarButton();

    // Stato compatto migrazione / SQLite nella colonna Archivio
    var migStatus = mig.status || "ready_v2";
    var card = byId("archiveMigrationCard");
    var dot = byId("archiveMigrationDot");
    var dbPill = byId("archiveDbPill");

    if (migStatus === "migrated_v1") {
      if (card) { card.classList.add("detected"); }
      if (dot) { dot.className = "dot dot-ok"; }
      if (dbPill) { dbPill.textContent = "V1 → V2"; }
      setText("archiveMigrationTitle", "Archivio V1 migrato in sicurezza");
      setText(
        "archiveMigrationDesc",
        "Importati i dati da «" +
          (mig.source_db || "database V1") +
          "»." +
          (mig.backup_path ? " Backup salvato in data/backups/." : "")
      );
    } else if (migStatus === "fresh_seed") {
      if (card) { card.classList.remove("detected"); }
      if (dot) { dot.className = isNative ? "dot dot-ok" : "dot dot-warn"; }
      if (dbPill) { dbPill.textContent = isNative ? "SQLite" : "Anteprima"; }
      setText(
        "archiveMigrationTitle",
        isNative ? "Database locale pronto" : "Modalità anteprima browser"
      );
      setText(
        "archiveMigrationDesc",
        mig.message || "Esempi iniziali caricati in data/ai_chara_play.db."
      );
    } else {
      if (card) { card.classList.add("detected"); }
      if (dot) { dot.className = "dot dot-ok"; }
      if (dbPill) { dbPill.textContent = "SQLite V2"; }
      setText("archiveMigrationTitle", "Archivio SQLite locale attivo");
      setText(
        "archiveMigrationDesc",
        state.stories.length + " storie · " + state.characters.length + " personaggi AI · " + state.personas.length + " profili utente."
      );
    }

    // Popolamento campi modale Diagnostica & Cartelle Portatili
    setText("diagVersion", versionLabel + (info.phase ? " · " + info.phase : ""));
    setText("diagPortableRoot", info.portable_root || "Non disponibile");

    var hw = info.hardware || {};
    var threadsText = hw.cpu_threads && hw.cpu_threads > 0 ? hw.cpu_threads + " thread CPU" : "CPU rilevata all'avvio .exe";
    var gpuPart = hw.gpu_name ? " · " + hw.gpu_name : "";
    setText("diagHardware", threadsText + " · " + formatRam(hw.ram_total_mb) + gpuPart);
    setText("diagOs", formatOs(hw.os) + (info.runtime_mode ? " · " + info.runtime_mode : ""));

    var statusLabel = migStatus === "migrated_v1"
      ? "Migrato da V1 (" + (mig.source_db || "V1") + ")"
      : migStatus === "fresh_seed"
        ? "Nuovo archivio iniziale (fresh_seed)"
        : "Database V2 pronto (ready_v2)";
    setText("diagLegacyStatus", statusLabel);
    setText("diagBackupPath", mig.backup_path ? "Backup: " + mig.backup_path : (mig.message || ""));

    var paths = info.paths || {};
    setText("pathDbFile", paths.db_path || ((paths.data_dir || "./data") + "/ai_chara_play.db"));
    setText("pathBackupsDir", paths.backups_dir || ((paths.data_dir || "./data") + "/backups"));
    setText("pathExportsDir", paths.exports_dir || ((paths.data_dir || "./data") + "/exports"));
    setText("pathModelsDir", paths.models_dir || "./models");
    setText("pathRuntimeDir", paths.runtime_dir || "./runtime");
    setText("pathWebviewDir", paths.webview_data_dir || "./data/webview2");
  }

  /* ========================================================================
     Colonna Sinistra: Archivio (Storie, Personaggi, Scenari)
     ======================================================================== */
  function setArchiveTab(tabName) {
    state.archiveTab = tabName;
    var buttons = doc.querySelectorAll("[data-archive-tab]");
    for (var i = 0; i < buttons.length; i += 1) {
      var btn = buttons[i];
      var active = btn.getAttribute("data-archive-tab") === tabName;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", String(active));
    }
    renderLeftPanel();
  }

  function renderLeftPanel() {
    var container = byId("leftPanelContent");
    if (!container) {
      return;
    }
    clearNode(container);

    var story = getActiveStory();

    if (state.archiveTab === "storie") {
      container.appendChild(el("button", {
        type: "button",
        className: "btn btn-primary btn-block",
        text: "+ Nuova Storia",
        onClick: openNewStoryModal
      }));

      var stack = el("div", { className: "list-stack" });
      var onlyOneStory = state.stories.length <= 1;

      state.stories.forEach(function (s) {
        var persona = getPersonaById(s.user_persona_id);
        var charNames = (s.active_character_ids || [])
          .map(function (id) {
            var ch = getCharacterById(id);
            return ch ? ch.name.split(" ")[0] : "";
          })
          .filter(Boolean)
          .join(", ");

        var selectBtn = el("button", {
          type: "button",
          className: "list-item-select-btn",
          onClick: function () { selectStory(s.id); }
        }, [
          el("span", { className: "list-item-title", text: s.title }),
          el("span", {
            className: "list-item-sub",
            text: "Tu: " + (persona ? persona.name.split(" ")[0] : "Utente") +
              " · AI: " + (charNames || "Nessuno") +
              " · " + (s.messages ? s.messages.length : 0) + " turni" +
              (s.settings && s.settings.explicit_mode ? " · Esplicito ON" : "")
          })
        ]);

        var actionsRow = el("div", { className: "row-inline" });
        if (s.settings && s.settings.explicit_mode) {
          actionsRow.appendChild(el("span", {
            className: "dot dot-explicit",
            title: "Modalità Esplicita attiva"
          }));
        }

        actionsRow.appendChild(el("button", {
          type: "button",
          className: "btn btn-xs btn-ghost",
          text: "✕",
          disabled: onlyOneStory,
          title: onlyOneStory ? "Mantieni almeno una storia nell'archivio" : "Elimina storia",
          attrs: { "aria-label": "Elimina storia " + s.title },
          onClick: function () {
            confirmDeleteStory(s);
          }
        }));

        var item = el("div", {
          className: "list-item" + (s.id === state.activeStoryId ? " active" : "")
        }, [
          el("div", { className: "list-item-row" }, [selectBtn, actionsRow])
        ]);
        stack.appendChild(item);
      });

      container.appendChild(stack);
      return;
    }

    if (state.archiveTab === "personaggi") {
      // Sezione Personaggi Utente (Personas)
      container.appendChild(el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "I Tuoi Personaggi (Utente)" }),
        el("button", {
          type: "button",
          className: "btn btn-xs btn-primary",
          text: "+ Nuovo",
          onClick: function () { openPersonaModal(null); }
        })
      ]));
      container.appendChild(el("p", {
        className: "help-note",
        text: "Scegli chi interpreti in ogni storia. L'AI non scriverà mai azioni o battute al tuo posto."
      }));

      var activeUserPersonaId = story ? story.user_persona_id : (getDefaultPersona() && getDefaultPersona().id);
      var personaStack = el("div", { className: "list-stack" });
      var onlyOnePersona = state.personas.length <= 1;

      state.personas.forEach(function (p) {
        var isUsedHere = p.id === activeUserPersonaId;
        var avatar = el("div", { className: "avatar avatar-sm", text: p.avatar_initials || "TU" });
        applyAvatarAccent(avatar, p.avatar_accent, "#8E8578");

        var header = el("div", { className: "row-inline" }, [
          avatar,
          el("div", { className: "col-grow" }, [
            el("div", { className: "list-item-title", text: p.name }),
            el("div", { className: "list-item-sub", text: p.role_summary || "Profilo utente" })
          ])
        ]);

        var btnRow = el("div", { className: "row-wrap" });
        if (isUsedHere) {
          btnRow.appendChild(el("span", { className: "pill pill-sm pill-accent", text: "✓ In uso qui" }));
        } else if (story) {
          btnRow.appendChild(el("button", {
            type: "button",
            className: "btn btn-xs btn-soft",
            text: "Usa qui",
            onClick: function () { handleSetStoryUserPersona(p.id); }
          }));
        }

        if (p.is_default) {
          btnRow.appendChild(el("span", { className: "pill pill-sm", text: "Predefinito" }));
        } else {
          btnRow.appendChild(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: "Predefinito",
            onClick: function () { handleSetDefaultPersona(p.id); }
          }));
        }

        btnRow.appendChild(el("button", {
          type: "button",
          className: "btn btn-xs btn-ghost",
          text: "Modifica",
          onClick: function () { openPersonaModal(p); }
        }));

        btnRow.appendChild(el("button", {
          type: "button",
          className: "btn btn-xs btn-ghost",
          text: "Elimina",
          disabled: onlyOnePersona,
          title: onlyOnePersona ? "Devi mantenere almeno un personaggio utente" : "Elimina profilo utente",
          onClick: function () { confirmDeletePersona(p); }
        }));

        personaStack.appendChild(el("div", {
          className: "panel-card" + (isUsedHere ? " panel-card-explicit" : "")
        }, [header, btnRow]));
      });
      container.appendChild(personaStack);

      // Sezione Personaggi AI
      container.appendChild(el("div", { className: "panel-heading mt-md" }, [
        el("h3", { className: "panel-title", text: "Personaggi AI" }),
        el("button", {
          type: "button",
          className: "btn btn-xs btn-primary",
          text: "+ Nuovo",
          onClick: function () { openCharacterModal(null); }
        })
      ]));

      var charStack = el("div", { className: "list-stack" });
      if (state.characters.length === 0) {
        charStack.appendChild(el("div", { className: "empty-guide" }, [
          el("h4", { className: "empty-guide-title", text: "Nessun personaggio AI" }),
          el("p", { className: "empty-guide-text", text: "Crea un nuovo personaggio AI per iniziare o continuare le tue storie." })
        ]));
      } else {
        state.characters.forEach(function (c) {
          var inScene = Boolean(story && story.active_character_ids.indexOf(c.id) !== -1);
          var avatar = el("div", { className: "avatar avatar-sm", text: c.avatar_initials || "AI" });
          applyAvatarAccent(avatar, c.avatar_accent, "#D4A359");

          var header = el("div", { className: "row-inline" }, [
            avatar,
            el("div", { className: "col-grow" }, [
              el("div", { className: "list-item-title", text: c.name }),
              el("div", { className: "list-item-sub", text: c.subtitle || "Personaggio AI" })
            ])
          ]);

          var btnRow = el("div", { className: "row-wrap" }, [
            el("button", {
              type: "button",
              className: "btn btn-xs" + (inScene ? " btn-soft" : ""),
              text: inScene ? "✓ In scena" : "+ Metti in scena",
              disabled: !story,
              onClick: function () { handleToggleCharacterInStory(c.id); }
            }),
            el("button", {
              type: "button",
              className: "btn btn-xs btn-ghost",
              text: "Modifica",
              onClick: function () { openCharacterModal(c); }
            }),
            el("button", {
              type: "button",
              className: "btn btn-xs btn-ghost",
              text: "Elimina",
              onClick: function () { confirmDeleteCharacter(c); }
            })
          ]);

          charStack.appendChild(el("div", { className: "panel-card" }, [header, btnRow]));
        });
      }
      container.appendChild(charStack);
      return;
    }

    if (state.archiveTab === "scenari") {
      container.appendChild(el("button", {
        type: "button",
        className: "btn btn-primary btn-block",
        text: "+ Nuovo Scenario",
        onClick: function () { openScenarioModal(null); }
      }));

      var scenStack = el("div", { className: "list-stack" });
      if (state.scenarios.length === 0) {
        scenStack.appendChild(el("div", { className: "empty-guide" }, [
          el("h4", { className: "empty-guide-title", text: "Nessuno scenario salvato" }),
          el("p", { className: "empty-guide-text", text: "Crea ambientazioni riutilizzabili per avviare nuove storie in un clic." })
        ]));
      } else {
        state.scenarios.forEach(function (sc) {
          var styleLabel = getStyleMeta(sc.default_style).label;
          scenStack.appendChild(el("div", { className: "panel-card" }, [
            el("div", { className: "row-between" }, [
              el("div", { className: "list-item-title", text: sc.title }),
              el("span", { className: "pill pill-sm", text: styleLabel })
            ]),
            sc.setting ? el("div", { className: "list-item-sub", text: sc.setting }) : null,
            sc.opening_premise ? el("p", { className: "help-note", text: sc.opening_premise }) : null,
            el("div", { className: "row-wrap" }, [
              el("button", {
                type: "button",
                className: "btn btn-xs btn-soft",
                text: "Avvia storia qui",
                onClick: function () { handleStartStoryFromScenario(sc); }
              }),
              el("button", {
                type: "button",
                className: "btn btn-xs btn-ghost",
                text: "Modifica",
                onClick: function () { openScenarioModal(sc); }
              }),
              el("button", {
                type: "button",
                className: "btn btn-xs btn-ghost",
                text: "Elimina",
                onClick: function () { confirmDeleteScenario(sc); }
              })
            ])
          ]));
        });
      }
      container.appendChild(scenStack);
    }
  }

  /* ========================================================================
     Area Centrale: Salotto Narrativo & Composer
     ======================================================================== */
  function findMessageArticleById(container, msgId) {
    if (!container || !msgId) {
      return null;
    }
    var children = container.children;
    for (var i = 0; i < children.length; i += 1) {
      if (children[i].getAttribute("data-msg-id") === msgId) {
        return children[i];
      }
    }
    return null;
  }

  function renderCenterStage() {
    var story = getActiveStory();
    var metaNode = byId("storyMeta");
    var container = byId("narrativeContainer");
    var scroller = byId("narrativeScroll");
    if (!metaNode || !container) {
      return;
    }

    // Preserva la posizione di scroll (e l'ancoraggio del messaggio in modifica) quando restiamo sulla stessa storia.
    var prevStoryId = container.getAttribute("data-rendered-story-id") || "";
    var sameStory = Boolean(story && prevStoryId === story.id);
    if (!sameStory) {
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      state.lastAppliedBottomScrollTop = 0;
    }
    var prevScrollTop = (scroller && sameStory) ? scroller.scrollTop : null;
    var anchorMsgId = sameStory ? (state.editingMsgId || state.lastScrollAnchorMsgId || null) : null;
    var anchorRelTop = null;
    if (scroller && sameStory && anchorMsgId) {
      var prevAnchorEl = findMessageArticleById(container, anchorMsgId);
      if (prevAnchorEl) {
        anchorRelTop = prevAnchorEl.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      }
    }
    state.lastScrollAnchorMsgId = null;

    clearNode(metaNode);
    clearNode(container);

    if (!story) {
      container.removeAttribute("data-rendered-story-id");
      setText("storyTitle", "Nessuna storia disponibile");
      container.appendChild(el("div", { className: "empty-guide" }, [
        el("h3", { className: "empty-guide-title", text: "Inizia una nuova storia" }),
        el("p", { className: "empty-guide-text", text: "Crea una storia dall'Archivio oppure importa una chat salvata in precedenza per iniziare." }),
        el("div", { className: "empty-guide-actions" }, [
          el("button", { type: "button", className: "btn btn-primary", text: "+ Nuova Storia", onClick: openNewStoryModal }),
          el("button", { type: "button", className: "btn btn-soft", text: "Importa Chat", onClick: openImportChatModal })
        ])
      ]));
      return;
    }

    var scenario = getScenarioById(story.scenario_id);
    var userPersona = getPersonaById(story.user_persona_id);
    var styleMeta = getStyleMeta(story.settings.literary_style);
    var activeChars = (story.active_character_ids || [])
      .map(getCharacterById)
      .filter(Boolean);

    setText("storyTitle", story.title);

    metaNode.appendChild(el("span", {}, ["Tu: ", el("strong", { text: userPersona ? userPersona.name : "Utente" })]));
    metaNode.appendChild(el("span", { text: "·", attrs: { "aria-hidden": "true" } }));
    metaNode.appendChild(el("span", {}, ["Stile: ", el("strong", { text: styleMeta.label })]));
    metaNode.appendChild(el("span", { text: "·", attrs: { "aria-hidden": "true" } }));
    metaNode.appendChild(el("span", {
      text: "AI: " + (activeChars.length > 0 ? activeChars.map(function (c) { return c.name.split(" ")[0]; }).join(", ") : "Nessun personaggio in scena")
    }));

    var expPill = byId("headerExplicitPill");
    var expDot = byId("headerExplicitDot");
    var expText = byId("headerExplicitText");
    var explicitOn = Boolean(story.settings.explicit_mode);
    if (expPill) {
      expPill.classList.toggle("pill-explicit-on", explicitOn);
      expPill.setAttribute("aria-pressed", String(explicitOn));
    }
    if (expDot) {
      expDot.className = explicitOn ? "dot dot-explicit" : "dot";
    }
    if (expText) {
      expText.textContent = explicitOn ? "Esplicito ON" : "Esplicito OFF";
    }

    // Selettore Persona utente nel composer
    var userPersonaSelect = byId("userPersonaSelect");
    if (userPersonaSelect) {
      clearNode(userPersonaSelect);
      state.personas.forEach(function (p) {
        userPersonaSelect.appendChild(el("option", {
          value: p.id,
          text: p.name,
          selected: userPersona && p.id === userPersona.id
        }));
      });
    }

    // Selettore personaggio AI rispondente in multi-personaggio
    var targetWrap = byId("speakerTargetWrap");
    var targetSelect = byId("speakerTargetSelect");
    if (targetWrap && targetSelect) {
      var prevTarget = state.composerTargetCharId || targetSelect.value || "";
      var hasValidPrev = activeChars.some(function (c) { return c.id === prevTarget; });
      if (!hasValidPrev) {
        prevTarget = "";
      }
      state.composerTargetCharId = activeChars.length > 1 ? prevTarget : "";
      clearNode(targetSelect);
      if (activeChars.length > 1) {
        targetWrap.classList.remove("is-hidden");
        targetSelect.appendChild(el("option", { value: "", text: "Naturale (alternanza)", selected: !prevTarget }));
        activeChars.forEach(function (c) {
          targetSelect.appendChild(el("option", {
            value: c.id,
            text: c.name,
            selected: c.id === prevTarget
          }));
        });
      } else {
        targetWrap.classList.add("is-hidden");
      }
    }

    // Barra stato Doppia AI sopra composer
    var dualAi = getDualAiState();
    var actorModel = getActiveModelForRole("actor");
    var directorModel = getActiveModelForRole("director");
    var actorModelName = dualAi.actor_model_name || (actorModel && actorModel.name) || "";
    var directorModelName = dualAi.director_model_name || (directorModel && directorModel.name) || "";
    var dirActive = Boolean(state.directorEnabled && story.settings.director_enabled);
    var dirStatus = !dirActive
      ? "disabled"
      : (state.directorStreamStatus === "event_planning" || state.directorStreamStatus === "lore_extracting"
        ? state.directorStreamStatus
        : (state.directorStreamStatus === "checking"
          ? "checking"
          : (state.directorStreamStatus === "updating" ? "updating" : (dualAi.director_status || "standby"))));

    var dirText;
    if (!dirActive) {
      dirText = "Regista (RAM): disattivato";
    } else if (dirStatus === "event_planning") {
      dirText = "Regista (RAM): sta ideando un evento dal Lorebook…";
    } else if (dirStatus === "lore_extracting") {
      dirText = "Regista (RAM): sta salvando il momento nel Lorebook…";
    } else if (dirStatus === "checking") {
      dirText = "Regista (RAM): verifica coerenza scena…";
    } else if (dirStatus === "updating") {
      dirText = "Regista (RAM): aggiornamento memoria...";
    } else if (dirStatus === "ready") {
      dirText = "Regista (RAM): pronto" + (directorModelName ? " · " + directorModelName : "");
    } else if (state.simulationMode) {
      dirText = "Regista (RAM): memoria simulata attiva";
    } else {
      dirText = "Regista (RAM): " + formatAiStatusLabel(dirStatus).toLowerCase() +
        (directorModelName ? " · " + directorModelName : " (nessun modello)");
    }

    var actorText;
    if (state.streaming) {
      actorText = "Attore (VRAM): scrittura in tempo reale…";
    } else if (dualAi.actor_status === "ready") {
      actorText = "Attore (VRAM): pronto" + (actorModelName ? " · " + actorModelName : "");
    } else if (state.simulationMode) {
      actorText = "Attore (VRAM): modalità prova simulata attiva";
    } else {
      actorText = "Attore (VRAM): " + formatAiStatusLabel(dualAi.actor_status).toLowerCase() +
        (actorModelName ? " · " + actorModelName : " (apri Modelli AI)");
    }

    setText("directorLiveLabel", dirText);
    setText("actorLiveLabel", actorText);

    var eventBanner = byId("directorEventBanner");
    if (eventBanner) {
      var activeEv = state.lastLoreEvent && state.lastLoreEvent.storyId === story.id
        ? state.lastLoreEvent
        : null;
      if (activeEv && activeEv.title) {
        var evLabel = "✦ Evento Lorebook: " + activeEv.title + (activeEv.cliche ? " · " + activeEv.cliche : "");
        eventBanner.textContent = evLabel;
        eventBanner.title = activeEv.summary || evLabel;
        eventBanner.classList.remove("is-hidden");
      } else {
        eventBanner.textContent = "";
        eventBanner.title = "";
        eventBanner.classList.add("is-hidden");
      }
    }

    var enabledLoreCount = (story.lorebook || []).filter(function (e) {
      return e && e.enabled && (String(e.title || "").trim() || String(e.content || "").trim());
    }).length;
    var btnComposerLore = byId("btnTriggerLoreEvent");
    if (btnComposerLore) {
      btnComposerLore.disabled = Boolean(state.isBusy || state.streaming || enabledLoreCount === 0);
      btnComposerLore.title = enabledLoreCount === 0
        ? "Aggiungi o attiva almeno una voce nel Lorebook (Pannello Regia → Memoria & Lore) per lanciare un evento"
        : ("Chiede subito all'AI Regista di creare un evento dal Lorebook (" + enabledLoreCount + (enabledLoreCount === 1 ? " voce attiva" : " voci attive") + ")");
    }

    updateAiNotReadyUI();

    var simChk = byId("chkSimulationMode");
    if (simChk) {
      simChk.checked = Boolean(state.simulationMode);
    }

    // Banner Scenario (solo se scenario_id è presente e valido)
    if (scenario) {
      var banner = el("div", { className: "scene-banner" }, [
        el("strong", { text: "Scenario (" + scenario.title + "): " }),
        doc.createTextNode([scenario.setting, scenario.atmosphere].filter(Boolean).join(" "))
      ]);
      container.appendChild(banner);
    }

    // Stato guida se 0 personaggi AI attivi nella storia
    if (activeChars.length === 0) {
      var guideBanner = el("div", { className: "guidance-banner" }, [
        el("div", { className: "col-grow" }, [
          el("strong", { text: "Nessun personaggio AI attivo in questa scena. " }),
          doc.createTextNode(
            state.characters.length > 0
              ? "Seleziona almeno un personaggio dal Pannello Regia o dall'Archivio prima di inviare un messaggio."
              : "Crea un nuovo personaggio AI nell'Archivio per iniziare a dialogare."
          )
        ]),
        el("div", { className: "row-wrap" }, [
          state.characters.length > 0
            ? el("button", {
                type: "button",
                className: "btn btn-sm btn-soft",
                text: "Scegli personaggi",
                onClick: function () {
                  setArchiveTab("personaggi");
                  if (isNarrowViewport()) {
                    toggleSidebar("left");
                  }
                }
              })
            : el("button", {
                type: "button",
                className: "btn btn-sm btn-primary",
                text: "+ Crea personaggio AI",
                onClick: function () { openCharacterModal(null); }
              })
        ])
      ]);
      container.appendChild(guideBanner);
    }

    // Messaggi della storia
    if ((!story.messages || story.messages.length === 0) && !state.streaming) {
      var chosenFirstChar = state.composerTargetCharId
        ? activeChars.find(function (c) { return c.id === state.composerTargetCharId; })
        : null;
      var openingChar = chosenFirstChar || activeChars[0] || null;
      var canAiFirstMove = Boolean(!state.isBusy && activeChars.length > 0);
      var targetSummaryNode = openingChar
        ? el("div", { className: "empty-guide-target" }, [
            doc.createTextNode(
              chosenFirstChar
                ? "Se scegli l'AI, aprirà (selettore «Risponde:»): "
                : "Se scegli l'AI, aprirà la scena: "
            ),
            el("strong", { text: openingChar.name })
          ])
        : el("div", { className: "empty-guide-target" }, [
            doc.createTextNode("Nessun personaggio AI attivo in scena: selezionane almeno uno prima di cedere la prima mossa.")
          ]);

      container.appendChild(el("div", { className: "empty-guide empty-guide-scene" }, [
        el("h3", { className: "empty-guide-title", text: "La scena è pronta — scegli chi inizia" }),
        el("p", {
          className: "empty-guide-text",
          text: "Nessun messaggio iniziale automatico: puoi scrivere tu la prima azione o battuta qui sotto, oppure cedere la prima mossa all'AI."
        }),
        targetSummaryNode,
        el("div", { className: "empty-guide-actions" }, [
          el("button", {
            type: "button",
            id: "btnAiFirstMove",
            className: "btn btn-primary",
            text: state.isBusy ? "Avvio prima mossa AI…" : "Cedi la prima mossa all'AI",
            disabled: !canAiFirstMove,
            onClick: handleAiFirstMove
          })
        ])
      ]));
    } else if (story.messages && story.messages.length > 0) {
      story.messages.forEach(function (m, msgIndex) {
        var isUser = m.role === "user";
        var isStreamingThis = Boolean(state.streaming && state.streaming.messageId === m.id);
        var isEditing = state.editingMsgId === m.id && !isStreamingThis;
        var variants = Array.isArray(m.variants) && m.variants.length > 0 ? m.variants : [""];
        var vIdx = clampInt(m.active_variant, 0, variants.length - 1, 0);
        var currentText = isStreamingThis ? (state.streaming.text || variants[vIdx] || "") : (variants[vIdx] || "");

        var avatar = el("div", { className: "avatar avatar-sm", text: m.avatar_initials || (isUser ? "TU" : "AI") });
        applyAvatarAccent(avatar, m.avatar_accent, isUser ? "#8E8578" : "#D4A359");

        var headerChildren = [
          el("div", { className: "msg-speaker" }, [
            avatar,
            el("div", {}, [
              el("span", { className: "msg-name", text: m.speaker_name || (isUser ? "Utente" : "Personaggio") }),
              el("span", {
                className: "msg-role-tag",
                text: " · " + (isUser ? "Tu" : "AI Attore") + (m.timestamp ? " · " + m.timestamp : "")
              })
            ])
          ])
        ];

        if (isStreamingThis) {
          headerChildren.push(el("span", { className: "streaming-badge" }, [
            el("span", { className: "streaming-pulse", attrs: { "aria-hidden": "true" } }),
            doc.createTextNode("Sta scrivendo…")
          ]));
        } else if (!isUser && variants.length > 1) {
          headerChildren.push(el("span", {
            className: "variant-pager",
            title: "Naviga tra le varianti generate"
          }, [
            el("button", {
              type: "button",
              text: "‹",
              disabled: vIdx <= 0 || state.isBusy,
              attrs: { "aria-label": "Variante precedente" },
              onClick: function () { handleChangeVariant(m.id, vIdx - 1); }
            }),
            el("span", { text: (vIdx + 1) + " / " + variants.length }),
            el("button", {
              type: "button",
              text: "›",
              disabled: vIdx >= variants.length - 1 || state.isBusy,
              attrs: { "aria-label": "Variante successiva" },
              onClick: function () { handleChangeVariant(m.id, vIdx + 1); }
            })
          ]));
        }

        var articleChildren = [
          el("div", { className: "msg-header" }, headerChildren)
        ];

        if (isEditing) {
          var editBox = el("textarea", {
            id: "editBox_" + m.id,
            className: "msg-edit-box",
            value: currentText
          });
          articleChildren.push(editBox);
          articleChildren.push(el("div", { className: "row-wrap mt-md" }, [
            el("button", {
              type: "button",
              className: "btn btn-xs btn-primary",
              text: "Salva modifica",
              onClick: function () { handleSaveEditMessage(m.id, editBox.value); }
            }),
            el("button", {
              type: "button",
              className: "btn btn-xs",
              text: "Annulla",
              onClick: function () {
                state.lastScrollAnchorMsgId = m.id;
                state.editingMsgId = null;
                renderCenterStage();
              }
            })
          ]));
        } else {
          var bodyEl = el("div", { className: "msg-body-flow" });
          renderNarrativeTokens(bodyEl, currentText);
          articleChildren.push(bodyEl);

          var actionButtons = [];
          if (!isUser) {
            actionButtons.push(el("button", {
              type: "button",
              className: "btn btn-xs btn-ghost",
              text: "↻ Rigenera",
              disabled: state.isBusy,
              onClick: function () { handleRegenerateMessage(m.id); }
            }));
          }
          actionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: "✎ Modifica",
            disabled: state.isBusy,
            onClick: function () {
              state.lastScrollAnchorMsgId = m.id;
              state.editingMsgId = m.id;
              renderCenterStage();
            }
          }));
          var isExtractingThis = state.loreExtractingMsgId === m.id;
          actionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: isExtractingThis ? "📜 Salvataggio nel Lorebook…" : "📜 Al Lorebook",
            title: "L'AI Regista trasforma questo momento in una nuova voce del Lorebook (i pensieri privati ((...)) restano esclusi)",
            disabled: state.isBusy || Boolean(state.loreExtractingMsgId),
            onClick: function () { handleExtractLoreFromMessage(story.id, m.id); }
          }));
          actionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: "↩ Torna a questo punto",
            disabled: state.isBusy,
            onClick: function () { handleRequestRewind(story, m.id, msgIndex); }
          }));

          articleChildren.push(el("div", { className: "msg-footer" }, [
            el("div", { className: "msg-actions" }, actionButtons)
          ]));
        }

        var article = el("article", {
          className: "msg " + (isUser ? "msg-user" : "msg-ai") + (isStreamingThis ? " msg-streaming" : ""),
          attrs: { "data-msg-id": m.id }
        }, articleChildren);
        container.appendChild(article);
      });
    }

    container.setAttribute("data-rendered-story-id", story.id);

    // Scroll al fondo quando l'utente ha inviato/avviato un turno (e sta ancora seguendo il fondo);
    // altrimenti ripristina la posizione di scroll in modo sincrono (bypassando scroll-behavior: smooth).
    var shouldSnapToBottom = Boolean(
      !state.editingMsgId &&
      !anchorMsgId &&
      (state.pendingScrollToBottom || (sameStory && state.autoFollowBottom && (state.isBusy || state.streaming)))
    );

    if (shouldSnapToBottom && scroller) {
      scrollNarrativeToBottomImmediate(scroller);
      state.pendingScrollToBottom = false;
    } else if (sameStory && scroller && prevScrollTop !== null) {
      var prevScrollBehavior = scroller.style.scrollBehavior;
      scroller.style.scrollBehavior = "auto";
      scroller.scrollTop = prevScrollTop;
      if (anchorMsgId && anchorRelTop !== null) {
        var nextAnchorEl = findMessageArticleById(container, anchorMsgId);
        if (nextAnchorEl) {
          var nextRelTop = nextAnchorEl.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
          var delta = nextRelTop - anchorRelTop;
          if (Math.abs(delta) > 1) {
            scroller.scrollTop += delta;
          }
        }
      }
      // Forza il commit sincrono del layout prima di ripristinare lo scroll-behavior precedente
      void scroller.offsetTop;
      scroller.style.scrollBehavior = prevScrollBehavior;
    }
    if (state.editingMsgId) {
      var activeEditBox = byId("editBox_" + state.editingMsgId);
      if (activeEditBox && doc.activeElement !== activeEditBox) {
        try {
          activeEditBox.focus({ preventScroll: true });
        } catch (_) {
          // Fallback browser senza opzione preventScroll
        }
      }
    }

    var sendBtn = byId("btnSend");
    var stopBtn = byId("btnStopGeneration");
    var isStreamingNow = Boolean(state.isBusy || state.streaming);
    if (sendBtn) {
      sendBtn.disabled = isStreamingNow || state.characters.length === 0;
      sendBtn.textContent = isStreamingNow ? "Invio…" : "Invia";
      sendBtn.classList.toggle("is-hidden", isStreamingNow);
    }
    if (stopBtn) {
      stopBtn.classList.toggle("is-hidden", !isStreamingNow);
      stopBtn.disabled = Boolean(state.streaming && state.streaming.stoppedRequested);
      stopBtn.textContent = (state.streaming && state.streaming.stoppedRequested) ? "Interruzione…" : "■ Interrompi";
    }
  }

  /* ========================================================================
     Colonna Destra: Pannello Regia & Memoria / Lorebook
     ======================================================================== */
  function setRightTab(tabName) {
    state.rightTab = tabName;
    var buttons = doc.querySelectorAll("[data-right-tab]");
    for (var i = 0; i < buttons.length; i += 1) {
      var btn = buttons[i];
      var active = btn.getAttribute("data-right-tab") === tabName;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", String(active));
    }
    renderRightPanel();
  }

  function renderRightPanel() {
    var container = byId("rightPanelContent");
    if (!container) {
      return;
    }
    var prevTab = container.getAttribute("data-rendered-tab") || "";
    var prevRightScroll = prevTab === state.rightTab ? container.scrollTop : 0;
    clearNode(container);

    var story = getActiveStory();
    if (!story) {
      container.setAttribute("data-rendered-tab", state.rightTab);
      container.appendChild(el("p", {
        className: "help-note",
        text: "Seleziona o crea una storia per configurare regia, memoria e Lorebook."
      }));
      return;
    }

    if (state.rightTab === "regia") {
      // 1. Modalità Esplicita
      var explicitOn = Boolean(story.settings.explicit_mode);
      var explicitSwitch = el("input", {
        type: "checkbox",
        id: "switchExplicit",
        checked: explicitOn,
        attrs: { "aria-label": "Attiva o disattiva Modalità Esplicita" },
        onChange: function (ev) {
          handleUpdateStorySettings({ explicit_mode: Boolean(ev.currentTarget.checked) },
            ev.currentTarget.checked ? "Modalità Esplicita attivata." : "Modalità Esplicita disattivata.");
        }
      });

      container.appendChild(el("section", {
        className: "panel-card" + (explicitOn ? " panel-card-explicit" : ""),
        attrs: { "aria-label": "Modalità Esplicita" }
      }, [
        el("div", { className: "switch-row" }, [
          el("div", { className: "switch-meta" }, [
            el("label", { htmlFor: "switchExplicit", className: "switch-label", text: "Modalità Esplicita" }),
            el("span", {
              className: "switch-state-text",
              text: explicitOn ? "Attiva (accento bordeaux)" : "Disattivata (accento oro)"
            })
          ]),
          el("label", { className: "switch" }, [
            explicitSwitch,
            el("span", { className: "switch-track" })
          ])
        ]),
        el("p", {
          className: "help-note",
          text: explicitOn
            ? "Contenuti adulti espliciti consentiti con cura stilistica e coerenza."
            : "Tono narrativo standard senza scene esplicite."
        })
      ]));

      // 2. Stile Letterario (tutti e 7 inclusi fantasy_epico e personalizzato)
      var currentStyle = normalizeStyleKey(story.settings.literary_style);
      var styleMeta = getStyleMeta(currentStyle);
      var styleChips = el("div", { className: "chip-grid", attrs: { role: "group", "aria-label": "Stile letterario" } });
      LITERARY_STYLES.forEach(function (st) {
        var active = currentStyle === st.id;
        styleChips.appendChild(el("button", {
          type: "button",
          className: "chip" + (active ? " active" : ""),
          text: st.label,
          attrs: { "aria-pressed": String(active) },
          onClick: function () {
            handleUpdateStorySettings({ literary_style: st.id }, "Stile impostato su " + st.label + ".");
          }
        }));
      });

      var styleCardChildren = [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Stile Letterario" })
        ]),
        styleChips,
        el("p", { className: "help-note", text: styleMeta.hint })
      ];

      if (currentStyle === "personalizzato") {
        var customPromptInput = el("textarea", {
          id: "customStyleInput",
          className: "textarea",
          value: story.settings.custom_style_prompt || "",
          placeholder: "Es. Prosa asciutta come un romanzo poliziesco italiano anni '70..."
        });
        styleCardChildren.push(el("div", { className: "field" }, [
          el("label", { htmlFor: "customStyleInput", text: "Istruzione di stile personale" }),
          customPromptInput,
          el("button", {
            type: "button",
            className: "btn btn-xs btn-soft mt-sm",
            text: "Salva stile personale",
            onClick: function () {
              handleUpdateStorySettings({ custom_style_prompt: customPromptInput.value }, "Istruzione di stile personale salvata.");
            }
          })
        ]));
      }
      container.appendChild(el("section", { className: "panel-card" }, styleCardChildren));

      // 3. Tu Interpreti
      var personaSelect = el("select", {
        id: "selectStoryUserPersona",
        className: "select",
        onChange: function (ev) {
          handleSetStoryUserPersona(ev.currentTarget.value);
        }
      });
      state.personas.forEach(function (p) {
        personaSelect.appendChild(el("option", {
          value: p.id,
          text: p.name,
          selected: p.id === story.user_persona_id
        }));
      });

      container.appendChild(el("section", { className: "panel-card" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Tu Interpreti (Utente)" })
        ]),
        el("div", { className: "field" }, [personaSelect]),
        el("p", {
          className: "help-note",
          text: "L'AI non scriverà mai azioni o parole al posto del tuo personaggio."
        })
      ]));

      // 4. Personaggi AI in Scena (multi-personaggio)
      var charChips = el("div", { className: "chip-grid" });
      if (state.characters.length === 0) {
        charChips.appendChild(el("span", { className: "help-note", text: "Nessun personaggio AI creato." }));
      } else {
        state.characters.forEach(function (c) {
          var inScene = story.active_character_ids.indexOf(c.id) !== -1;
          charChips.appendChild(el("button", {
            type: "button",
            className: "chip" + (inScene ? " active" : ""),
            text: (inScene ? "✓ " : "+ ") + c.name.split(" ")[0],
            attrs: { "aria-pressed": String(inScene) },
            onClick: function () { handleToggleCharacterInStory(c.id); }
          }));
        });
      }

      container.appendChild(el("section", { className: "panel-card" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Personaggi AI in Scena" }),
          el("span", { className: "help-note", text: story.active_character_ids.length + " attivi" })
        ]),
        charChips,
        el("p", { className: "help-note", text: "Attiva uno o più personaggi per scene corali." })
      ]));

      // 5. Ritmo & Narrazione (POV, lunghezza, creatività)
      var povSelect = el("select", {
        id: "selectPov",
        className: "select",
        onChange: function (ev) { handleUpdateStorySettings({ pov: ev.currentTarget.value }, "Punto di vista aggiornato."); }
      }, [
        el("option", { value: "third_person", text: "Terza persona (romanzo)", selected: story.settings.pov === "third_person" }),
        el("option", { value: "first_person", text: "Prima persona (io narrante)", selected: story.settings.pov === "first_person" })
      ]);

      var lenSelect = el("select", {
        id: "selectLength",
        className: "select",
        onChange: function (ev) { handleUpdateStorySettings({ response_length: ev.currentTarget.value }, "Lunghezza risposte aggiornata."); }
      }, [
        el("option", { value: "short", text: "Breve e scattante", selected: story.settings.response_length === "short" }),
        el("option", { value: "medium", text: "Equilibrata", selected: story.settings.response_length === "medium" }),
        el("option", { value: "long", text: "Estesa / Letteraria", selected: story.settings.response_length === "long" })
      ]);

      var creatSelect = el("select", {
        id: "selectCreativity",
        className: "select",
        onChange: function (ev) { handleUpdateStorySettings({ creativity: ev.currentTarget.value }, "Creatività aggiornata."); }
      }, [
        el("option", { value: "precise", text: "Coerente e fedele", selected: story.settings.creativity === "precise" }),
        el("option", { value: "balanced", text: "Equilibrata", selected: story.settings.creativity === "balanced" }),
        el("option", { value: "vivid", text: "Vivida e creativa", selected: story.settings.creativity === "vivid" })
      ]);

      container.appendChild(el("section", { className: "panel-card" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Ritmo & Narrazione" })
        ]),
        el("div", { className: "field" }, [
          el("label", { htmlFor: "selectPov", text: "Punto di vista" }),
          povSelect
        ]),
        el("div", { className: "field" }, [
          el("label", { htmlFor: "selectLength", text: "Lunghezza risposte" }),
          lenSelect
        ]),
        el("div", { className: "field" }, [
          el("label", { htmlFor: "selectCreativity", text: "Creatività" }),
          creatSelect
        ])
      ]));

      // 6. Doppia AI Locale (Attore VRAM + Regista RAM) & Controllo Live
      var hwInfo = (state.appInfo && state.appInfo.hardware) || {};
      var dualAi = getDualAiState();
      var actorStatus = dualAi.actor_status || "standby";
      var directorStatus = state.directorEnabled ? (dualAi.director_status || "standby") : "disabled";
      var actorModelObj = getActiveModelForRole("actor");
      var directorModelObj = getActiveModelForRole("director");
      var actorModelLabel = dualAi.actor_model_name || (actorModelObj && actorModelObj.name) || "Nessun modello attivo";
      var directorModelLabel = dualAi.director_model_name || (directorModelObj && directorModelObj.name) || "Nessun modello attivo";
      var actorVramEst = formatMemGb(dualAi.actor_vram_estimated_mb || (actorModelObj && actorModelObj.mem_estimated_mb));
      var directorRamEst = formatMemGb(dualAi.director_ram_estimated_mb || (directorModelObj && directorModelObj.mem_estimated_mb));
      var gpuSummary = (hwInfo.gpu_name ? hwInfo.gpu_name : (dualAi.actor_device || "GPU CUDA")) +
        (hwInfo.vram_total_mb > 0 ? " · VRAM " + formatMemPair(hwInfo.vram_used_mb, hwInfo.vram_total_mb) : "");
      var ramSummary = (hwInfo.ram_total_mb > 0 ? "RAM PC " + formatMemPair(hwInfo.ram_used_mb, hwInfo.ram_total_mb) : (dualAi.director_device || "CPU + RAM"));

      var actorActionButtons = [];
      if (actorStatus === "ready") {
        actorActionButtons.push(el("button", {
          type: "button",
          className: "btn btn-xs btn-soft",
          text: "↻ Riavvia",
          onClick: function () { handleRestartAiRole("actor"); }
        }));
        actorActionButtons.push(el("button", {
          type: "button",
          className: "btn btn-xs btn-ghost",
          text: "■ Ferma",
          onClick: function () { handleStopAiRole("actor"); }
        }));
      } else if (actorStatus === "starting") {
        actorActionButtons.push(el("button", {
          type: "button",
          className: "btn btn-xs btn-soft",
          disabled: true
        }, makeSpinnerNodes("Avvio in corso…")));
        actorActionButtons.push(el("button", {
          type: "button",
          className: "btn btn-xs btn-ghost",
          text: "■ Ferma",
          onClick: function () { handleStopAiRole("actor"); }
        }));
      } else {
        actorActionButtons.push(el("button", {
          type: "button",
          className: "btn btn-xs btn-primary",
          text: "▶ Avvia Attore",
          onClick: function () { handleStartAiRole("actor"); }
        }));
      }

      var directorToggle = el("input", {
        type: "checkbox",
        id: "switchDirectorGlobal",
        checked: state.directorEnabled,
        attrs: { "aria-label": "Attiva o disattiva AI Regista in RAM" },
        onChange: function (ev) { handleToggleDirectorGlobal(Boolean(ev.currentTarget.checked)); }
      });

      var directorActionButtons = [];
      if (state.directorEnabled) {
        if (directorStatus === "ready") {
          directorActionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-soft",
            text: "↻ Riavvia",
            onClick: function () { handleRestartAiRole("director"); }
          }));
          directorActionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: "■ Ferma",
            onClick: function () { handleStopAiRole("director"); }
          }));
        } else if (directorStatus === "starting") {
          directorActionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-soft",
            disabled: true
          }, makeSpinnerNodes("Avvio in corso…")));
          directorActionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-ghost",
            text: "■ Ferma",
            onClick: function () { handleStopAiRole("director"); }
          }));
        } else {
          directorActionButtons.push(el("button", {
            type: "button",
            className: "btn btn-xs btn-soft",
            text: "▶ Avvia Regista",
            onClick: function () { handleStartAiRole("director"); }
          }));
        }
      }

      var preTurnEnabled = story.settings.pre_turn_director !== false;
      var preTurnSwitch = el("input", {
        type: "checkbox",
        id: "switchPreTurnDirector",
        checked: Boolean(preTurnEnabled),
        disabled: !state.directorEnabled,
        attrs: { "aria-label": "Attiva o disattiva Coerenza Massima (Regia Pre-Turno)" },
        onChange: function (ev) {
          var on = Boolean(ev.currentTarget.checked);
          handleUpdateStorySettings(
            { pre_turn_director: on },
            on
              ? "Coerenza Massima (Regia Pre-Turno) attivata."
              : "Coerenza Massima (Regia Pre-Turno) disattivata."
          );
        }
      });

      var loreEventsEnabled = story.settings.lore_events_enabled !== false;
      var autoLoreArchiveEnabled = story.settings.auto_lore_archive !== false;
      var loreEventsFreq = story.settings.lore_events_frequency || "medium";
      var usableLoreCount = (story.lorebook || []).filter(function (e) {
        return e && e.enabled && (String(e.title || "").trim() || String(e.content || "").trim());
      }).length;
      var autoLoreArchiveSwitch = el("input", {
        type: "checkbox",
        id: "switchAutoLoreArchive",
        checked: Boolean(autoLoreArchiveEnabled),
        disabled: !state.directorEnabled,
        attrs: { "aria-label": "Attiva o disattiva archiviazione automatica nel Lorebook" },
        onChange: function (ev) {
          var on = Boolean(ev.currentTarget.checked);
          handleUpdateStorySettings(
            { auto_lore_archive: on },
            on
              ? "Archiviazione automatica nel Lorebook (archetipi di genere) attivata."
              : "Archiviazione automatica nel Lorebook disattivata."
          );
        }
      });
      var loreEventsSwitch = el("input", {
        type: "checkbox",
        id: "switchLoreEventsEnabled",
        checked: Boolean(loreEventsEnabled),
        disabled: !state.directorEnabled,
        attrs: { "aria-label": "Attiva o disattiva Eventi dal Lorebook (Regia)" },
        onChange: function (ev) {
          var on = Boolean(ev.currentTarget.checked);
          handleUpdateStorySettings(
            { lore_events_enabled: on },
            on
              ? "Eventi automatici dal Lorebook attivati."
              : "Eventi automatici dal Lorebook disattivati."
          );
        }
      });

      var loreFreqOptions = [
        { id: "low", label: "Raro" },
        { id: "medium", label: "Equilibrato" },
        { id: "high", label: "Vivace" }
      ];
      var loreFreqSegmented = el(
        "div",
        { className: "segmented", attrs: { role: "group", "aria-label": "Ritmo eventi Lorebook" } },
        loreFreqOptions.map(function (opt) {
          var isSel = loreEventsFreq === opt.id;
          return el("button", {
            type: "button",
            className: "segmented-btn" + (isSel ? " active" : ""),
            text: opt.label,
            disabled: !state.directorEnabled || !loreEventsEnabled,
            attrs: { "aria-pressed": String(isSel) },
            onClick: function () {
              handleUpdateStorySettings(
                { lore_events_frequency: opt.id },
                "Ritmo eventi Lorebook: " + opt.label + "."
              );
            }
          });
        })
      );

      var simSwitch = el("input", {
        type: "checkbox",
        id: "switchSimPanel",
        checked: Boolean(state.simulationMode),
        attrs: { "aria-label": "Modalità prova senza modelli (simulata)" },
        onChange: function (ev) { handleToggleSimulationMode(Boolean(ev.currentTarget.checked)); }
      });

      container.appendChild(el("section", { className: "panel-card" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Doppia AI Locale" }),
          el("span", {
            className: statusPillClass(actorStatus),
            text: actorStatus === "ready" ? "Attore Pronto" : formatAiStatusLabel(actorStatus)
          })
        ]),
        el("div", { className: "ai-slot" + (actorStatus === "starting" ? " is-starting" : "") }, [
          el("div", { className: "ai-slot-top" }, [
            el("span", { className: "ai-slot-name", text: "AI Attore (GPU VRAM)" }),
            el("span", { className: statusDotClass(actorStatus), attrs: { "aria-hidden": "true" } })
          ]),
          el("span", { className: "ai-slot-device", text: gpuSummary }),
          el("span", {
            className: "ai-slot-phase",
            text: actorStatus === "starting"
              ? "Caricamento modello in GPU VRAM in corso… (attendi qualche secondo)"
              : ("Modello: " + actorModelLabel + (actorVramEst ? " (~" + actorVramEst + " VRAM)" : ""))
          }),
          actorStatus === "ready" && dualAi.actor_status_message
            ? el("span", { className: "ai-slot-device", text: dualAi.actor_status_message })
            : null,
          actorStatus === "starting" ? el("div", { className: "ai-loading-bar" }, [el("span")]) : null,
          el("div", { className: "ai-slot-actions" }, actorActionButtons)
        ]),
        el("div", { className: "ai-slot" + (directorStatus === "starting" ? " is-starting" : "") }, [
          el("div", { className: "switch-row" }, [
            el("div", { className: "stack-sm" }, [
              el("div", { className: "row-inline" }, [
                el("span", { className: "ai-slot-name", text: "AI Regista (CPU + RAM)" }),
                el("span", { className: statusDotClass(directorStatus), attrs: { "aria-hidden": "true" } })
              ]),
              el("span", { className: "ai-slot-device", text: ramSummary })
            ]),
            el("label", { className: "switch switch-compact" }, [
              directorToggle,
              el("span", { className: "switch-track" })
            ])
          ]),
          el("span", {
            className: "ai-slot-phase",
            text: !state.directorEnabled
              ? "Disattivata nelle preferenze locali"
              : (directorStatus === "starting"
                ? "Caricamento modello in RAM/CPU in corso… (attendi qualche secondo)"
                : ("Modello: " + directorModelLabel + (directorRamEst ? " (~" + directorRamEst + " RAM)" : "")))
          }),
          state.directorEnabled && directorStatus === "ready" && dualAi.director_status_message
            ? el("span", { className: "ai-slot-device", text: dualAi.director_status_message })
            : null,
          directorStatus === "starting" ? el("div", { className: "ai-loading-bar" }, [el("span")]) : null,
          directorActionButtons.length > 0 ? el("div", { className: "ai-slot-actions" }, directorActionButtons) : null
        ]),
        el("div", { className: "ai-slot" }, [
          el("div", { className: "switch-row" }, [
            el("div", { className: "stack-sm" }, [
              el("span", { className: "ai-slot-name", text: "Coerenza Massima (Regia Pre-Turno)" }),
              el("span", {
                className: "ai-slot-device",
                text: "Prima che l'Attore risponda, la Regista verifica posizioni, barriere visive, percezione e stato fisico."
              })
            ]),
            el("label", { className: "switch switch-compact" }, [
              preTurnSwitch,
              el("span", { className: "switch-track" })
            ])
          ])
        ]),
        el("div", { className: "ai-slot" }, [
          el("div", { className: "switch-row" }, [
            el("div", { className: "stack-sm" }, [
              el("span", { className: "ai-slot-name", text: "Auto-salvataggio nel Lorebook (Archetipi)" }),
              el("span", {
                className: "ai-slot-device",
                text: "La Regista archivia automaticamente nel Lorebook oggetti chiave, segreti, patti e svolte secondo i cliché del genere."
              })
            ]),
            el("label", { className: "switch switch-compact" }, [
              autoLoreArchiveSwitch,
              el("span", { className: "switch-track" })
            ])
          ])
        ]),
        el("div", { className: "ai-slot" }, [
          el("div", { className: "switch-row" }, [
            el("div", { className: "stack-sm" }, [
              el("span", { className: "ai-slot-name", text: "Eventi dal Lorebook (Cliché Narrativi)" }),
              el("span", {
                className: "ai-slot-device",
                text: "La Regista sfrutta le voci attive del Lorebook e i classici cliché della narrazione per creare imprevisti credibili."
              })
            ]),
            el("label", { className: "switch switch-compact" }, [
              loreEventsSwitch,
              el("span", { className: "switch-track" })
            ])
          ]),
          el("div", { className: "control-row" }, [
            el("span", { className: "control-label", text: "Ritmo eventi" }),
            loreFreqSegmented
          ]),
          el("button", {
            type: "button",
            id: "btnPanelTriggerLoreEvent",
            className: "btn btn-xs btn-lore-event btn-block",
            disabled: Boolean(state.isBusy || state.streaming || usableLoreCount === 0),
            text: usableLoreCount > 0
              ? ("⚡ Lancia evento ora (" + usableLoreCount + (usableLoreCount === 1 ? " voce Lorebook)" : " voci Lorebook)"))
              : "⚡ Lancia evento ora (aggiungi una voce al Lorebook)",
            onClick: handleTriggerLoreEvent
          })
        ]),
        el("label", { className: "checkbox-row" }, [
          simSwitch,
          doc.createTextNode("Modalità prova senza modelli (simulata)")
        ]),
        el("button", {
          type: "button",
          id: "btnQuickOpenModels",
          className: "btn btn-sm btn-soft btn-block",
          text: "Apri Gestore Modelli AI",
          onClick: openModelsModal
        })
      ]));

      // 7. Aspetto e Lettura (persistito su SQLite)
      var currentTheme = state.preferences.theme === "light" ? "light" : "dark";
      var currentFont = state.preferences.font_family === "sans" ? "sans" : "serif";
      var uiFontSize = clampInt(state.preferences.font_size_px, FONT_SIZE_UI_MIN, FONT_SIZE_UI_MAX, 17);

      container.appendChild(el("section", { className: "panel-card" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Aspetto e Lettura" })
        ]),
        el("div", { className: "control-row" }, [
          el("span", { className: "control-label", text: "Tema" }),
          el("div", { className: "segmented", attrs: { role: "group", "aria-label": "Tema" } }, [
            el("button", {
              type: "button",
              className: "segmented-btn" + (currentTheme === "dark" ? " active" : ""),
              text: "Scuro",
              attrs: { "aria-pressed": String(currentTheme === "dark") },
              onClick: function () { handleUpdatePreferences({ theme: "dark" }); }
            }),
            el("button", {
              type: "button",
              className: "segmented-btn" + (currentTheme === "light" ? " active" : ""),
              text: "Chiaro",
              attrs: { "aria-pressed": String(currentTheme === "light") },
              onClick: function () { handleUpdatePreferences({ theme: "light" }); }
            })
          ])
        ]),
        el("div", { className: "control-row" }, [
          el("span", { className: "control-label", text: "Carattere" }),
          el("div", { className: "segmented", attrs: { role: "group", "aria-label": "Carattere" } }, [
            el("button", {
              type: "button",
              className: "segmented-btn" + (currentFont === "serif" ? " active" : ""),
              text: "Serif",
              attrs: { "aria-pressed": String(currentFont === "serif") },
              onClick: function () { handleUpdatePreferences({ font_family: "serif" }); }
            }),
            el("button", {
              type: "button",
              className: "segmented-btn" + (currentFont === "sans" ? " active" : ""),
              text: "Sans",
              attrs: { "aria-pressed": String(currentFont === "sans") },
              onClick: function () { handleUpdatePreferences({ font_family: "sans" }); }
            })
          ])
        ]),
        el("div", { className: "control-row" }, [
          el("span", { className: "control-label", text: "Dimensione testo" }),
          el("div", { className: "font-size-stepper", attrs: { role: "group", "aria-label": "Dimensione testo" } }, [
            el("button", {
              type: "button",
              className: "btn btn-xs",
              text: "A-",
              disabled: uiFontSize <= FONT_SIZE_UI_MIN,
              onClick: function () { handleUpdatePreferences({ font_size_px: Math.max(FONT_SIZE_UI_MIN, uiFontSize - 1) }); }
            }),
            el("span", { className: "font-size-readout", text: (state.preferences.font_size_px || 17) + "px" }),
            el("button", {
              type: "button",
              className: "btn btn-xs",
              text: "A+",
              disabled: uiFontSize >= FONT_SIZE_UI_MAX,
              onClick: function () { handleUpdatePreferences({ font_size_px: Math.min(FONT_SIZE_UI_MAX, uiFontSize + 1) }); }
            })
          ])
        ])
      ]));
      container.setAttribute("data-rendered-tab", state.rightTab);
      container.scrollTop = prevRightScroll;
      return;
    }

    // Tab Memoria & Lore
    var summaryBox = el("textarea", {
      id: "memorySummaryInput",
      className: "textarea",
      rows: 4,
      value: (story.memory && story.memory.summary) || ""
    });
    var notesBox = el("textarea", {
      id: "memoryNotesInput",
      className: "textarea",
      rows: 3,
      placeholder: "Luoghi, porte, abbigliamento, azioni in corso e limiti di percezione…",
      value: (story.memory && story.memory.director_notes) || ""
    });
    var lockCheck = el("input", {
      type: "checkbox",
      id: "memoryLockCheck",
      checked: Boolean(story.memory && story.memory.locked_by_user)
    });

    container.appendChild(el("section", { className: "panel-card" }, [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Memoria Automatica (Regista)" })
      ]),
      el("p", {
        className: "help-note",
        text: "Dopo ogni turno l'AI Regista aggiorna i fatti osservabili e lo Stato Fisico di Scena (senza mai includere i tuoi pensieri privati tra ((...)))."
      }),
      el("div", { className: "field" }, [
        el("label", { htmlFor: "memorySummaryInput", text: "Riassunto degli eventi (fatti osservabili)" }),
        summaryBox
      ]),
      el("div", { className: "field" }, [
        el("label", { htmlFor: "memoryNotesInput", text: "Stato fisico di scena & appunti di regia" }),
        notesBox
      ]),
      el("label", { className: "checkbox-row" }, [
        lockCheck,
        doc.createTextNode("Blocca modifiche automatiche del Regista")
      ]),
      el("div", { className: "row-inline" }, [
        el("button", {
          type: "button",
          className: "btn btn-sm btn-primary",
          text: "Salva Memoria",
          disabled: Boolean(state.regeneratingMemory),
          onClick: function () {
            handleSaveMemory(summaryBox.value, notesBox.value, lockCheck.checked);
          }
        }),
        el("button", {
          type: "button",
          id: "btnRegenerateMemory",
          className: "btn btn-sm btn-soft",
          text: state.regeneratingMemory ? "Rigenerazione…" : "↻ Rigenera Memoria",
          title: "Ricostruisce da zero Riassunto e Stato Fisico di Scena in italiano pulito a partire dagli ultimi scambi, dallo Scenario e dal Lorebook",
          disabled: Boolean(state.regeneratingMemory || state.isBusy || state.streaming),
          onClick: function () {
            handleRegenerateMemory(Boolean((story.memory && story.memory.locked_by_user) || lockCheck.checked));
          }
        })
      ])
    ]));

    container.appendChild(el("div", { className: "panel-heading" }, [
      el("h3", { className: "panel-title", text: "Lorebook (Mondo & Oggetti)" }),
      el("div", { className: "row-inline" }, [
        el("button", {
          type: "button",
          className: "btn btn-xs btn-lore-event",
          text: "⚡ Evento",
          title: "Chiede subito all'AI Regista di creare un evento usando una voce attiva del Lorebook",
          disabled: Boolean(state.isBusy || state.streaming || !(story.lorebook || []).some(function (e) { return e && e.enabled && (String(e.title || "").trim() || String(e.content || "").trim()); })),
          onClick: handleTriggerLoreEvent
        }),
        el("button", {
          type: "button",
          className: "btn btn-xs btn-primary",
          text: "+ Voce",
          onClick: function () { openLoreModal(null); }
        })
      ])
    ]));

    var loreStack = el("div", { className: "list-stack" });
    var loreEntries = Array.isArray(story.lorebook) ? story.lorebook : [];
    if (loreEntries.length === 0) {
      loreStack.appendChild(el("p", {
        className: "help-note",
        text: "Nessuna voce nel Lorebook per questa storia. Aggiungi luoghi, oggetti o segreti importanti."
      }));
    } else {
      loreEntries.forEach(function (entry) {
        var toggleCb = el("input", {
          type: "checkbox",
          checked: Boolean(entry.enabled),
          attrs: { "aria-label": "Attiva o disattiva " + entry.title },
          onChange: function (ev) {
            handleToggleLoreEntry(entry, Boolean(ev.currentTarget.checked));
          }
        });

        var chips = el("div", { className: "chip-grid" });
        if (entry.always_active) {
          chips.appendChild(el("span", { className: "pill pill-sm pill-accent", text: "Sempre attiva" }));
        }
        (entry.keywords || []).forEach(function (kw) {
          chips.appendChild(el("span", { className: "pill pill-sm", text: kw }));
        });

        loreStack.appendChild(el("div", { className: "panel-card" }, [
          el("div", { className: "list-item-row" }, [
            el("span", { className: "list-item-title", text: entry.title }),
            el("label", { className: "switch switch-compact" }, [
              toggleCb,
              el("span", { className: "switch-track" })
            ])
          ]),
          chips.childNodes.length > 0 ? chips : null,
          el("p", { className: "help-note", text: entry.content }),
          el("div", { className: "row-wrap" }, [
            el("button", {
              type: "button",
              className: "btn btn-xs btn-ghost",
              text: "Modifica",
              onClick: function () { openLoreModal(entry); }
            }),
            el("button", {
              type: "button",
              className: "btn btn-xs btn-ghost",
              text: "Elimina",
              onClick: function () { handleDeleteLoreEntry(entry.id); }
            })
          ])
        ]));
      });
    }
    container.appendChild(loreStack);
    container.setAttribute("data-rendered-tab", state.rightTab);
    container.scrollTop = prevRightScroll;
  }

  /* ========================================================================
     Azioni Backend IPC (Storie, Messaggi, Cast, Memoria, Lorebook, Preferenze)
     ======================================================================== */
  async function selectStory(storyId) {
    try {
      var loaded = await api().getStory(storyId);
      state.activeStoryId = loaded.id;
      state.activeStory = loaded;
      state.composerTargetCharId = "";
      replaceStoryInList(loaded);
      state.editingMsgId = null;
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      state.lastAppliedBottomScrollTop = 0;
      state.lastLoreEvent = null;
      state.preferences = await api().updatePreferences({ active_story_id: loaded.id });
      closeDrawers();
      renderAll();
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleUpdatePreferences(patch) {
    try {
      state.preferences = await api().updatePreferences(patch);
      applyVisualPreferences();
      renderRightPanel();
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleToggleDirectorGlobal(enabled) {
    try {
      var nextVal = await api().setDirectorEnabled(enabled);
      state.directorEnabled = Boolean(nextVal);
      if (state.activeStoryId) {
        var updatedStory = await api().updateStorySettings(state.activeStoryId, { director_enabled: state.directorEnabled });
        replaceStoryInList(updatedStory);
      }
      state.appInfo = await api().getAppInfo();
      renderAll();
      showToast(state.directorEnabled ? "AI Regista in RAM attivata." : "AI Regista in RAM disattivata.");
    } catch (err) {
      showToast(getErrorMessage(err));
      renderRightPanel();
    }
  }

  async function handleUpdateStorySettings(patch, toastMessage) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      var updated = await api().updateStorySettings(state.activeStoryId, patch);
      replaceStoryInList(updated);
      renderAll();
      if (toastMessage) {
        showToast(toastMessage);
      }
    } catch (err) {
      showToast(getErrorMessage(err));
      renderAll();
    }
  }

  async function handleSetStoryUserPersona(personaId) {
    await handleUpdateStorySettings({ user_persona_id: personaId }, "Personaggio utente della storia aggiornato.");
  }

  async function handleSetDefaultPersona(personaId) {
    try {
      await api().setDefaultPersona(personaId);
      state.personas = await api().listPersonas();
      renderAll();
      showToast("Personaggio predefinito aggiornato.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleToggleCharacterInStory(charId) {
    var story = getActiveStory();
    if (!story) {
      return;
    }
    var next = (story.active_character_ids || []).slice();
    var idx = next.indexOf(charId);
    if (idx >= 0) {
      if (next.length <= 1) {
        showToast("Mantieni almeno un personaggio AI in scena oppure aggiungine un altro prima di rimuoverlo.");
        return;
      }
      next.splice(idx, 1);
    } else {
      next.push(charId);
    }
    await handleUpdateStorySettings({ active_character_ids: next }, "Personaggi AI in scena aggiornati.");
  }

  function isActorNotReadyError(err, code) {
    var checkCodes = ["ACTOR_NOT_READY", "DIRECTOR_NOT_READY", "DUAL_AI_NOT_READY"];
    if (checkCodes.indexOf(code) !== -1) {
      return true;
    }
    if (err && checkCodes.indexOf(err.code) !== -1) {
      return true;
    }
    var msg = getErrorMessage(err);
    return checkCodes.some(function (c) { return msg.indexOf(c) !== -1; });
  }

  function handleToggleSimulationMode(enabled) {
    state.simulationMode = Boolean(enabled);
    saveSimulationPreference(state.simulationMode);
    if (state.simulationMode) {
      state.actorNeedsSetupAlert = false;
      closeModal("modalAiNotReady");
    }
    renderCenterStage();
    renderRightPanel();
    showToast(
      state.simulationMode
        ? "Modalità prova simulata attiva: puoi dialogare anche senza modelli .gguf."
        : "Modalità prova simulata disattivata: verrà usata l'AI locale reale."
    );
  }

  async function refreshAiRuntimeAndCatalog() {
    if (!api()) {
      return;
    }
    var jobs = [api().getAppInfo()];
    if (typeof api().getRuntimeStatus === "function") {
      jobs.push(api().getRuntimeStatus().catch(function () { return state.runtimeStatus; }));
    }
    if (typeof api().listModelsCatalog === "function") {
      jobs.push(api().listModelsCatalog().catch(function () { return state.models; }));
    }
    var res = await Promise.all(jobs);
    if (res[0]) {
      state.appInfo = res[0];
    }
    if (res.length > 1 && res[1]) {
      state.runtimeStatus = res[1];
    }
    if (res.length > 2 && Array.isArray(res[2])) {
      state.models = res[2];
    }
  }

  async function runRoleStartTransition(role, restartFirst) {
    if (state.startingRoles[role]) {
      return;
    }
    var roleLabel = role === "director"
      ? "AI Regista (RAM)"
      : (role === "vision" ? "Modello Vision (VRAM su richiesta)" : "AI Attore (GPU VRAM)");
    state.startingRoles[role] = true;
    renderAll();
    if (isModalOpen("modalModels")) {
      renderModelsModalSections();
    }
    showToast((restartFirst ? "Riavvio " : "Avvio ") + roleLabel + " in corso… caricamento del modello.");

    try {
      if (restartFirst) {
        await api().stopAiRole(role);
      }
      var snap = await api().startAiRole(role);
      state.startingRoles[role] = false;
      await refreshAiRuntimeAndCatalog();
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
      if (snap && snap.status === "ready") {
        showToast(roleLabel + (restartFirst ? " riavviata e pronta." : " avviata e pronta."));
      } else {
        showToast((snap && snap.status_message) || ("Impossibile avviare " + roleLabel + "."));
      }
    } catch (err) {
      state.startingRoles[role] = false;
      await refreshAiRuntimeAndCatalog().catch(function () {});
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
      showToast(getErrorMessage(err));
    }
  }

  async function handleStartAiRole(role) {
    if (role === "director" && !state.directorEnabled) {
      await handleToggleDirectorGlobal(true);
      updateAiNotReadyUI();
      return;
    }
    return runRoleStartTransition(role, false);
  }

  async function handleStartBothAiRoles() {
    var jobs = [];
    if (!isActorReady() && !state.startingRoles.actor) {
      jobs.push(runRoleStartTransition("actor", false));
    }
    if (!isDirectorReady() && !state.startingRoles.director) {
      if (!state.directorEnabled) {
        jobs.push(handleToggleDirectorGlobal(true));
      } else {
        jobs.push(runRoleStartTransition("director", false));
      }
    }
    await Promise.all(jobs);
    updateAiNotReadyUI();
  }

  async function handleStopAiRole(role) {
    state.startingRoles[role] = false;
    try {
      await api().stopAiRole(role);
      await refreshAiRuntimeAndCatalog();
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
      showToast(role === "director" ? "AI Regista (RAM) fermata." : "AI Attore (GPU VRAM) fermata.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleRestartAiRole(role) {
    return runRoleStartTransition(role, true);
  }

  function isNarrativeNearBottom(scroller) {
    if (!scroller) {
      return true;
    }
    return (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight) < 160;
  }

  function scrollNarrativeToBottomImmediate(scroller) {
    if (!scroller) {
      return;
    }
    var prevScrollBehavior = scroller.style.scrollBehavior;
    scroller.style.scrollBehavior = "auto";
    scroller.scrollTop = scroller.scrollHeight;
    void scroller.offsetTop;
    state.lastAppliedBottomScrollTop = scroller.scrollTop;
    scroller.style.scrollBehavior = prevScrollBehavior;
  }

  function scrollNarrativeToBottomIfNear(forceScroll) {
    var scroller = byId("narrativeScroll");
    if (!scroller) {
      return;
    }
    var shouldScroll = forceScroll ||
      state.autoFollowBottom ||
      (!(state.isBusy || state.streaming) && isNarrativeNearBottom(scroller));
    if (shouldScroll) {
      scrollNarrativeToBottomImmediate(scroller);
    }
  }

  function applyStreamingTokenToDom(messageId, fullText) {
    var container = byId("narrativeContainer");
    if (!container) {
      return false;
    }
    var articles = container.children;
    for (var i = 0; i < articles.length; i += 1) {
      if (articles[i].getAttribute("data-msg-id") === messageId) {
        var bodyEl = articles[i].querySelector(".msg-body-flow");
        if (bodyEl) {
          renderNarrativeTokens(bodyEl, fullText);
          scrollNarrativeToBottomIfNear(false);
          return true;
        }
      }
    }
    return false;
  }

  async function handleAiFirstMove() {
    if (state.isBusy || state.streaming) {
      return;
    }
    var story = getActiveStory();
    if (!story) {
      return;
    }
    if (Array.isArray(story.messages) && story.messages.length > 0) {
      return;
    }

    var activeChars = (story.active_character_ids || [])
      .map(getCharacterById)
      .filter(Boolean);
    if (activeChars.length === 0) {
      showToast("Seleziona almeno un personaggio AI in scena prima di cedere la prima mossa.");
      return;
    }

    var actorReady = isActorReady();
    var directorReady = isDirectorReady();
    var useSim = Boolean(state.simulationMode);
    if ((!actorReady || !directorReady) && !useSim) {
      showDualAiBlockedWarning();
      return;
    }

    var targetCharId = state.composerTargetCharId || null;
    state.actorNeedsSetupAlert = false;
    state.isBusy = true;
    state.streamCompleted = false;
    state.lastLoreEvent = null;
    state.pendingSendDraft = null;
    state.pendingRegenMessageId = null;
    state.pendingScrollToBottom = true;
    state.autoFollowBottom = true;
    renderCenterStage();

    try {
      var res = await api().startStoryWithAi(story.id, targetCharId, useSim);
      if (res && res.story && Array.isArray(res.story.messages)) {
        var nextStory = res.story;
        var streamTargetId = res.message_id || (state.streaming && state.streaming.messageId);
        if (state.streaming && state.streaming.storyId === nextStory.id && streamTargetId) {
          var liveText = state.streaming.text;
          var placeholder = nextStory.messages.find(function (m) { return m.id === streamTargetId; });
          if (placeholder && Array.isArray(placeholder.variants) && liveText) {
            var pvIdx = clampInt(placeholder.active_variant, 0, Math.max(0, placeholder.variants.length - 1), 0);
            placeholder.variants[pvIdx] = liveText;
          }
        }
        replaceStoryInList(nextStory);
        state.activeStory = nextStory;
        var shouldFollowRes = Boolean(state.autoFollowBottom);
        if (state.streamCompleted && !state.streaming) {
          state.isBusy = false;
          state.autoFollowBottom = false;
          state.pendingScrollToBottom = shouldFollowRes;
          state.stories = await api().listStories();
          renderCenterStage();
          renderLeftPanel();
        } else {
          state.pendingScrollToBottom = shouldFollowRes;
          renderCenterStage();
        }
        if (shouldFollowRes) {
          scrollNarrativeToBottomIfNear(true);
        }
      }
    } catch (err) {
      state.isBusy = false;
      state.streaming = null;
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      if (isActorNotReadyError(err)) {
        showDualAiBlockedWarning();
        return;
      }
      renderCenterStage();
      showToast(getErrorMessage(err));
    }
  }

  async function handleTriggerLoreEvent() {
    if (state.isBusy || state.streaming) {
      return;
    }
    var story = getActiveStory();
    if (!story) {
      return;
    }
    var enabledLore = (story.lorebook || []).filter(function (e) {
      return e && e.enabled && (String(e.title || "").trim() || String(e.content || "").trim());
    });
    if (enabledLore.length === 0) {
      showToast("Aggiungi o attiva almeno una voce nel Lorebook (Pannello Regia → Memoria & Lore) prima di lanciare un evento.");
      return;
    }
    var activeChars = (story.active_character_ids || [])
      .map(getCharacterById)
      .filter(Boolean);
    if (activeChars.length === 0) {
      showToast("Seleziona almeno un personaggio AI in scena prima di lanciare un evento.");
      return;
    }

    var actorReady = isActorReady();
    var useSim = Boolean(state.simulationMode);
    if (!actorReady && !useSim) {
      state.actorNeedsSetupAlert = true;
      renderCenterStage();
      showToast("L'AI Attore non è ancora pronta: apri «Modelli AI» o attiva «Prova simulata».");
      return;
    }
    var dualAi = getDualAiState();
    if (!useSim && (!state.directorEnabled || dualAi.director_status !== "ready")) {
      showToast("Per lanciare un evento dal Lorebook avvia prima l'AI Regista in RAM (Pannello Regia) oppure attiva «Prova simulata».");
      return;
    }

    var targetCharId = state.composerTargetCharId || null;
    state.actorNeedsSetupAlert = false;
    state.isBusy = true;
    state.streamCompleted = false;
    state.lastLoreEvent = null;
    state.pendingSendDraft = null;
    state.pendingRegenMessageId = null;
    state.pendingScrollToBottom = true;
    state.autoFollowBottom = true;
    renderCenterStage();

    try {
      var res = await api().triggerLoreEvent(story.id, targetCharId, useSim);
      if (res && res.story && Array.isArray(res.story.messages)) {
        var nextStory = res.story;
        var streamTargetId = res.message_id || (state.streaming && state.streaming.messageId);
        if (state.streaming && state.streaming.storyId === nextStory.id && streamTargetId) {
          var liveText = state.streaming.text;
          var placeholder = nextStory.messages.find(function (m) { return m.id === streamTargetId; });
          if (placeholder && Array.isArray(placeholder.variants) && liveText) {
            var pvIdx = clampInt(placeholder.active_variant, 0, Math.max(0, placeholder.variants.length - 1), 0);
            placeholder.variants[pvIdx] = liveText;
          }
        }
        replaceStoryInList(nextStory);
        state.activeStory = nextStory;
        var shouldFollowRes = Boolean(state.autoFollowBottom);
        if (state.streamCompleted && !state.streaming) {
          state.isBusy = false;
          state.autoFollowBottom = false;
          state.pendingScrollToBottom = shouldFollowRes;
          state.stories = await api().listStories();
          renderCenterStage();
          renderLeftPanel();
          renderRightPanel();
        } else {
          state.pendingScrollToBottom = shouldFollowRes;
          renderCenterStage();
        }
        if (shouldFollowRes) {
          scrollNarrativeToBottomIfNear(true);
        }
      }
    } catch (err) {
      state.isBusy = false;
      state.streaming = null;
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      if (isActorNotReadyError(err)) {
        showDualAiBlockedWarning();
        return;
      }
      renderCenterStage();
      showToast(getErrorMessage(err));
    }
  }

  // Salva un fumetto (utente o AI) come nuova voce del Lorebook tramite l'AI Regista in RAM.
  async function handleExtractLoreFromMessage(storyId, messageId) {
    if (state.isBusy || state.streaming || state.loreExtractingMsgId) {
      return;
    }
    var useSim = Boolean(state.simulationMode);
    var dualAi = getDualAiState();
    if (!useSim && (!state.directorEnabled || dualAi.director_status !== "ready")) {
      showToast("Per salvare questo momento nel Lorebook avvia prima l'AI Regista in RAM (Pannello Regia) oppure attiva «Prova simulata».");
      return;
    }

    state.loreExtractingMsgId = messageId;
    state.lastScrollAnchorMsgId = messageId;
    renderCenterStage();

    try {
      var entry = await api().extractLorebookFromMessage(storyId, messageId, useSim);
      var fresh = await api().getStory(storyId);
      if (fresh) {
        replaceStoryInList(fresh);
      }
      state.loreExtractingMsgId = null;
      state.lastScrollAnchorMsgId = messageId;
      renderCenterStage();
      renderRightPanel();
      showToast("📜 Aggiunta al Lorebook: «" + ((entry && entry.title) || "Nuova voce") + "» (modificabile in Memoria & Lore).");
    } catch (err) {
      state.loreExtractingMsgId = null;
      state.lastScrollAnchorMsgId = messageId;
      renderCenterStage();
      var msg = getErrorMessage(err).replace(/^DIRECTOR_NOT_READY:\s*/, "");
      showToast(msg);
    }
  }

  async function handleSendMessage() {
    if (state.isBusy || state.streaming) {
      return;
    }
    var story = getActiveStory();
    if (!story) {
      return;
    }
    var input = byId("composerInput");
    if (!input) {
      return;
    }
    var content = input.value.trim();
    if (!content) {
      showToast("Scrivi un'azione o una battuta prima di inviare.");
      return;
    }

    var useSim = Boolean(state.simulationMode);
    if (!isDualAiReady() && !useSim) {
      showDualAiBlockedWarning();
      return;
    }

    var userPersonaSelect = byId("userPersonaSelect");
    var targetSelect = byId("speakerTargetSelect");
    var userPersonaId = userPersonaSelect && userPersonaSelect.value ? userPersonaSelect.value : story.user_persona_id;
    var targetCharId = state.composerTargetCharId || (targetSelect && targetSelect.value ? targetSelect.value : null);

    var prevDraft = input.value;
    state.actorNeedsSetupAlert = false;
    state.isBusy = true;
    state.streamCompleted = false;
    state.lastLoreEvent = null;
    state.pendingSendDraft = prevDraft;
    state.pendingRegenMessageId = null;
    state.editingMsgId = null;
    state.pendingScrollToBottom = true;
    state.autoFollowBottom = true;
    input.value = "";
    renderCenterStage();

    var payload = {
      content: content,
      user_persona_id: userPersonaId,
      target_character_id: targetCharId,
      use_simulation: useSim
    };

    try {
      var res;
      if (actorReady || !api().isTauriRuntime()) {
        res = await api().sendChatMessage(story.id, payload);
      } else {
        try {
          res = await api().sendChatMessage(story.id, payload);
        } catch (simFallbackErr) {
          if (isActorNotReadyError(simFallbackErr)) {
            res = await api().sendSimulatedMessage(story.id, payload);
          } else {
            throw simFallbackErr;
          }
        }
      }

      if (res && res.story && Array.isArray(res.story.messages)) {
        var nextStory = res.story;
        var streamTargetId = res.message_id || (state.streaming && state.streaming.messageId);
        if (state.streaming && state.streaming.storyId === nextStory.id && streamTargetId) {
          var liveText = state.streaming.text;
          var placeholder = nextStory.messages.find(function (m) { return m.id === streamTargetId; });
          if (placeholder && Array.isArray(placeholder.variants) && liveText) {
            var pvIdx = clampInt(placeholder.active_variant, 0, Math.max(0, placeholder.variants.length - 1), 0);
            placeholder.variants[pvIdx] = liveText;
          }
        }
        replaceStoryInList(nextStory);
        state.activeStory = nextStory;
        var shouldFollowSend = Boolean(state.autoFollowBottom);
        if (state.streamCompleted && !state.streaming) {
          state.isBusy = false;
          state.autoFollowBottom = false;
          state.pendingScrollToBottom = shouldFollowSend;
          state.stories = await api().listStories();
          renderCenterStage();
          renderLeftPanel();
        } else {
          state.pendingScrollToBottom = shouldFollowSend;
          renderCenterStage();
        }
        if (shouldFollowSend) {
          scrollNarrativeToBottomIfNear(true);
        }
      } else if (res && Array.isArray(res.messages)) {
        if (!state.streaming && !state.streamCompleted) {
          var lastMsg = res.messages[res.messages.length - 1];
          if (lastMsg && lastMsg.role === "assistant") {
            var shouldFollowSync = Boolean(state.autoFollowBottom);
            replaceStoryInList(res);
            state.stories = await api().listStories();
            state.isBusy = false;
            state.pendingSendDraft = null;
            state.autoFollowBottom = false;
            state.pendingScrollToBottom = shouldFollowSync;
            renderAll();
            if (shouldFollowSync) {
              scrollNarrativeToBottomIfNear(true);
            }
            return;
          }
        }
      }
      state.pendingSendDraft = null;
    } catch (err) {
      var draftToRestore = state.pendingSendDraft;
      state.isBusy = false;
      state.streaming = null;
      state.pendingSendDraft = null;
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      if (isActorNotReadyError(err)) {
        if (draftToRestore && !input.value) {
          input.value = draftToRestore;
        }
        showDualAiBlockedWarning();
        return;
      }
      if (draftToRestore && !input.value) {
        input.value = draftToRestore;
      }
      renderCenterStage();
      showToast(getErrorMessage(err));
    }
  }

  async function handleRegenerateMessage(messageId) {
    if (state.isBusy || state.streaming || !state.activeStoryId) {
      return;
    }
    var actorReady = isActorReady();
    var useSim = Boolean(state.simulationMode);
    if (!isDualAiReady() && !useSim) {
      showDualAiBlockedWarning();
      return;
    }

    state.isBusy = true;
    state.streamCompleted = false;
    state.pendingRegenMessageId = messageId;
    state.autoFollowBottom = isNarrativeNearBottom(byId("narrativeScroll"));
    state.pendingScrollToBottom = state.autoFollowBottom;
    renderCenterStage();

    try {
      var regenRes;
      if (actorReady || !api().isTauriRuntime()) {
        regenRes = await api().regenerateChatVariant(state.activeStoryId, messageId, useSim);
      } else {
        try {
          regenRes = await api().regenerateChatVariant(state.activeStoryId, messageId, true);
        } catch (simFallbackErr) {
          if (isActorNotReadyError(simFallbackErr)) {
            regenRes = await api().regenerateSimulatedVariant(state.activeStoryId, messageId);
          } else {
            throw simFallbackErr;
          }
        }
      }

      var resolvedMsg = (regenRes && regenRes.message) ? regenRes.message : (regenRes && Array.isArray(regenRes.variants) ? regenRes : null);
      if (resolvedMsg && resolvedMsg.id) {
        var story = getActiveStory();
        if (story && Array.isArray(story.messages)) {
          var idx = story.messages.findIndex(function (m) { return m.id === messageId; });
          if (idx >= 0) {
            if (state.streaming && state.streaming.messageId === messageId && state.streaming.text) {
              var rvIdx = clampInt(resolvedMsg.active_variant, 0, Math.max(0, (resolvedMsg.variants || []).length - 1), 0);
              resolvedMsg.variants[rvIdx] = state.streaming.text;
            }
            story.messages[idx] = resolvedMsg;
          }
        }
        if (state.streamCompleted && !state.streaming) {
          state.isBusy = false;
          state.pendingRegenMessageId = null;
          renderCenterStage();
        } else if (!state.streaming && !state.streamCompleted) {
          var variants = Array.isArray(resolvedMsg.variants) ? resolvedMsg.variants : [];
          var activeText = variants[resolvedMsg.active_variant || 0] || "";
          if (activeText) {
            state.isBusy = false;
            state.pendingRegenMessageId = null;
            renderCenterStage();
            showToast("Nuova variante salvata: usa ‹ › per confrontarle.");
          }
        } else {
          renderCenterStage();
        }
      }
    } catch (err) {
      state.isBusy = false;
      state.streaming = null;
      state.pendingRegenMessageId = null;
      state.pendingScrollToBottom = false;
      state.autoFollowBottom = false;
      if (isActorNotReadyError(err)) {
        showDualAiBlockedWarning();
        return;
      }
      renderCenterStage();
      showToast(getErrorMessage(err));
    }
  }

  async function handleStopGeneration() {
    if (!state.activeStoryId || (!state.isBusy && !state.streaming)) {
      return;
    }
    if (state.streaming) {
      state.streaming.stoppedRequested = true;
      renderCenterStage();
    }
    try {
      await api().stopGeneration(state.activeStoryId);
    } catch (err) {
      state.isBusy = false;
      state.streaming = null;
      renderCenterStage();
      showToast(getErrorMessage(err));
    }
  }

  async function handleSaveEditMessage(messageId, newContent) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      var updatedMsg = await api().editMessage(state.activeStoryId, messageId, newContent);
      var story = getActiveStory();
      if (story && Array.isArray(story.messages)) {
        var idx = story.messages.findIndex(function (m) { return m.id === messageId; });
        if (idx >= 0) {
          story.messages[idx] = updatedMsg;
        }
      }
      state.lastScrollAnchorMsgId = messageId;
      state.editingMsgId = null;
      renderCenterStage();
      showToast("Messaggio modificato e salvato.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleChangeVariant(messageId, variantIndex) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      var updatedMsg = await api().setMessageVariant(state.activeStoryId, messageId, variantIndex);
      var story = getActiveStory();
      if (story && Array.isArray(story.messages)) {
        var idx = story.messages.findIndex(function (m) { return m.id === messageId; });
        if (idx >= 0) {
          story.messages[idx] = updatedMsg;
        }
      }
      renderCenterStage();
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  function handleRequestRewind(story, msgId, msgIndex) {
    var toRemove = (story.messages ? story.messages.length : 0) - 1 - msgIndex;
    if (toRemove <= 0) {
      showToast("Questo è già l'ultimo messaggio della storia.");
      return;
    }
    openConfirmModal(
      "Torna a questo punto",
      "Vuoi riportare la storia a questo messaggio? Verranno eliminati definitivamente gli ultimi " + toRemove + " turni successivi.",
      "Ripristina questo punto",
      async function () {
        var updated = await api().rewindStory(story.id, msgId);
        state.lastLoreEvent = null;
        replaceStoryInList(updated);
        state.stories = await api().listStories();
        renderAll();
        showToast("Storia riportata al punto scelto.");
      }
    );
  }

  async function handleSaveMemory(summary, directorNotes, lockedByUser) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      var mem = await api().updateMemory(state.activeStoryId, {
        summary: summary,
        director_notes: directorNotes,
        locked_by_user: Boolean(lockedByUser)
      });
      var story = getActiveStory();
      if (story) {
        story.memory = mem;
      }
      renderRightPanel();
      showToast("Memoria e appunti di regia salvati.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function runRegenerateMemoryNow() {
    if (!state.activeStoryId || state.regeneratingMemory) {
      return;
    }
    var storyId = state.activeStoryId;
    var useSim = Boolean(state.simulationMode);
    state.regeneratingMemory = true;
    renderRightPanel();
    try {
      var mem = await api().regenerateDirectorMemory(storyId, useSim);
      var story = getActiveStory();
      if (story && story.id === storyId) {
        story.memory = mem;
      }
      if (api().isTauriRuntime()) {
        try {
          var fresh = await api().getStory(storyId);
          if (fresh) {
            replaceStoryInList(fresh);
          }
        } catch (_e) {}
      }
      showToast("↻ Memoria e stato di scena rigenerati in italiano.");
    } catch (err) {
      var msg = getErrorMessage(err).replace(/^DIRECTOR_NOT_READY:\s*/i, "");
      showToast(msg || "Impossibile rigenerare la memoria della Regia.");
    } finally {
      state.regeneratingMemory = false;
      renderRightPanel();
      renderCenterStage();
    }
  }

  function handleRegenerateMemory(isLocked) {
    if (!state.activeStoryId || state.regeneratingMemory) {
      return;
    }
    if (isLocked) {
      openConfirmModal(
        "Rigenera Memoria Regia",
        "La memoria è attualmente bloccata contro le modifiche automatiche. Vuoi rigenerarla comunque da zero in italiano a partire dagli ultimi scambi e dal Lorebook? Il blocco resterà attivo.",
        "Rigenera adesso",
        runRegenerateMemoryNow
      );
      return;
    }
    runRegenerateMemoryNow();
  }

  async function handleToggleLoreEntry(entry, enabled) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      var updated = await api().updateLorebookEntry(state.activeStoryId, entry.id, {
        title: entry.title,
        keywords: entry.keywords || [],
        content: entry.content || "",
        enabled: Boolean(enabled),
        always_active: Boolean(entry.always_active)
      });
      var story = getActiveStory();
      if (story && Array.isArray(story.lorebook)) {
        var idx = story.lorebook.findIndex(function (e) { return e.id === entry.id; });
        if (idx >= 0) {
          story.lorebook[idx] = updated;
        }
      }
      showToast(enabled ? "Voce Lorebook attivata." : "Voce Lorebook disattivata.");
    } catch (err) {
      showToast(getErrorMessage(err));
      renderRightPanel();
    }
  }

  async function handleDeleteLoreEntry(entryId) {
    if (!state.activeStoryId) {
      return;
    }
    try {
      await api().deleteLorebookEntry(state.activeStoryId, entryId);
      var story = getActiveStory();
      if (story && Array.isArray(story.lorebook)) {
        story.lorebook = story.lorebook.filter(function (e) { return e.id !== entryId; });
      }
      renderRightPanel();
      showToast("Voce Lorebook eliminata.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleStartStoryFromScenario(scenario) {
    try {
      var defPersona = getDefaultPersona();
      var created = await api().createStory({
        title: scenario.title,
        scenario_id: scenario.id,
        user_persona_id: defPersona ? defPersona.id : null,
        active_character_ids: Array.isArray(scenario.recommended_character_ids) ? scenario.recommended_character_ids : []
      });
      state.stories = await api().listStories();
      state.activeStoryId = created.id;
      state.activeStory = created;
      state.composerTargetCharId = "";
      state.preferences = await api().updatePreferences({ active_story_id: created.id });
      closeDrawers();
      renderAll();
      showToast("Nuova storia avviata in «" + scenario.title + "».");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  function confirmDeleteStory(story) {
    if (state.stories.length <= 1) {
      showToast("Impossibile eliminare l'ultima storia rimasta.");
      return;
    }
    openConfirmModal(
      "Elimina storia",
      "Vuoi eliminare definitivamente la storia «" + story.title + "» e tutti i suoi messaggi?",
      "Elimina storia",
      async function () {
        await api().deleteStory(story.id);
        state.stories = await api().listStories();
        if (state.activeStoryId === story.id) {
          state.activeStoryId = state.stories[0] ? state.stories[0].id : null;
          state.activeStory = state.stories[0] ? await api().getStory(state.activeStoryId) : null;
          if (state.activeStoryId) {
            state.preferences = await api().updatePreferences({ active_story_id: state.activeStoryId });
          }
        }
        renderAll();
        showToast("Storia eliminata.");
      }
    );
  }

  function confirmDeletePersona(persona) {
    if (state.personas.length <= 1) {
      showToast("Devi mantenere almeno un personaggio utente.");
      return;
    }
    openConfirmModal(
      "Elimina personaggio utente",
      "Vuoi eliminare «" + persona.name + "»? Le storie che lo usavano passeranno al profilo predefinito.",
      "Elimina profilo",
      async function () {
        await api().deletePersona(persona.id);
        state.personas = await api().listPersonas();
        state.stories = await api().listStories();
        if (state.activeStoryId) {
          state.activeStory = await api().getStory(state.activeStoryId);
        }
        renderAll();
        showToast("Profilo utente «" + persona.name + "» eliminato.");
      }
    );
  }

  function confirmDeleteCharacter(character) {
    openConfirmModal(
      "Elimina personaggio AI",
      "Vuoi eliminare «" + character.name + "»? Verrà rimosso dai cast attivi delle storie e dagli scenari.",
      "Elimina personaggio",
      async function () {
        await api().deleteCharacter(character.id);
        state.characters = await api().listCharacters();
        state.scenarios = await api().listScenarios();
        state.stories = await api().listStories();
        if (state.activeStoryId) {
          state.activeStory = await api().getStory(state.activeStoryId);
        }
        renderAll();
        showToast("Personaggio «" + character.name + "» eliminato.");
      }
    );
  }

  function confirmDeleteScenario(scenario) {
    openConfirmModal(
      "Elimina scenario",
      "Vuoi eliminare lo scenario «" + scenario.title + "»? Le storie già create resteranno intatte.",
      "Elimina scenario",
      async function () {
        await api().deleteScenario(scenario.id);
        state.scenarios = await api().listScenarios();
        if (state.activeStoryId) {
          state.activeStory = await api().getStory(state.activeStoryId);
        }
        renderAll();
        showToast("Scenario «" + scenario.title + "» eliminato.");
      }
    );
  }

  /* ========================================================================
     Modali Editor CRUD (Storia, Personaggio AI, Persona Utente, Scenario, Lore)
     ======================================================================== */
  function openNewStoryModal() {
    var defaultPersona = getDefaultPersona();
    var titleInput = el("input", {
      id: "fStoryTitle",
      className: "input",
      required: true,
      placeholder: "Es. Lettere dal Faro di Trieste"
    });

    var personaSelect = el("select", { id: "fStoryUserPersona", className: "select" });
    state.personas.forEach(function (p) {
      personaSelect.appendChild(el("option", {
        value: p.id,
        text: p.name + (p.role_summary ? " — " + p.role_summary : ""),
        selected: defaultPersona && p.id === defaultPersona.id
      }));
    });

    var scenSelect = el("select", { id: "fStoryScenario", className: "select" });
    scenSelect.appendChild(el("option", { value: "", text: "Nessuno scenario (scena libera)" }));
    state.scenarios.forEach(function (sc) {
      scenSelect.appendChild(el("option", { value: sc.id, text: sc.title }));
    });

    var charChecks = [];
    var charList = el("div", { className: "list-stack" });
    if (state.characters.length === 0) {
      charList.appendChild(el("p", {
        className: "help-note",
        text: "Nessun personaggio AI ancora presente: potrai crearne uno dopo."
      }));
    } else {
      state.characters.forEach(function (c, idx) {
        var cb = el("input", {
          type: "checkbox",
          name: "fStoryChars",
          value: c.id,
          checked: idx === 0
        });
        charChecks.push(cb);
        charList.appendChild(el("label", { className: "checkbox-row" }, [
          cb,
          doc.createTextNode(c.name + (c.subtitle ? " (" + c.subtitle + ")" : ""))
        ]));
      });
    }

    openDynamicEditor(
      "Nuova Storia",
      function (body) {
        body.appendChild(el("div", { className: "field" }, [
          el("label", { htmlFor: "fStoryTitle", text: "Titolo della storia" }),
          titleInput
        ]));
        body.appendChild(el("div", { className: "field" }, [
          el("label", { htmlFor: "fStoryUserPersona", text: "Chi interpreti tu (Tuo Personaggio)" }),
          personaSelect
        ]));
        body.appendChild(el("div", { className: "field" }, [
          el("label", { htmlFor: "fStoryScenario", text: "Scenario iniziale" }),
          scenSelect
        ]));
        body.appendChild(el("div", { className: "field" }, [
          el("label", { text: "Personaggi AI iniziali in scena" }),
          charList
        ]));
      },
      async function () {
        var selectedChars = charChecks
          .filter(function (cb) { return cb.checked; })
          .map(function (cb) { return cb.value; });
        var created = await api().createStory({
          title: titleInput.value.trim(),
          scenario_id: scenSelect.value || null,
          user_persona_id: personaSelect.value || null,
          active_character_ids: selectedChars
        });
        state.stories = await api().listStories();
        state.activeStoryId = created.id;
        state.activeStory = created;
        state.composerTargetCharId = "";
        state.preferences = await api().updatePreferences({ active_story_id: created.id });
        closeDrawers();
        renderAll();
        showToast("Storia «" + created.title + "» creata.");
      },
      null
    );
  }

  function hasReadyVisionModel() {
    var list = Array.isArray(state.models) ? state.models : [];
    return list.some(function (m) {
      if (m.role !== "vision") {
        return false;
      }
      var installed = m.status === "installed" || m.status === "active";
      if (!installed) {
        return false;
      }
      return !m.needs_mmproj || Boolean(m.mmproj_path);
    });
  }

  function resizeImageFileToDataUri(file, maxDim, quality) {
    return new Promise(function (resolve, reject) {
      if (!file) {
        reject(new Error("File immagine non valido."));
        return;
      }
      var typeLow = String(file.type || "").toLowerCase();
      var nameLow = String(file.name || "").toLowerCase();
      var allowed =
        typeLow === "image/jpeg" ||
        typeLow === "image/jpg" ||
        typeLow === "image/png" ||
        typeLow === "image/webp" ||
        /\.(jpe?g|png|webp)$/i.test(nameLow);
      if (!allowed) {
        reject(new Error("Formato non supportato («" + (file.name || "file") + "»): usa PNG, JPG o WEBP."));
        return;
      }

      var reader = new FileReader();
      reader.onerror = function () {
        reject(new Error("Impossibile leggere l'immagine selezionata."));
      };
      reader.onload = function () {
        var img = new Image();
        img.onerror = function () {
          reject(new Error("Il file «" + (file.name || "immagine") + "» non è un'immagine valida."));
        };
        img.onload = function () {
          try {
            var w = img.naturalWidth || img.width || 0;
            var h = img.naturalHeight || img.height || 0;
            if (w <= 0 || h <= 0) {
              reject(new Error("Dimensioni immagine non valide."));
              return;
            }
            var scale = Math.min(1, maxDim / Math.max(w, h));
            var outW = Math.max(1, Math.round(w * scale));
            var outH = Math.max(1, Math.round(h * scale));
            var canvas = doc.createElement("canvas");
            canvas.width = outW;
            canvas.height = outH;
            var ctx = canvas.getContext("2d");
            if (!ctx) {
              reject(new Error("Impossibile elaborare l'immagine nel canvas."));
              return;
            }
            ctx.fillStyle = "#ffffff";
            ctx.fillRect(0, 0, outW, outH);
            ctx.drawImage(img, 0, 0, outW, outH);
            var dataUri = canvas.toDataURL("image/jpeg", quality);
            resolve({
              name: file.name || "immagine.jpg",
              dataUri: dataUri
            });
          } catch (err) {
            reject(err);
          }
        };
        img.src = String(reader.result || "");
      };
      reader.readAsDataURL(file);
    });
  }

  function createVisionAppearanceHelper(opts) {
    var targetKind = opts.targetKind || "character";
    var getName = opts.getName;
    var textarea = opts.textarea;
    var fieldId = opts.fieldId;
    var labelText = opts.labelText;

    var selectedImages = [];
    var isOpen = false;
    var isAnalyzing = false;
    var replaceExisting = true;
    var statusMessage = "";

    var toggleBtn = el("button", {
      type: "button",
      className: "btn btn-xs btn-soft",
      text: "✨ Compila da immagini",
      onClick: function () {
        isOpen = !isOpen;
        renderPanel();
      }
    });

    var fileInput = doc.createElement("input");
    fileInput.type = "file";
    fileInput.accept = "image/png,image/jpeg,image/webp";
    fileInput.multiple = true;
    fileInput.className = "is-hidden";

    var panel = el("div", { className: "vision-box is-hidden" });

    async function addFiles(fileList) {
      if (isAnalyzing || !fileList || fileList.length === 0) {
        return;
      }
      var files = Array.prototype.slice.call(fileList);
      var slotsLeft = 4 - selectedImages.length;
      if (slotsLeft <= 0) {
        showToast("Puoi caricare al massimo 4 immagini per volta.");
        return;
      }
      if (files.length > slotsLeft) {
        showToast("Selezionate le prime " + slotsLeft + " immagini (massimo 4 totali).");
        files = files.slice(0, slotsLeft);
      }
      for (var i = 0; i < files.length; i += 1) {
        try {
          var item = await resizeImageFileToDataUri(files[i], 1024, 0.88);
          selectedImages.push(item);
        } catch (err) {
          showToast(getErrorMessage(err));
        }
      }
      renderPanel();
    }

    fileInput.addEventListener("change", function () {
      var list = fileInput.files;
      addFiles(list);
      fileInput.value = "";
    });

    async function runExtraction() {
      if (isAnalyzing) {
        return;
      }
      if (selectedImages.length === 0) {
        showToast("Carica prima almeno un'immagine (max 4).");
        return;
      }
      isAnalyzing = true;
      statusMessage = "Preparazione analisi visiva in VRAM…";
      renderPanel();

      state.visionProgressCallback = function (payload) {
        if (payload && payload.message) {
          statusMessage = String(payload.message);
          renderPanel();
        }
      };

      try {
        var uris = selectedImages.map(function (img) { return img.dataUri; });
        var res = await api().extractAppearanceFromImages(
          targetKind,
          typeof getName === "function" ? String(getName() || "") : "",
          uris
        );
        var generated = res && typeof res.appearance === "string" ? res.appearance.trim() : "";
        if (generated) {
          if (replaceExisting || !textarea.value.trim()) {
            textarea.value = generated;
          } else {
            textarea.value = textarea.value.trim() + "\n\n" + generated;
          }
          showToast("Aspetto compilato dalle immagini! Controlla il testo e salva quando sei pronto.");
        }
        statusMessage = "Analisi completata.";
      } catch (err) {
        statusMessage = "";
        showToast(getErrorMessage(err));
      } finally {
        isAnalyzing = false;
        state.visionProgressCallback = null;
        renderPanel();
        refreshAiRuntimeAndCatalog().then(function () {
          renderAppAndMigrationInfo();
          renderRightPanel();
        }).catch(function () {});
      }
    }

    function renderPanel() {
      clearNode(panel);
      if (!isOpen) {
        panel.classList.add("is-hidden");
        toggleBtn.textContent = "✨ Compila da immagini";
        return;
      }
      panel.classList.remove("is-hidden");
      toggleBtn.textContent = "Chiudi strumento immagini";

      var modelReady = hasReadyVisionModel();
      if (!modelReady) {
        panel.appendChild(el("div", { className: "row-wrap" }, [
          el("span", {
            className: "pill pill-sm pill-warn",
            text: "Serve un modello Vision locale (una tantum)"
          }),
          el("button", {
            type: "button",
            className: "btn btn-xs btn-primary",
            disabled: isAnalyzing,
            text: "Scarica modello Vision…",
            onClick: function () {
              state.modelsFilter = "vision";
              openModelsModal();
            }
          })
        ]));
      }

      var dropzone = el("div", { className: "vision-dropzone" }, [
        el("span", {
          className: "help-note",
          text: "Carica o trascina da 1 a 4 immagini (volto, figura intera, abiti · PNG, JPG, WEBP)."
        }),
        el("button", {
          type: "button",
          className: "btn btn-xs btn-soft",
          disabled: isAnalyzing || selectedImages.length >= 4,
          text: selectedImages.length >= 4 ? "Limite 4 raggiunto" : "Scegli immagini…",
          onClick: function () { fileInput.click(); }
        })
      ]);
      dropzone.addEventListener("dragover", function (ev) {
        ev.preventDefault();
        dropzone.classList.add("dragover");
      });
      dropzone.addEventListener("dragleave", function () {
        dropzone.classList.remove("dragover");
      });
      dropzone.addEventListener("drop", function (ev) {
        ev.preventDefault();
        dropzone.classList.remove("dragover");
        if (ev.dataTransfer && ev.dataTransfer.files) {
          addFiles(ev.dataTransfer.files);
        }
      });
      panel.appendChild(dropzone);

      if (selectedImages.length > 0) {
        var thumbs = el("div", { className: "vision-thumbs" });
        selectedImages.forEach(function (item, idx) {
          var removeBtn = el("button", {
            type: "button",
            className: "vision-thumb-remove",
            text: "×",
            disabled: isAnalyzing,
            attrs: { title: "Rimuovi immagine", "aria-label": "Rimuovi immagine" },
            onClick: function () {
              selectedImages.splice(idx, 1);
              renderPanel();
            }
          });
          var imgEl = doc.createElement("img");
          imgEl.className = "vision-thumb-img";
          imgEl.src = item.dataUri;
          imgEl.alt = item.name;
          thumbs.appendChild(el("div", { className: "vision-thumb-card" }, [imgEl, removeBtn]));
        });
        panel.appendChild(thumbs);
      }

      var replaceCb = el("input", {
        type: "checkbox",
        checked: replaceExisting,
        disabled: isAnalyzing,
        onChange: function (ev) {
          replaceExisting = Boolean(ev.currentTarget.checked);
        }
      });
      panel.appendChild(el("label", { className: "checkbox-row" }, [
        replaceCb,
        doc.createTextNode("Sostituisci l'eventuale testo già presente nell'aspetto")
      ]));

      if (isAnalyzing || statusMessage) {
        var statusNodes = isAnalyzing
          ? makeSpinnerNodes(statusMessage || "Analisi immagini in corso…")
          : [doc.createTextNode(statusMessage)];
        panel.appendChild(el("div", { className: "vision-status-line" }, statusNodes));
      }

      var actionChildren = [
        el("button", {
          type: "button",
          className: "btn btn-sm btn-primary",
          disabled: isAnalyzing || selectedImages.length === 0,
          text: isAnalyzing ? "Analisi in corso…" : "Analizza e compila aspetto",
          onClick: runExtraction
        })
      ];
      if (isAnalyzing) {
        actionChildren.push(el("button", {
          type: "button",
          className: "btn btn-sm btn-danger",
          text: "Annulla analisi",
          onClick: function () {
            api().cancelVisionExtraction().catch(function () {});
          }
        }));
      }
      panel.appendChild(el("div", { className: "row-wrap" }, actionChildren));
    }

    state.visionPanelRefreshCallback = function () {
      if (isOpen) {
        renderPanel();
      }
    };

    return el("div", { className: "field" }, [
      el("div", { className: "field-label-row" }, [
        el("label", { htmlFor: fieldId, text: labelText }),
        toggleBtn
      ]),
      fileInput,
      panel,
      textarea
    ]);
  }

  function openCharacterModal(existing) {
    var ch = existing || {
      name: "", subtitle: "", appearance: "", personality: "",
      speech_style: "", boundaries: "", opening_message: "", tags: []
    };

    var fName = el("input", { id: "fCharName", className: "input", required: true, value: ch.name || "", placeholder: "Es. Beatrice Rinaldi" });
    var fSub = el("input", { id: "fCharSub", className: "input", value: ch.subtitle || "", placeholder: "Es. Pittrice solitaria" });
    var fApp = el("textarea", { id: "fCharApp", className: "textarea", value: ch.appearance || "" });
    var fPers = el("textarea", { id: "fCharPers", className: "textarea", value: ch.personality || "" });
    var fSpeech = el("input", { id: "fCharSpeech", className: "input", value: ch.speech_style || "", placeholder: "Es. Italiano raffinato, pause calcolate" });
    var fBound = el("input", { id: "fCharBound", className: "input", value: ch.boundaries || "", placeholder: "Es. Coerenza psicologica, consenso esplicito" });
    var fOpen = el("textarea", { id: "fCharOpen", className: "textarea", value: ch.opening_message || "", placeholder: "*Azione* «Prima battuta...»" });
    var fTags = el("input", { id: "fCharTags", className: "input", value: (ch.tags || []).join(", "), placeholder: "Gotico, Mistero, Venezia" });

    openDynamicEditor(
      existing ? ("Modifica — " + existing.name) : "Nuovo Personaggio AI",
      function (body) {
        body.appendChild(el("div", { className: "two-col-form" }, [
          el("div", { className: "field" }, [el("label", { htmlFor: "fCharName", text: "Nome" }), fName]),
          el("div", { className: "field" }, [el("label", { htmlFor: "fCharSub", text: "Ruolo breve" }), fSub])
        ]));
        body.appendChild(createVisionAppearanceHelper({
          targetKind: "character",
          getName: function () { return fName.value; },
          textarea: fApp,
          fieldId: "fCharApp",
          labelText: "Aspetto fisico"
        }));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fCharPers", text: "Personalità" }), fPers]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fCharSpeech", text: "Modo di parlare" }), fSpeech]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fCharBound", text: "Confini e preferenze (paletti)" }), fBound]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fCharOpen", text: "Messaggio iniziale" }), fOpen]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fCharTags", text: "Etichette (separate da virgola)" }), fTags]));
      },
      async function () {
        var tags = fTags.value.split(",").map(function (t) { return t.trim(); }).filter(Boolean);
        var payload = {
          name: fName.value.trim(),
          subtitle: fSub.value.trim(),
          appearance: fApp.value.trim(),
          personality: fPers.value.trim(),
          speech_style: fSpeech.value.trim(),
          boundaries: fBound.value.trim(),
          opening_message: fOpen.value.trim(),
          tags: tags,
          avatar_accent: existing ? existing.avatar_accent : null
        };
        if (existing) {
          await api().updateCharacter(existing.id, payload);
        } else {
          await api().createCharacter(payload);
        }
        state.characters = await api().listCharacters();
        if (state.activeStoryId) {
          state.activeStory = await api().getStory(state.activeStoryId);
        }
        renderAll();
        showToast(existing ? "Scheda personaggio aggiornata." : "Nuovo personaggio AI salvato.");
      },
      existing ? {
        label: "Elimina personaggio",
        onDelete: function () {
          closeModal("modalEditor");
          confirmDeleteCharacter(existing);
        }
      } : null
    );
  }

  function openPersonaModal(existing) {
    var p = existing || {
      name: "", role_summary: "", appearance: "",
      notes: "L'AI non deve mai parlare o agire al posto di questo personaggio.",
      is_default: false
    };

    var fName = el("input", { id: "fPersName", className: "input", required: true, value: p.name || "", placeholder: "Es. Marco Bellavista" });
    var fRole = el("textarea", { id: "fPersRole", className: "textarea", value: p.role_summary || "", placeholder: "Es. Investigatore privato rientrato in città..." });
    var fApp = el("textarea", { id: "fPersApp", className: "textarea", value: p.appearance || "" });
    var fNotes = el("input", { id: "fPersNotes", className: "input", value: p.notes || "" });
    var fDefault = el("input", { type: "checkbox", id: "fPersDefault", checked: Boolean(p.is_default) });

    openDynamicEditor(
      existing ? ("Modifica Profilo — " + existing.name) : "Nuovo Tuo Personaggio (Utente)",
      function (body) {
        body.appendChild(el("p", {
          className: "help-note",
          text: "Puoi creare più identità tue. L'AI non parlerà né agirà mai al posto del tuo personaggio."
        }));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fPersName", text: "Nome del tuo personaggio" }), fName]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fPersRole", text: "Ruolo / descrizione breve" }), fRole]));
        body.appendChild(createVisionAppearanceHelper({
          targetKind: "persona",
          getName: function () { return fName.value; },
          textarea: fApp,
          fieldId: "fPersApp",
          labelText: "Aspetto"
        }));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fPersNotes", text: "Note per la regia (facoltative)" }), fNotes]));
        body.appendChild(el("label", { className: "checkbox-row" }, [
          fDefault,
          doc.createTextNode("Imposta come predefinito per le nuove storie")
        ]));
      },
      async function () {
        var payload = {
          name: fName.value.trim(),
          role_summary: fRole.value.trim(),
          appearance: fApp.value.trim(),
          notes: fNotes.value.trim(),
          is_default: Boolean(fDefault.checked),
          avatar_accent: existing ? existing.avatar_accent : null
        };
        var saved;
        if (existing) {
          saved = await api().updatePersona(existing.id, payload);
        } else {
          saved = await api().createPersona(payload);
        }
        state.personas = await api().listPersonas();
        if (!existing && saved && state.activeStoryId) {
          var updated = await api().updateStorySettings(state.activeStoryId, { user_persona_id: saved.id });
          replaceStoryInList(updated);
        }
        renderAll();
        showToast(existing ? "Profilo utente aggiornato." : "Creato «" + saved.name + "» e attivato nella storia.");
      },
      existing ? {
        label: "Elimina profilo",
        disabled: state.personas.length <= 1,
        title: state.personas.length <= 1 ? "Devi mantenere almeno un personaggio utente" : "",
        onDelete: function () {
          closeModal("modalEditor");
          confirmDeletePersona(existing);
        }
      } : null
    );
  }

  function openScenarioModal(existing) {
    var sc = existing || {
      title: "", setting: "", atmosphere: "", opening_premise: "",
      default_style: "gotico", default_explicit: false, recommended_character_ids: []
    };
    var normalizedDefaultStyle = normalizeStyleKey(sc.default_style);

    var fTitle = el("input", { id: "fScenTitle", className: "input", required: true, value: sc.title || "", placeholder: "Es. Villa abbandonata sul Lago di Como" });
    var fSetting = el("textarea", { id: "fScenSetting", className: "textarea", value: sc.setting || "" });
    var fAtmo = el("input", { id: "fScenAtmo", className: "input", value: sc.atmosphere || "" });
    var fPremise = el("textarea", { id: "fScenPremise", className: "textarea", value: sc.opening_premise || "" });
    var fStyle = el("select", { id: "fScenStyle", className: "select" });
    LITERARY_STYLES.forEach(function (st) {
      fStyle.appendChild(el("option", {
        value: st.id,
        text: st.label,
        selected: normalizedDefaultStyle === st.id
      }));
    });
    var fExplicit = el("input", { type: "checkbox", id: "fScenExplicit", checked: Boolean(sc.default_explicit) });

    var recChecks = [];
    var recList = el("div", { className: "list-stack" });
    state.characters.forEach(function (c) {
      var checked = Array.isArray(sc.recommended_character_ids) && sc.recommended_character_ids.indexOf(c.id) !== -1;
      var cb = el("input", { type: "checkbox", value: c.id, checked: checked });
      recChecks.push(cb);
      recList.appendChild(el("label", { className: "checkbox-row" }, [cb, doc.createTextNode(c.name)]));
    });

    openDynamicEditor(
      existing ? ("Modifica Scenario — " + existing.title) : "Nuovo Scenario",
      function (body) {
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fScenTitle", text: "Titolo dello scenario" }), fTitle]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fScenSetting", text: "Luogo e contesto" }), fSetting]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fScenAtmo", text: "Atmosfera" }), fAtmo]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fScenPremise", text: "Premessa iniziale" }), fPremise]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fScenStyle", text: "Stile consigliato" }), fStyle]));
        body.appendChild(el("label", { className: "checkbox-row" }, [fExplicit, doc.createTextNode("Modalità Esplicita attiva di default")]));
        if (state.characters.length > 0) {
          body.appendChild(el("div", { className: "field" }, [
            el("label", { text: "Personaggi consigliati" }),
            recList
          ]));
        }
      },
      async function () {
        var recIds = recChecks.filter(function (cb) { return cb.checked; }).map(function (cb) { return cb.value; });
        var payload = {
          title: fTitle.value.trim(),
          setting: fSetting.value.trim(),
          atmosphere: fAtmo.value.trim(),
          opening_premise: fPremise.value.trim(),
          default_style: fStyle.value,
          default_explicit: Boolean(fExplicit.checked),
          recommended_character_ids: recIds
        };
        if (existing) {
          await api().updateScenario(existing.id, payload);
        } else {
          await api().createScenario(payload);
        }
        state.scenarios = await api().listScenarios();
        renderAll();
        showToast("Scenario salvato.");
      },
      existing ? {
        label: "Elimina scenario",
        onDelete: function () {
          closeModal("modalEditor");
          confirmDeleteScenario(existing);
        }
      } : null
    );
  }

  function openLoreModal(existing) {
    var entry = existing || { title: "", keywords: [], content: "", enabled: true, always_active: false };
    var fTitle = el("input", { id: "fLoreTitle", className: "input", required: true, value: entry.title || "", placeholder: "Es. La Chiave della Serra" });
    var fKeys = el("input", { id: "fLoreKeys", className: "input", value: (entry.keywords || []).join(", "), placeholder: "serra, chiave, cancello" });
    var fContent = el("textarea", { id: "fLoreContent", className: "textarea", required: true, value: entry.content || "" });
    var fEnabled = el("input", { type: "checkbox", id: "fLoreEnabled", checked: entry.enabled !== false });
    var fAlways = el("input", { type: "checkbox", id: "fLoreAlways", checked: Boolean(entry.always_active) });

    openDynamicEditor(
      existing ? ("Modifica Lorebook — " + existing.title) : "Nuova Voce Lorebook",
      function (body) {
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fLoreTitle", text: "Titolo (luogo, oggetto, patto o segreto)" }), fTitle]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fLoreKeys", text: "Parole chiave di attivazione (separate da virgola)" }), fKeys]));
        body.appendChild(el("div", { className: "field" }, [el("label", { htmlFor: "fLoreContent", text: "Dettaglio che l'AI deve ricordare" }), fContent]));
        body.appendChild(el("label", { className: "checkbox-row" }, [fEnabled, doc.createTextNode("Voce attiva")]));
        body.appendChild(el("label", { className: "checkbox-row" }, [fAlways, doc.createTextNode("Sempre attiva (anche senza parole chiave)")]));
      },
      async function () {
        if (!state.activeStoryId) {
          return;
        }
        var keywords = fKeys.value.split(",").map(function (k) { return k.trim(); }).filter(Boolean);
        var payload = {
          title: fTitle.value.trim(),
          keywords: keywords,
          content: fContent.value.trim(),
          enabled: Boolean(fEnabled.checked),
          always_active: Boolean(fAlways.checked)
        };
        if (existing) {
          await api().updateLorebookEntry(state.activeStoryId, existing.id, payload);
        } else {
          await api().createLorebookEntry(state.activeStoryId, payload);
        }
        var story = getActiveStory();
        if (story) {
          story.lorebook = await api().listLorebook(state.activeStoryId);
        }
        renderRightPanel();
        showToast("Voce Lorebook salvata.");
      },
      existing ? {
        label: "Elimina voce",
        onDelete: function () {
          closeModal("modalEditor");
          handleDeleteLoreEntry(existing.id);
        }
      } : null
    );
  }

  /* ========================================================================
     Esportazione Storia (.md, .txt, .html)
     ======================================================================== */
  async function handleExportStory(format) {
    if (!state.activeStoryId) {
      showToast("Seleziona o importa prima una storia da esportare.");
      return;
    }
    try {
      var res = await api().exportStory(state.activeStoryId, format);
      var resultBox = byId("exportResultBox");
      if (resultBox) {
        resultBox.classList.remove("is-hidden");
      }
      setText("exportSavedPath", "Salvato in: " + (res.saved_path || res.filename));

      // Best-effort download Blob per comodità browser/WebView (protetto da try/catch)
      try {
        var blob = new Blob([res.content || ""], { type: res.media_type || "text/plain;charset=utf-8" });
        var url = URL.createObjectURL(blob);
        var link = doc.createElement("a");
        link.href = url;
        link.download = res.filename || ("storia." + format);
        doc.body.appendChild(link);
        link.click();
        doc.body.removeChild(link);
        setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
      } catch (_blobErr) {
        // Il salvataggio primario autoritativo su disco in data/exports/ è già avvenuto lato Rust
      }

      showToast("Esportato: " + (res.filename || "storia"));
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  /* ========================================================================
     Importazione Chat (.json, .jsonl, .md, .txt, .html) (#modalImportChat)
     ======================================================================== */
  function formatFileSizeReadable(bytes) {
    var num = Number(bytes);
    if (!isFinite(num) || num < 0) {
      return "0 B";
    }
    if (num < 1024) {
      return Math.round(num) + " B";
    }
    if (num < 1024 * 1024) {
      return (num / 1024).toFixed(1) + " KB";
    }
    return (num / (1024 * 1024)).toFixed(2) + " MB";
  }

  function resetChatImportState() {
    state.chatImport = {
      selectedPath: "",
      selectedFilename: "",
      exportsList: [],
      isLoadingExports: false,
      isInspecting: false,
      isImporting: false,
      inspection: null,
      speakerRoles: {},
      selectedCharIds: [],
      errorMsg: ""
    };
  }

  async function openImportChatModal() {
    resetChatImportState();
    state.chatImport.isLoadingExports = true;
    openModal("modalImportChat");
    renderImportChatModal();

    if (!api() || typeof api().listExportFiles !== "function") {
      state.chatImport.isLoadingExports = false;
      renderImportExportsList();
      return;
    }

    try {
      var files = await api().listExportFiles();
      state.chatImport.exportsList = Array.isArray(files) ? files : [];
    } catch (_err) {
      state.chatImport.exportsList = [];
    } finally {
      state.chatImport.isLoadingExports = false;
      renderImportExportsList();
    }
  }

  async function handleBrowseChatImport() {
    if (!api() || typeof api().browseChatImportFile !== "function") {
      return;
    }
    var ci = state.chatImport;
    if (ci.isInspecting || ci.isImporting) {
      return;
    }
    ci.errorMsg = "";
    try {
      var picked = await api().browseChatImportFile();
      var chosenPath = null;
      if (picked && typeof picked === "object" && !picked.cancelled) {
        if (typeof picked.path === "string" && picked.path.trim()) {
          chosenPath = picked.path.trim();
        } else if (typeof picked.file_path === "string" && picked.file_path.trim()) {
          chosenPath = picked.file_path.trim();
        }
      } else if (typeof picked === "string" && picked.trim()) {
        chosenPath = picked.trim();
      }
      if (chosenPath) {
        await inspectChatImportPath(chosenPath);
      }
    } catch (err) {
      ci.errorMsg = getErrorMessage(err);
      renderImportChatModal();
      showToast(ci.errorMsg);
    }
  }

  async function inspectChatImportPath(filePath) {
    var cleanPath = String(filePath || "").trim();
    if (!cleanPath || !api() || typeof api().inspectChatImportFile !== "function") {
      return;
    }
    var ci = state.chatImport;
    ci.selectedPath = cleanPath;
    ci.selectedFilename = cleanPath.split(/[\\/]/).pop() || cleanPath;
    ci.isInspecting = true;
    ci.inspection = null;
    ci.errorMsg = "";
    renderImportChatModal();

    try {
      var insp = await api().inspectChatImportFile(cleanPath);
      ci.inspection = insp;
      ci.selectedFilename = (insp && insp.filename) || ci.selectedFilename;
      ci.speakerRoles = {};
      var speakers = Array.isArray(insp && insp.detected_speakers) ? insp.detected_speakers : [];
      speakers.forEach(function (sp) {
        if (sp && sp.name) {
          ci.speakerRoles[sp.name] = sp.guessed_role === "user" ? "user" : "assistant";
        }
      });

      var suggestedChars = Array.isArray(insp && insp.suggested_character_ids)
        ? insp.suggested_character_ids.filter(function (id) {
            return state.characters.some(function (c) { return c.id === id; });
          })
        : [];
      if (suggestedChars.length === 0 && state.characters.length > 0) {
        suggestedChars = [state.characters[0].id];
      }
      ci.selectedCharIds = suggestedChars;
      ci.isInspecting = false;
      renderImportChatModal();
    } catch (err) {
      ci.isInspecting = false;
      ci.inspection = null;
      ci.errorMsg = getErrorMessage(err);
      renderImportChatModal();
      showToast(ci.errorMsg);
    }
  }

  function renderImportExportsList() {
    var container = byId("importExportsList");
    if (!container) {
      return;
    }
    clearNode(container);
    var ci = state.chatImport;

    if (ci.isLoadingExports) {
      container.appendChild(el("p", {
        className: "help-note",
        text: "Caricamento file in data/exports/…"
      }));
      return;
    }

    if (!ci.exportsList || ci.exportsList.length === 0) {
      container.appendChild(el("p", {
        className: "help-note",
        text: "Nessun file già presente in data/exports/."
      }));
      return;
    }

    ci.exportsList.forEach(function (item) {
      if (!item || !item.path) {
        return;
      }
      var isActive = ci.selectedPath === item.path;
      var extLabel = String(item.format || item.filename.split(".").pop() || "file").toUpperCase();
      var sizeLabel = formatFileSizeReadable(item.size_bytes);
      var dateLabel = item.modified_at ? (" · " + formatUpdateDate(item.modified_at)) : "";

      container.appendChild(el("button", {
        type: "button",
        className: "import-export-item" + (isActive ? " active" : ""),
        disabled: Boolean(ci.isInspecting || ci.isImporting),
        onClick: function () { inspectChatImportPath(item.path); }
      }, [
        el("span", { className: "import-export-main" }, [
          el("span", { className: "import-export-name", text: item.filename || item.path }),
          el("span", { className: "import-export-meta", text: sizeLabel + dateLabel })
        ]),
        el("span", { className: "pill pill-sm", text: "." + extLabel.toLowerCase() })
      ]));
    });
  }

  function renderImportMessagesPreview() {
    var previewBox = byId("importMessagesPreview");
    if (!previewBox) {
      return;
    }
    clearNode(previewBox);
    var ci = state.chatImport;
    var insp = ci.inspection;
    var msgs = (insp && Array.isArray(insp.preview_messages)) ? insp.preview_messages.slice(0, 4) : [];

    if (msgs.length === 0) {
      previewBox.appendChild(el("p", {
        className: "help-note",
        text: "Nessun turno disponibile per l'anteprima."
      }));
      return;
    }

    msgs.forEach(function (m) {
      var spkName = m.speaker_name || "Personaggio";
      var effectiveRole = ci.speakerRoles[spkName] || m.role || "assistant";
      var isUser = effectiveRole === "user";
      previewBox.appendChild(el("article", {
        className: "import-preview-card " + (isUser ? "import-preview-card-user" : "import-preview-card-ai")
      }, [
        el("div", { className: "row-between" }, [
          el("strong", { className: "list-item-title", text: spkName }),
          el("span", {
            className: "pill pill-sm" + (isUser ? " pill-accent" : ""),
            text: isUser ? "Tu (Utente)" : "AI"
          })
        ]),
        el("p", { className: "import-preview-excerpt", text: m.excerpt || "" })
      ]));
    });
  }

  function renderImportChatModal() {
    var ci = state.chatImport;
    var insp = ci.inspection;

    var fileLabel = byId("importSelectedFileLabel");
    if (fileLabel) {
      if (ci.isInspecting) {
        fileLabel.textContent = "Analisi in corso: " + (ci.selectedFilename || "file") + "…";
      } else if (insp && (insp.filename || insp.path)) {
        fileLabel.textContent = insp.filename || insp.path;
      } else if (ci.selectedPath) {
        fileLabel.textContent = ci.selectedFilename || ci.selectedPath;
      } else {
        fileLabel.textContent = "Nessun file selezionato";
      }
    }

    var formatBadge = byId("importFormatBadge");
    if (formatBadge) {
      if (insp && insp.format) {
        formatBadge.textContent = String(insp.format).toUpperCase();
        formatBadge.classList.remove("is-hidden");
      } else {
        formatBadge.classList.add("is-hidden");
      }
    }

    var errorBox = byId("importErrorBox");
    if (errorBox) {
      if (ci.errorMsg) {
        errorBox.textContent = ci.errorMsg;
        errorBox.classList.remove("is-hidden");
      } else {
        errorBox.textContent = "";
        errorBox.classList.add("is-hidden");
      }
    }

    renderImportExportsList();

    var previewSection = byId("importPreviewSection");
    if (previewSection) {
      previewSection.classList.toggle("is-hidden", !insp);
    }

    var btnBrowse = byId("btnBrowseChatImport");
    if (btnBrowse) {
      btnBrowse.disabled = Boolean(ci.isInspecting || ci.isImporting);
    }

    var btnConfirm = byId("btnConfirmChatImport");
    if (btnConfirm) {
      btnConfirm.disabled = Boolean(!insp || ci.isInspecting || ci.isImporting);
      btnConfirm.textContent = ci.isImporting ? "Importazione in corso…" : "Importa come Nuova Storia";
    }

    if (!insp) {
      return;
    }

    var titleInput = byId("importChatTitleInput");
    if (titleInput) {
      titleInput.value = insp.title || "";
    }

    var metaSummary = byId("importMetaSummary");
    if (metaSummary) {
      clearNode(metaSummary);
      var msgCount = Number(insp.message_count || 0);
      var loreCount = Number(insp.lorebook_count || 0);
      metaSummary.appendChild(el("span", {
        className: "pill pill-sm",
        text: "Formato: ." + String(insp.format || "txt").toLowerCase()
      }));
      metaSummary.appendChild(el("span", {
        className: "pill pill-sm pill-accent",
        text: msgCount + (msgCount === 1 ? " messaggio" : " messaggi")
      }));
      if (insp.literary_style) {
        metaSummary.appendChild(el("span", {
          className: "pill pill-sm",
          text: "Stile: " + getStyleMeta(insp.literary_style).label
        }));
      }
      metaSummary.appendChild(el("span", {
        className: "pill pill-sm" + (insp.explicit_mode ? " pill-explicit-on" : ""),
        text: insp.explicit_mode ? "Esplicito ON" : "Esplicito OFF"
      }));
      if (insp.has_memory) {
        metaSummary.appendChild(el("span", {
          className: "pill pill-sm pill-ok",
          text: "Memoria lunga inclusa"
        }));
      }
      if (loreCount > 0) {
        metaSummary.appendChild(el("span", {
          className: "pill pill-sm pill-ok",
          text: "Lorebook: " + loreCount + (loreCount === 1 ? " voce" : " voci")
        }));
      }
    }

    var warningsBox = byId("importWarningsBox");
    if (warningsBox) {
      clearNode(warningsBox);
      var warnings = Array.isArray(insp.warnings) ? insp.warnings.filter(Boolean) : [];
      if (warnings.length > 0) {
        warningsBox.classList.remove("is-hidden");
        warnings.forEach(function (w) {
          warningsBox.appendChild(el("p", { className: "update-warning-note", text: String(w) }));
        });
      } else {
        warningsBox.classList.add("is-hidden");
      }
    }

    var personaSelect = byId("importPersonaSelect");
    if (personaSelect) {
      clearNode(personaSelect);
      var defPersona = getDefaultPersona();
      var chosenPersonaId = (insp.suggested_persona_id && state.personas.some(function (p) { return p.id === insp.suggested_persona_id; }))
        ? insp.suggested_persona_id
        : (defPersona ? defPersona.id : "");
      state.personas.forEach(function (p) {
        personaSelect.appendChild(el("option", {
          value: p.id,
          text: p.name + (p.role_summary ? " — " + p.role_summary : ""),
          selected: p.id === chosenPersonaId
        }));
      });
    }

    var charsBox = byId("importCharactersBox");
    if (charsBox) {
      clearNode(charsBox);
      if (state.characters.length === 0) {
        charsBox.appendChild(el("p", {
          className: "help-note",
          text: "Nessun personaggio AI ancora presente in archivio."
        }));
      } else {
        state.characters.forEach(function (c) {
          var isChecked = ci.selectedCharIds.indexOf(c.id) !== -1;
          var cb = el("input", {
            type: "checkbox",
            value: c.id,
            checked: isChecked,
            onChange: function (ev) {
              var checked = Boolean(ev.currentTarget.checked);
              var idx = ci.selectedCharIds.indexOf(c.id);
              if (checked && idx === -1) {
                ci.selectedCharIds.push(c.id);
              } else if (!checked && idx >= 0) {
                ci.selectedCharIds.splice(idx, 1);
              }
            }
          });
          charsBox.appendChild(el("label", { className: "checkbox-row" }, [
            cb,
            doc.createTextNode(c.name + (c.subtitle ? " (" + c.subtitle + ")" : ""))
          ]));
        });
      }
    }

    var hasMem = Boolean(insp.has_memory);
    var loreCountVal = Number(insp.lorebook_count || 0);
    var extraOptions = byId("importExtraOptions");
    var memRow = byId("importMemoryRow");
    var memCheck = byId("importMemoryCheck");
    var loreRow = byId("importLorebookRow");
    var loreCheck = byId("importLorebookCheck");

    if (memRow && memCheck) {
      memRow.classList.toggle("is-hidden", !hasMem);
      memCheck.checked = hasMem;
    }
    if (loreRow && loreCheck) {
      loreRow.classList.toggle("is-hidden", loreCountVal <= 0);
      loreCheck.checked = loreCountVal > 0;
      setText("importLorebookLabel", "Importa voci del Lorebook (" + loreCountVal + ")");
    }
    if (extraOptions) {
      extraOptions.classList.toggle("is-hidden", !hasMem && loreCountVal <= 0);
    }

    var speakersBox = byId("importSpeakersBox");
    if (speakersBox) {
      clearNode(speakersBox);
      var speakers = Array.isArray(insp.detected_speakers) ? insp.detected_speakers : [];
      if (speakers.length === 0) {
        speakersBox.appendChild(el("p", {
          className: "help-note",
          text: "Nessun parlante distinto rilevato nel file."
        }));
      } else {
        speakers.forEach(function (sp) {
          var spName = sp.name || "Personaggio";
          var count = Number(sp.count || 0);
          var currentRole = ci.speakerRoles[spName] || (sp.guessed_role === "user" ? "user" : "assistant");

          var btnUser = el("button", {
            type: "button",
            className: "segmented-btn" + (currentRole === "user" ? " active" : ""),
            text: "Tu (Utente)",
            attrs: { "aria-pressed": String(currentRole === "user") }
          });
          var btnAi = el("button", {
            type: "button",
            className: "segmented-btn" + (currentRole === "assistant" ? " active" : ""),
            text: "AI (Personaggio)",
            attrs: { "aria-pressed": String(currentRole === "assistant") }
          });

          function setSpeakerRole(nextRole) {
            ci.speakerRoles[spName] = nextRole;
            btnUser.classList.toggle("active", nextRole === "user");
            btnUser.setAttribute("aria-pressed", String(nextRole === "user"));
            btnAi.classList.toggle("active", nextRole === "assistant");
            btnAi.setAttribute("aria-pressed", String(nextRole === "assistant"));
            renderImportMessagesPreview();
          }

          btnUser.addEventListener("click", function () { setSpeakerRole("user"); });
          btnAi.addEventListener("click", function () { setSpeakerRole("assistant"); });

          speakersBox.appendChild(el("div", { className: "import-speaker-row" }, [
            el("div", { className: "import-speaker-info" }, [
              el("span", { className: "import-speaker-name", text: spName }),
              el("span", {
                className: "pill pill-sm",
                text: count + (count === 1 ? " turno" : " turni")
              })
            ]),
            el("div", { className: "segmented", attrs: { role: "group", "aria-label": "Ruolo per " + spName } }, [
              btnUser,
              btnAi
            ])
          ]));
        });
      }
    }

    renderImportMessagesPreview();
  }

  async function handleConfirmChatImport() {
    var ci = state.chatImport;
    if (!ci.inspection || !ci.selectedPath || ci.isImporting || ci.isInspecting) {
      return;
    }
    var titleInput = byId("importChatTitleInput");
    var personaSelect = byId("importPersonaSelect");
    var memCheck = byId("importMemoryCheck");
    var loreCheck = byId("importLorebookCheck");

    var chosenTitle = titleInput && titleInput.value.trim()
      ? titleInput.value.trim()
      : (ci.inspection.title || "Chat importata");

    var options = {
      title: chosenTitle,
      user_persona_id: (personaSelect && personaSelect.value) || ci.inspection.suggested_persona_id || null,
      active_character_ids: ci.selectedCharIds.slice(),
      speaker_roles: Object.assign({}, ci.speakerRoles),
      import_memory: Boolean(ci.inspection.has_memory && memCheck && memCheck.checked),
      import_lorebook: Boolean(Number(ci.inspection.lorebook_count || 0) > 0 && loreCheck && loreCheck.checked)
    };

    ci.isImporting = true;
    ci.errorMsg = "";
    renderImportChatModal();

    try {
      var importedStory = await api().importChatFromFile(ci.selectedPath, options);
      state.stories = await api().listStories();
      state.activeStoryId = importedStory.id;
      state.activeStory = importedStory;
      replaceStoryInList(importedStory);
      state.composerTargetCharId = "";
      state.editingMsgId = null;
      state.preferences = await api().updatePreferences({ active_story_id: importedStory.id });

      ci.isImporting = false;
      closeModal("modalImportChat");
      closeDrawers();
      setArchiveTab("storie");
      renderAll();
      scrollNarrativeToBottomIfNear(true);

      var importedCount = Array.isArray(importedStory.messages) ? importedStory.messages.length : 0;
      showToast("Storia «" + importedStory.title + "» importata (" + importedCount + " messaggi).");
    } catch (err) {
      ci.isImporting = false;
      ci.errorMsg = getErrorMessage(err);
      renderImportChatModal();
      showToast(ci.errorMsg);
    }
  }

  /* ========================================================================
     Gestore Modelli AI (.gguf) & Motore Locale llama-server (#modalModels)
     ======================================================================== */
  async function openModelsModal() {
    openModal("modalModels");
    renderModelsModalSections();
    try {
      await refreshAiRuntimeAndCatalog();
      renderAppAndMigrationInfo();
      renderRightPanel();
      renderCenterStage();
      renderModelsModalSections();
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  function renderModelsHardwareBanner() {
    var container = byId("modelsHardwareSection");
    if (!container) {
      return;
    }
    clearNode(container);
    var info = state.appInfo || {};
    var hw = info.hardware || {};
    var gpuName = hw.gpu_name || "Scheda Video CUDA (16 GB VRAM target)";
    var vramLabel = formatMemPair(hw.vram_used_mb, hw.vram_total_mb, "Rilevata all'avvio .exe");
    var ramLabel = formatMemPair(hw.ram_used_mb, hw.ram_total_mb, "Rilevata all'avvio .exe");

    container.appendChild(el("div", { className: "hardware-banner-grid" }, [
      el("div", { className: "diag-tile" }, [
        el("span", { className: "diag-label", text: "Scheda Video (AI Attore)" }),
        el("span", { className: "diag-value", text: gpuName })
      ]),
      el("div", { className: "diag-tile" }, [
        el("span", { className: "diag-label", text: "Memoria Video (VRAM)" }),
        el("span", { className: "diag-value", text: vramLabel })
      ]),
      el("div", { className: "diag-tile" }, [
        el("span", { className: "diag-label", text: "Memoria PC (RAM · AI Regista)" }),
        el("span", { className: "diag-value", text: ramLabel })
      ])
    ]));
  }

  function renderModelsRuntimeSection() {
    var container = byId("modelsRuntimeSection");
    if (!container) {
      return;
    }
    clearNode(container);

    var rt = state.runtimeStatus || {
      status: "missing",
      cuda_ready: false,
      cpu_ready: false,
      install_percent: 0,
      step: "",
      message: "Controllo del motore locale llama-server in runtime/…"
    };
    var prog = state.runtimeInstallProgress;
    var isInstalling = rt.status === "installing" ||
      rt.status === "running" ||
      Boolean(prog && (prog.status === "running" || prog.status === "installing"));
    var isUninstalling = Boolean(state.isUninstallingRuntime);
    var pct = clampInt((prog && prog.percent != null ? prog.percent : rt.install_percent), 0, 100, 0);
    var stepText = (prog && (prog.step || prog.message)) || rt.step || rt.message || "";
    var cudaReady = Boolean((prog && prog.cuda_ready) || rt.cuda_ready);
    var cpuReady = Boolean((prog && prog.cpu_ready) || rt.cpu_ready);
    var bothReady = cudaReady && cpuReady && !isInstalling;

    var cardChildren = [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Motore Locale (llama-server in runtime/)" }),
        el("span", {
          className: bothReady ? "pill pill-sm pill-ok" : (isInstalling ? "pill pill-sm pill-accent" : "pill pill-sm pill-warn"),
          text: bothReady ? "✓ Pronto" : (isInstalling ? "Installazione " + pct + "%" : (isUninstalling ? "Disinstallazione…" : "Da installare"))
        })
      ]),
      el("div", { className: "row-wrap" }, [
        el("span", {
          className: cudaReady ? "pill pill-sm pill-ok" : "pill pill-sm pill-warn",
          text: "Motore GPU (Attore): " + (cudaReady ? "✓ Pronto" : "Non installato")
        }),
        el("span", {
          className: cpuReady ? "pill pill-sm pill-ok" : "pill pill-sm pill-warn",
          text: "Motore CPU (Regista): " + (cpuReady ? "✓ Pronto" : "Non installato")
        })
      ]),
      stepText ? el("p", { className: "help-note", text: stepText }) : null
    ];

    if (isInstalling) {
      var rtDlMb = prog && prog.downloaded_mb != null ? Number(prog.downloaded_mb) : 0;
      var rtTotMb = prog && prog.total_mb != null ? Number(prog.total_mb) : 0;
      var rtSpeed = prog && prog.speed_mb_s ? (" · " + Number(prog.speed_mb_s).toFixed(1) + " MB/s") : "";
      var rtSizeProg = rtTotMb > 0
        ? (rtDlMb + " / " + rtTotMb + " MB")
        : (rtDlMb > 0 ? rtDlMb + " MB" : "Preparazione binari in runtime/…");
      var rtEtaSec = prog ? computeEtaSeconds(prog) : null;
      var rtProgress = doc.createElement("progress");
      rtProgress.className = "progress-bar";
      rtProgress.max = 100;
      rtProgress.value = pct;
      cardChildren.push(el("div", { className: "progress-wrap" }, [
        el("div", { className: "progress-meta" }, [
          el("span", { text: rtSizeProg + rtSpeed }),
          el("span", { text: pct + "%" })
        ]),
        rtProgress,
        el("div", { className: "progress-meta" }, [
          el("span", { text: formatEtaHoursMinutes(rtEtaSec) })
        ])
      ]));
    }

    var actionButtons = [
      el("button", {
        type: "button",
        id: "btnInstallRuntime",
        className: "btn btn-sm " + (bothReady ? "btn-soft" : "btn-primary"),
        disabled: isInstalling || isUninstalling,
        text: isInstalling
          ? "Installazione in corso…"
          : (bothReady ? "↻ Aggiorna / Reinstalla motore AI (llama.cpp)" : "Scarica e installa motore AI (llama.cpp)"),
        onClick: handleInstallRuntime
      })
    ];
    if ((cudaReady || cpuReady) && !isInstalling) {
      actionButtons.push(el("button", {
        type: "button",
        id: "btnUninstallRuntime",
        className: "btn btn-sm btn-danger",
        disabled: isUninstalling,
        text: isUninstalling ? "Disinstallazione…" : "Disinstalla motore",
        onClick: handleUninstallRuntime
      }));
    }
    actionButtons.push(el("button", {
      type: "button",
      className: "btn btn-sm btn-ghost",
      disabled: isUninstalling,
      text: "Apri runtime/",
      onClick: function () { openFolderWithToast("runtime"); }
    }));
    var actionRow = el("div", { className: "row-wrap" }, actionButtons);
    cardChildren.push(actionRow);

    container.appendChild(el("section", {
      className: "panel-card" + (!bothReady ? " panel-card-explicit" : "")
    }, cardChildren));
  }

  function renderModelCard(m) {
    var dl = state.modelDownloads[m.id] || null;
    var status = dl && dl.status === "downloading" ? "downloading" : (m.status || "not_downloaded");
    var activeRoles = Array.isArray(m.active_roles) ? m.active_roles.slice() : [];
    var dual = getDualAiState();
    if (dual.actor_model_id === m.id && activeRoles.indexOf("actor") === -1) {
      activeRoles.push("actor");
    }
    if (dual.director_model_id === m.id && activeRoles.indexOf("director") === -1) {
      activeRoles.push("director");
    }
    var isActiveActor = activeRoles.indexOf("actor") !== -1;
    var isActiveDirector = activeRoles.indexOf("director") !== -1;
    var isActiveAny = status === "active" || isActiveActor || isActiveDirector;
    var isInstalled = status === "installed" || isActiveAny;
    var isDownloading = status === "downloading";

    var pct = clampInt(dl && dl.percent != null ? dl.percent : m.download_progress, 0, 100, 0);
    var statusText = isActiveAny
      ? "Attivo"
      : (isDownloading ? "In scaricamento " + pct + "%" : (isInstalled ? "Installato" : "Non scaricato"));
    var statusPillCls = isActiveAny
      ? "pill pill-sm pill-ok"
      : (isDownloading ? "pill pill-sm pill-accent" : (isInstalled ? "pill pill-sm" : "pill pill-sm pill-warn"));

    var memMb = m.mem_estimated_mb || m.estimated_vram_mb || m.estimated_ram_mb || 0;
    var memUnit = m.role === "director" ? "RAM" : "VRAM";
    var memLabel = memMb > 0 ? ("~" + (Number(memMb) / 1024).toFixed(1) + " GB " + memUnit) : "Stima n/d";
    var sizeLabel = m.size_gb ? (Number(m.size_gb).toFixed(2) + " GB") : "Dimensione n/d";

    var metaChildren = [
      el("span", { className: statusPillCls, text: statusText })
    ];
    if (m.recommended || m.badge) {
      metaChildren.push(el("span", {
        className: "pill pill-sm" + (m.recommended ? " pill-accent" : ""),
        text: m.badge || "Consigliato"
      }));
    }
    metaChildren.push(el("span", { text: "Peso: " + sizeLabel }));
    metaChildren.push(el("span", { text: "Memoria stimata: " + memLabel }));

    var actions = [];
    if (isDownloading) {
      var jobId = (dl && dl.job_id) || m.job_id;
      if (jobId) {
        actions.push(el("button", {
          type: "button",
          className: "btn btn-sm btn-danger",
          text: "Annulla",
          onClick: function () { handleCancelModelDownload(jobId, m.id); }
        }));
      }
    } else if (!isInstalled) {
      actions.push(el("button", {
        type: "button",
        className: "btn btn-sm btn-soft",
        text: "Scarica" + (m.size_gb ? " (" + Number(m.size_gb).toFixed(1) + " GB)" : ""),
        onClick: function () { handleDownloadModel(m.id); }
      }));
    } else {
      var canActor = m.role === "actor" || m.role === "both";
      var canDirector = m.role === "director" || m.role === "both";
      var canVision = m.role === "vision";

      if (canActor) {
        if (state.activatingModelKey === m.id + ":actor" || (isActiveActor && dual.actor_status === "starting")) {
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-soft",
            disabled: true
          }, makeSpinnerNodes("Avvio Attore…")));
        } else if (isActiveActor) {
          actions.push(el("span", { className: "pill pill-sm pill-ok", text: "✓ Attivo come Attore" }));
        } else {
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-primary",
            disabled: Boolean(state.startingRoles.actor || state.activatingModelKey),
            text: "Attiva come Attore",
            onClick: function () { handleActivateModel(m.id, "actor"); }
          }));
        }
      }
      if (canDirector) {
        if (state.activatingModelKey === m.id + ":director" || (isActiveDirector && dual.director_status === "starting")) {
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-soft",
            disabled: true
          }, makeSpinnerNodes("Avvio Regista…")));
        } else if (isActiveDirector) {
          actions.push(el("span", { className: "pill pill-sm pill-ok", text: "✓ Attivo come Regista" }));
        } else {
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-primary",
            disabled: Boolean(state.startingRoles.director || state.activatingModelKey),
            text: "Attiva come Regista",
            onClick: function () { handleActivateModel(m.id, "director"); }
          }));
        }
      }
      if (canVision) {
        var visionMissingMmproj = Boolean(m.needs_mmproj && !m.mmproj_path);
        if (visionMissingMmproj) {
          actions.push(el("span", { className: "pill pill-sm pill-warn", text: "Manca mmproj" }));
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-soft",
            text: "Scarica completo",
            onClick: function () { handleDownloadModel(m.id); }
          }));
        } else if (status === "active") {
          actions.push(el("span", { className: "pill pill-sm pill-ok", text: "✓ Selezionato per Vision" }));
        } else {
          actions.push(el("button", {
            type: "button",
            className: "btn btn-sm btn-primary",
            disabled: Boolean(state.startingRoles.vision || state.activatingModelKey),
            text: "Seleziona per Analisi Immagini",
            onClick: function () { handleActivateModel(m.id, "vision"); }
          }));
        }
      }
      var isDeleting = Boolean(state.deletingModelIds[m.id]);
      actions.push(el("button", {
        type: "button",
        className: "btn btn-sm btn-danger",
        disabled: isDeleting,
        text: isDeleting ? "Eliminazione…" : "Elimina",
        onClick: function () { handleDeleteModelDirect(m); }
      }));
    }

    var cardChildren = [
      el("div", { className: "model-card-header" }, [
        el("div", { className: "model-card-info" }, [
          el("div", { className: "list-item-title", text: m.name }),
          el("div", { className: "model-meta-row" }, metaChildren)
        ]),
        el("div", { className: "model-card-actions" }, actions)
      ]),
      m.description ? el("p", { className: "help-note", text: m.description }) : null
    ];

    if (isDownloading) {
      var dlMb = dl && dl.downloaded_mb != null ? Number(dl.downloaded_mb) : 0;
      var totMb = dl && dl.total_mb != null ? Number(dl.total_mb) : Math.round(Number(m.size_gb || 0) * 1024);
      var speed = dl && dl.speed_mb_s ? (" · " + Number(dl.speed_mb_s).toFixed(1) + " MB/s") : "";
      var sizeProg = totMb > 0 ? (dlMb + " / " + totMb + " MB") : (dlMb > 0 ? dlMb + " MB" : "");
      var etaSec = dl ? computeEtaSeconds(dl) : null;
      var progressNode = doc.createElement("progress");
      progressNode.className = "progress-bar";
      progressNode.max = 100;
      progressNode.value = pct;
      cardChildren.push(el("div", { className: "progress-wrap" }, [
        el("div", { className: "progress-meta" }, [
          el("span", { text: (sizeProg || "Scaricamento in corso…") + speed }),
          el("span", { text: pct + "%" })
        ]),
        progressNode,
        el("div", { className: "progress-meta" }, [
          el("span", { text: formatEtaHoursMinutes(etaSec) })
        ])
      ]));
    }

    return el("div", { className: "model-card" + (isActiveAny ? " active" : "") }, cardChildren);
  }

  function renderModelsCatalogSection() {
    var container = byId("modelsCatalogSection");
    if (!container) {
      return;
    }
    clearNode(container);

    var models = Array.isArray(state.models) ? state.models : [];
    var installedCount = models.filter(function (m) {
      return m.status === "installed" || m.status === "active";
    }).length;
    var installedGb = models.reduce(function (acc, m) {
      if (m.status === "installed" || m.status === "active") {
        return acc + (Number(m.size_gb) || 0);
      }
      return acc;
    }, 0);

    var filterBar = el("div", { className: "models-filter-bar" }, [
      el("div", { className: "row-wrap", attrs: { role: "group", "aria-label": "Filtra modelli per ruolo" } }, [
        el("button", {
          type: "button",
          className: "chip" + (state.modelsFilter === "all" ? " active" : ""),
          text: "Tutti (" + models.length + ")",
          onClick: function () { state.modelsFilter = "all"; renderModelsCatalogSection(); }
        }),
        el("button", {
          type: "button",
          className: "chip" + (state.modelsFilter === "actor" ? " active" : ""),
          text: "AI Attore (GPU VRAM)",
          onClick: function () { state.modelsFilter = "actor"; renderModelsCatalogSection(); }
        }),
        el("button", {
          type: "button",
          className: "chip" + (state.modelsFilter === "director" ? " active" : ""),
          text: "AI Regista (CPU + RAM)",
          onClick: function () { state.modelsFilter = "director"; renderModelsCatalogSection(); }
        }),
        el("button", {
          type: "button",
          className: "chip" + (state.modelsFilter === "vision" ? " active" : ""),
          text: "Analisi Immagini (Vision)",
          onClick: function () { state.modelsFilter = "vision"; renderModelsCatalogSection(); }
        })
      ]),
      el("span", {
        className: "help-note",
        text: "Installati sul PC: " + installedCount + " (" + installedGb.toFixed(2) + " GB)"
      })
    ]);
    container.appendChild(filterBar);

    var actorList = models.filter(function (m) {
      return m.role === "actor" || m.role === "both";
    });
    var directorList = models.filter(function (m) {
      return m.role === "director" || m.role === "both";
    });
    var visionList = models.filter(function (m) {
      return m.role === "vision";
    });

    if (state.modelsFilter === "all" || state.modelsFilter === "actor") {
      var actorStack = el("div", { className: "list-stack" });
      if (actorList.length === 0) {
        actorStack.appendChild(el("p", { className: "help-note", text: "Nessun modello AI Attore nel catalogo." }));
      } else {
        actorList.forEach(function (m) { actorStack.appendChild(renderModelCard(m)); });
      }
      container.appendChild(el("div", { className: "stack-sm mt-md" }, [
        el("h3", { className: "models-section-title", text: "AI Attore — Scheda Video (GPU VRAM)" }),
        el("p", {
          className: "help-note",
          text: "Scrive i dialoghi, le azioni e lo stile letterario della storia in italiano."
        }),
        actorStack
      ]));
    }

    if (state.modelsFilter === "all" || state.modelsFilter === "director") {
      var dirStack = el("div", { className: "list-stack" });
      if (directorList.length === 0) {
        dirStack.appendChild(el("p", { className: "help-note", text: "Nessun modello AI Regista nel catalogo." }));
      } else {
        directorList.forEach(function (m) { dirStack.appendChild(renderModelCard(m)); });
      }
      container.appendChild(el("div", { className: "stack-sm mt-md" }, [
        el("h3", { className: "models-section-title", text: "AI Regista — Memoria del PC (CPU + RAM)" }),
        el("p", {
          className: "help-note",
          text: "Aggiorna riassunti e appunti in background senza occupare la scheda video."
        }),
        dirStack
      ]));
    }

    if (state.modelsFilter === "all" || state.modelsFilter === "vision") {
      var visionStack = el("div", { className: "list-stack" });
      if (visionList.length === 0) {
        visionStack.appendChild(el("p", { className: "help-note", text: "Nessun modello Vision nel catalogo." }));
      } else {
        visionList.forEach(function (m) { visionStack.appendChild(renderModelCard(m)); });
      }
      container.appendChild(el("div", { className: "stack-sm mt-md" }, [
        el("h3", { className: "models-section-title", text: "Analisi Immagini (Vision) — Scheda Video su richiesta" }),
        el("p", {
          className: "help-note",
          text: "Viene caricato in VRAM solo quando premi «Compila da immagini» nei Personaggi o nei Profili, poi si richiude subito liberando la scheda video."
        }),
        visionStack
      ]));
    }
  }

  function renderModelsImportSection() {
    var container = byId("modelsImportSection");
    if (!container) {
      return;
    }
    clearNode(container);

    var pathInput = el("input", {
      type: "text",
      id: "importModelPath",
      className: "input",
      value: state.importForm.filePath || "",
      placeholder: "C:\\Modelli\\mio-modello.gguf"
    });
    pathInput.addEventListener("input", function (ev) {
      state.importForm.filePath = ev.currentTarget.value;
    });

    var roleSelect = el("select", {
      id: "importModelRole",
      className: "select",
      onChange: function (ev) {
        state.importForm.role = ev.currentTarget.value;
        renderModelsImportSection();
      }
    }, [
      el("option", { value: "actor", text: "AI Attore — GPU VRAM", selected: state.importForm.role !== "director" && state.importForm.role !== "vision" }),
      el("option", { value: "director", text: "AI Regista — CPU + RAM", selected: state.importForm.role === "director" }),
      el("option", { value: "vision", text: "Analisi Immagini (Vision) — GPU VRAM", selected: state.importForm.role === "vision" })
    ]);

    var nameInput = el("input", {
      type: "text",
      id: "importModelName",
      className: "input",
      value: state.importForm.displayName || "",
      placeholder: "Nome visualizzato (facoltativo)"
    });
    nameInput.addEventListener("input", function (ev) {
      state.importForm.displayName = ev.currentTarget.value;
    });

    var mmprojField = null;
    if (state.importForm.role === "vision") {
      var mmprojInput = el("input", {
        type: "text",
        id: "importModelMmproj",
        className: "input",
        value: state.importForm.mmprojPath || "",
        placeholder: "C:\\Modelli\\mmproj-model.gguf (facoltativo se nella stessa cartella)"
      });
      mmprojInput.addEventListener("input", function (ev) {
        state.importForm.mmprojPath = ev.currentTarget.value;
      });
      mmprojField = el("div", { className: "field" }, [
        el("label", { htmlFor: "importModelMmproj", text: "Modulo visivo mmproj (.gguf)" }),
        el("div", { className: "import-path-row" }, [
          mmprojInput,
          el("button", {
            type: "button",
            id: "btnBrowseMmprojGguf",
            className: "btn btn-sm",
            text: "Scegli mmproj .gguf…",
            onClick: function () { handleBrowseGgufFile("mmprojPath"); }
          })
        ])
      ]);
    }

    container.appendChild(el("section", { className: "panel-card" }, [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Importa file .gguf dal PC" })
      ]),
      el("p", {
        className: "help-note",
        text: "Hai già scaricato un modello .gguf sul tuo computer? Selezionalo qui per copiarlo o collegarlo in models/."
      }),
      el("div", { className: "field" }, [
        el("label", { htmlFor: "importModelPath", text: "Percorso del file .gguf" }),
        el("div", { className: "import-path-row" }, [
          pathInput,
          el("button", {
            type: "button",
            id: "btnBrowseGguf",
            className: "btn btn-sm",
            text: "Scegli file .gguf dal PC…",
            onClick: function () { handleBrowseGgufFile("filePath"); }
          })
        ])
      ]),
      mmprojField,
      el("div", { className: "two-col-form" }, [
        el("div", { className: "field" }, [
          el("label", { htmlFor: "importModelRole", text: "Ruolo del modello" }),
          roleSelect
        ]),
        el("div", { className: "field" }, [
          el("label", { htmlFor: "importModelName", text: "Nome personalizzato (facoltativo)" }),
          nameInput
        ])
      ]),
      el("div", { className: "row-wrap" }, [
        el("button", {
          type: "button",
          id: "btnImportModelSubmit",
          className: "btn btn-sm btn-primary",
          text: "Importa modello",
          onClick: handleImportLocalModel
        }),
        el("button", {
          type: "button",
          className: "btn btn-sm btn-ghost",
          text: "Apri cartella models/",
          onClick: function () { openFolderWithToast("models"); }
        })
      ])
    ]));
  }

  function renderModelsModalSections() {
    renderModelsHardwareBanner();
    renderModelsRuntimeSection();
    renderModelsCatalogSection();
    renderModelsImportSection();
  }

  async function handleInstallRuntime() {
    try {
      state.runtimeInstallProgress = {
        job_id: null,
        status: "running",
        percent: 5,
        downloaded_mb: 0,
        total_mb: 0,
        speed_mb_s: 0,
        eta_seconds: null,
        message: "Avvio installazione motore AI…"
      };
      renderModelsRuntimeSection();
      updateModelsButtonState();
      var res = await api().installRuntime(true, true);
      state.runtimeInstallProgress = Object.assign({}, state.runtimeInstallProgress || {}, {
        job_id: (res && res.job_id) || null,
        status: (res && res.status) || "running",
        percent: 5,
        message: (res && res.message) || "Avvio installazione motore AI…"
      });
      renderModelsRuntimeSection();
      updateModelsButtonState();
      showToast("Installazione motore AI avviata in background…");
    } catch (err) {
      state.runtimeInstallProgress = null;
      renderModelsRuntimeSection();
      updateModelsButtonState();
      showToast(getErrorMessage(err));
    }
  }

  async function handleUninstallRuntime() {
    if (state.isUninstallingRuntime) {
      return;
    }
    state.isUninstallingRuntime = true;
    renderModelsRuntimeSection();
    try {
      var res = await api().uninstallRuntime();
      state.runtimeInstallProgress = null;
      if (res && typeof res === "object") {
        state.runtimeStatus = Object.assign({}, state.runtimeStatus || {}, {
          status: res.status || "missing",
          cuda_ready: Boolean(res.cuda_ready),
          cpu_ready: Boolean(res.cpu_ready),
          install_percent: 0,
          step: res.message || "Motore llama-server non ancora installato in runtime/.",
          message: res.message || "Motore llama-server disinstallato completamente senza tracce residue."
        });
      }
      await refreshAiRuntimeAndCatalog();
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsHardwareBanner();
        renderModelsRuntimeSection();
      }
      showToast((res && res.message) || "Motore llama-server disinstallato completamente senza tracce residue.");
    } catch (err) {
      showToast(getErrorMessage(err));
    } finally {
      state.isUninstallingRuntime = false;
      if (isModalOpen("modalModels")) {
        renderModelsRuntimeSection();
      }
    }
  }

  async function handleDownloadModel(modelId) {
    try {
      var res = await api().downloadModel(modelId);
      if (res && res.job_id) {
        state.modelDownloads[modelId] = Object.assign({
          job_id: res.job_id,
          status: "downloading",
          percent: 0,
          downloaded_mb: 0,
          total_mb: 0,
          speed_mb_s: 0,
          eta_seconds: null
        }, state.modelDownloads[modelId] || {});
      }
      renderModelsCatalogSection();
      updateModelsButtonState();
    } catch (err) {
      delete state.modelDownloads[modelId];
      renderModelsCatalogSection();
      updateModelsButtonState();
      showToast(getErrorMessage(err));
    }
  }

  async function handleCancelModelDownload(jobId, modelId) {
    try {
      await api().cancelModelDownload(jobId);
      if (modelId) {
        delete state.modelDownloads[modelId];
      }
      await refreshAiRuntimeAndCatalog();
      renderAppAndMigrationInfo();
      renderModelsCatalogSection();
      showToast("Scaricamento del modello annullato.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleActivateModel(modelId, role) {
    if (state.startingRoles[role] || state.activatingModelKey) {
      return;
    }
    var roleLabel = role === "director"
      ? "AI Regista (RAM)"
      : (role === "vision" ? "Modello Vision (VRAM su richiesta)" : "AI Attore (GPU VRAM)");
    state.startingRoles[role] = true;
    state.activatingModelKey = modelId + ":" + role;
    renderAll();
    if (isModalOpen("modalModels")) {
      renderModelsModalSections();
    }
    showToast("Attivazione e caricamento " + roleLabel + " in corso…");
    try {
      var res = await api().activateModel(modelId, role);
      state.startingRoles[role] = false;
      state.activatingModelKey = null;
      await refreshAiRuntimeAndCatalog();
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
      if (res && res.instance_status === "ready") {
        showToast(roleLabel + " attivata e pronta.");
      } else if (res && res.status_message) {
        showToast("Modello attivato · " + res.status_message);
      } else {
        showToast("Modello attivato per " + roleLabel + ".");
      }
    } catch (err) {
      state.startingRoles[role] = false;
      state.activatingModelKey = null;
      await refreshAiRuntimeAndCatalog().catch(function () {});
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
      showToast(getErrorMessage(err));
    }
  }

  async function handleDeleteModelDirect(m) {
    if (!m || !m.id || state.deletingModelIds[m.id]) {
      return;
    }
    state.deletingModelIds[m.id] = true;
    if (isModalOpen("modalModels")) {
      renderModelsCatalogSection();
    }
    try {
      await api().deleteModel(m.id);
      delete state.modelDownloads[m.id];
      delete state.deletingModelIds[m.id];
      await refreshAiRuntimeAndCatalog();
      renderAll();
      if (isModalOpen("modalModels")) {
        renderModelsHardwareBanner();
        renderModelsCatalogSection();
      }
      showToast("Modello «" + m.name + "» eliminato.");
    } catch (err) {
      delete state.deletingModelIds[m.id];
      if (isModalOpen("modalModels")) {
        renderModelsCatalogSection();
      }
      showToast(getErrorMessage(err));
    }
  }

  async function handleBrowseGgufFile(targetField) {
    var fieldKey = targetField === "mmprojPath" ? "mmprojPath" : "filePath";
    try {
      var selected = await api().browseGgufFile();
      var chosenPath = null;
      if (selected && typeof selected === "object" && !selected.cancelled && typeof selected.file_path === "string" && selected.file_path.trim()) {
        chosenPath = selected.file_path.trim();
      } else if (typeof selected === "string" && selected.trim()) {
        chosenPath = selected.trim();
      }
      if (chosenPath) {
        state.importForm[fieldKey] = chosenPath;
        renderModelsImportSection();
      } else if (!api().isTauriRuntime()) {
        showToast("Selettore file nativo disponibile in AI-Chara-Play.exe (puoi scrivere il percorso .gguf a mano).");
      }
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  async function handleImportLocalModel() {
    var filePath = String(state.importForm.filePath || "").trim();
    if (!filePath) {
      showToast("Seleziona o inserisci il percorso di un file .gguf.");
      return;
    }
    try {
      var imported = await api().importLocalModel(
        filePath,
        state.importForm.role || "actor",
        String(state.importForm.displayName || "").trim() || null,
        state.importForm.role === "vision" ? (String(state.importForm.mmprojPath || "").trim() || null) : null
      );
      state.importForm.filePath = "";
      state.importForm.mmprojPath = "";
      state.importForm.displayName = "";
      await refreshAiRuntimeAndCatalog();
      renderModelsCatalogSection();
      renderModelsImportSection();
      showToast("Modello «" + ((imported && imported.name) || "locale") + "» importato e pronto per essere attivato.");
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  /* ========================================================================
     Aggiornamenti Online (GitHub) & Offline (.zip) (#modalUpdates)
     ======================================================================== */
  function stripVersionPrefix(raw) {
    return String(raw || "").trim().replace(/^v/i, "");
  }

  function parseSemverTuple(raw) {
    var clean = stripVersionPrefix(raw);
    var m = clean.match(/^(\d+)\.(\d+)\.(\d+)(?:-([a-zA-Z]+)\.?(\d+)?)?/);
    if (!m) {
      return null;
    }
    var tag = (m[4] || "").toLowerCase();
    var rank = 4;
    if (tag === "dev") { rank = 0; }
    else if (tag === "alpha") { rank = 1; }
    else if (tag === "beta") { rank = 2; }
    else if (tag === "rc") { rank = 3; }
    else if (tag) { rank = 1; }
    return [
      Number(m[1]),
      Number(m[2]),
      Number(m[3]),
      rank,
      m[5] ? Number(m[5]) : 0
    ];
  }

  function compareVersions(candidate, current) {
    var pa = parseSemverTuple(candidate);
    var pb = parseSemverTuple(current);
    if (!pa || !pb) {
      return null;
    }
    for (var i = 0; i < pa.length; i += 1) {
      if (pa[i] > pb[i]) { return 1; }
      if (pa[i] < pb[i]) { return -1; }
    }
    return 0;
  }

  function formatUpdateDate(raw) {
    if (!raw) {
      return "Mai controllato";
    }
    var d = new Date(raw);
    if (isNaN(d.getTime())) {
      return String(raw);
    }
    try {
      return d.toLocaleString("it-IT", { dateStyle: "short", timeStyle: "short" });
    } catch (_err) {
      return String(raw);
    }
  }

  function isGithubJobActive(job) {
    return Boolean(
      job &&
      (job.status === "queued" || job.status === "downloading" || job.status === "verifying")
    );
  }

  function updateUpdatesButtonState() {
    var btn = byId("btnOpenUpdates");
    var dot = byId("btnUpdatesDot");
    var label = byId("updatesBtnLabel");
    var uState = state.updateState || {};
    var info = uState.updatesInfo;
    var job = uState.githubJob;

    if (isGithubJobActive(job)) {
      var rawPct = job.percent != null ? job.percent : (job.progress_percent != null ? job.progress_percent : 0);
      var pct = clampInt(rawPct, 0, 100, 0);
      var etaSec = computeEtaSeconds(job);
      var compactEta = formatCompactEta(etaSec);
      if (dot) {
        dot.className = "dot dot-warn";
      }
      if (label) {
        label.textContent = "Aggiornamenti · " + pct + "%" + (compactEta ? " (" + compactEta + ")" : "");
      }
      if (btn) {
        btn.title = "Scaricamento aggiornamento in corso (" + pct + "%) — " + formatEtaHoursMinutes(etaSec);
      }
      return;
    }

    if (label) {
      label.textContent = "Aggiornamenti";
    }

    var hasReady = Boolean(job && job.status === "ready");
    var hasUpdate = Boolean(info && (info.update_available || info.status === "update_available"));
    if (dot) {
      if (hasReady || hasUpdate) {
        dot.className = "dot dot-ok";
      } else {
        dot.className = "dot dot-ok is-hidden";
      }
    }
    if (btn) {
      btn.title = hasReady
        ? "Aggiornamento scaricato e verificato: pronto per l'installazione"
        : (hasUpdate
          ? "Nuova versione disponibile su GitHub Releases"
          : "Aggiornamenti online (GitHub) o locali (.zip) e cronologia versioni");
    }
  }

  function getUpdateStatusMeta(upd, isChecking) {
    if (isChecking) {
      return { pillClass: "pill pill-sm pill-accent", label: "Controllo su GitHub in corso…" };
    }
    var st = (upd && upd.status) || "never_checked";
    if (upd && (upd.update_available || st === "update_available")) {
      var latestVer = upd.latest_version || (upd.latest_release && upd.latest_release.version) || "";
      return {
        pillClass: "pill pill-sm pill-ok",
        label: latestVer ? ("Nuova versione disponibile (v" + stripVersionPrefix(latestVer) + ")") : "Nuova versione disponibile"
      };
    }
    if (st === "up_to_date") {
      return { pillClass: "pill pill-sm pill-ok", label: "Aggiornato" };
    }
    if (st === "rate_limited") {
      return { pillClass: "pill pill-sm pill-warn", label: "Limite richieste GitHub" };
    }
    if (st === "private_or_unavailable" || st === "network_error" || st === "offline" || st === "unavailable" || st === "error") {
      return { pillClass: "pill pill-sm pill-warn", label: "Repository privata / non raggiungibile" };
    }
    if (st === "no_releases") {
      return { pillClass: "pill pill-sm pill-warn", label: "Nessuna release pubblicata" };
    }
    return { pillClass: "pill pill-sm", label: "In attesa di controllo" };
  }

  async function refreshUpdatesStatus(silent) {
    if (!api() || typeof api().getUpdatesStatus !== "function") {
      return null;
    }
    try {
      var res = await api().getUpdatesStatus();
      state.updateState.updatesInfo = res;
      if (res && res.active_job && !state.updateState.githubJob) {
        state.updateState.githubJob = res.active_job;
      }
      updateUpdatesButtonState();
      return res;
    } catch (err) {
      if (!silent) {
        state.updateState.errorMsg = getErrorMessage(err);
      }
      return null;
    }
  }

  async function openUpdatesModal() {
    openModal("modalUpdates");
    renderUpdatesModalBody();
    await refreshUpdatesStatus(false);
    renderUpdatesModalBody();
  }

  async function handleToggleIncludePrereleases(include) {
    var uState = state.updateState;
    if (uState.isChecking || uState.isApplying || isGithubJobActive(uState.githubJob)) {
      return;
    }
    uState.errorMsg = "";
    try {
      if (typeof api().setUpdateIncludePrereleases === "function") {
        var res = await api().setUpdateIncludePrereleases(Boolean(include));
        uState.updatesInfo = res;
      } else if (uState.updatesInfo) {
        uState.updatesInfo.include_prereleases = Boolean(include);
      }
      updateUpdatesButtonState();
      renderUpdatesModalBody();
      showToast(
        Boolean(include)
          ? "Build pre-release (alpha / rc) abilitate negli aggiornamenti."
          : "Build pre-release (alpha / rc) disattivate: solo release stabili."
      );
    } catch (err) {
      uState.errorMsg = getErrorMessage(err);
      renderUpdatesModalBody();
      showToast(uState.errorMsg);
    }
  }

  async function handleCheckGithubUpdates() {
    var uState = state.updateState;
    if (uState.isChecking || uState.isApplying) {
      return;
    }
    uState.isChecking = true;
    uState.errorMsg = "";
    renderUpdatesModalBody();

    try {
      var res = await api().checkGithubUpdates();
      uState.updatesInfo = res;
      uState.isChecking = false;
      updateUpdatesButtonState();
      renderUpdatesModalBody();
      if (res && (res.update_available || res.status === "update_available")) {
        showToast("Nuova versione disponibile: v" + stripVersionPrefix(res.latest_version || ""));
      } else if (res && res.status === "up_to_date") {
        showToast("AI Chara-Play è già aggiornato.");
      } else if (res && res.status === "private_or_unavailable") {
        showToast("Repository privata o non raggiungibile: puoi aggiornare da file .zip locale.");
      }
    } catch (err) {
      uState.isChecking = false;
      uState.errorMsg = getErrorMessage(err);
      renderUpdatesModalBody();
      showToast(uState.errorMsg);
    }
  }

  async function handleDownloadGithubUpdate(tag) {
    var uState = state.updateState;
    if (uState.isApplying || isGithubJobActive(uState.githubJob)) {
      return;
    }
    uState.errorMsg = "";
    uState.githubJob = {
      job_id: null,
      tag: tag || null,
      status: "downloading",
      percent: 0,
      downloaded_mb: 0,
      total_mb: 0,
      speed_mb_s: 0,
      eta_seconds: null,
      message: "Avvio download da GitHub Releases…"
    };
    updateUpdatesButtonState();
    renderUpdatesModalBody();

    try {
      var res = await api().downloadGithubUpdate(tag || null);
      if (res && typeof res === "object") {
        var existing = uState.githubJob || {};
        var alreadyProgressed = existing.status === "ready" ||
          existing.status === "verifying" ||
          Number(existing.percent || 0) > 0;
        uState.githubJob = Object.assign({}, res, existing, {
          job_id: res.job_id || existing.job_id || null,
          tag: res.tag || existing.tag || null,
          version: res.version || existing.version || "",
          status: alreadyProgressed ? existing.status : (res.status || existing.status || "downloading")
        });
      }
      updateUpdatesButtonState();
      renderUpdatesModalBody();
    } catch (err) {
      uState.githubJob = null;
      uState.errorMsg = getErrorMessage(err);
      updateUpdatesButtonState();
      renderUpdatesModalBody();
      showToast(uState.errorMsg);
    }
  }

  async function handleCancelGithubUpdate(jobId) {
    var uState = state.updateState;
    var activeJobId = jobId || (uState.githubJob && uState.githubJob.job_id);
    uState.githubJob = null;
    updateUpdatesButtonState();
    renderUpdatesModalBody();
    if (activeJobId && typeof api().cancelGithubUpdate === "function") {
      try {
        await api().cancelGithubUpdate(activeJobId);
      } catch (_err) {
        // Ignora errori secondari in annullamento
      }
    }
    showToast("Scaricamento aggiornamento annullato.");
  }

  function handleApplyGithubUpdate(jobId) {
    var uState = state.updateState;
    if (uState.isApplying || !jobId) {
      return;
    }
    var targetVer = stripVersionPrefix((uState.githubJob && uState.githubJob.version) || "nuova");
    openConfirmModal(
      "Installa e riavvia",
      "Vuoi installare AI Chara-Play v" + targetVer + " e riavviare il programma adesso? Le cartelle protette data/, models/ e runtime/ resteranno intatte.",
      "Installa e riavvia",
      async function () {
        uState.isApplying = true;
        uState.applyingMessage = "Installazione di AI Chara-Play v" + targetVer + " in corso… il programma si riavvierà tra pochi secondi.";
        uState.errorMsg = "";
        renderUpdatesModalBody();
        try {
          var res = await api().applyGithubUpdate(jobId, true);
          uState.applyingMessage = (res && res.message) || uState.applyingMessage;
          if (!api().isTauriRuntime()) {
            uState.isApplying = false;
          }
          renderUpdatesModalBody();
          showToast(uState.applyingMessage);
        } catch (err) {
          uState.isApplying = false;
          uState.applyingMessage = "";
          uState.errorMsg = getErrorMessage(err);
          renderUpdatesModalBody();
          showToast(uState.errorMsg);
        }
      }
    );
  }

  async function handleBrowseUpdateZip() {
    var uState = state.updateState;
    if (uState.isApplying) {
      return;
    }
    uState.errorMsg = "";
    try {
      var picked = await api().browseUpdateZip();
      var chosenPath = null;
      if (picked && typeof picked === "object" && !picked.cancelled && typeof picked.file_path === "string" && picked.file_path.trim()) {
        chosenPath = picked.file_path.trim();
      } else if (typeof picked === "string" && picked.trim()) {
        chosenPath = picked.trim();
      }
      if (chosenPath) {
        uState.localZipPath = chosenPath;
        await handleInspectLocalUpdateZip(chosenPath);
      } else if (!api().isTauriRuntime()) {
        showToast("Selettore file nativo disponibile in AI-Chara-Play.exe (puoi scrivere il percorso .zip nel campo dedicato).");
      }
    } catch (err) {
      uState.errorMsg = getErrorMessage(err);
      renderUpdatesModalBody();
      showToast(uState.errorMsg);
    }
  }

  async function handleInspectLocalUpdateZip(pathOverride) {
    var uState = state.updateState;
    if (uState.isApplying || uState.isInspectingZip) {
      return;
    }
    var targetPath = String(pathOverride !== undefined ? pathOverride : (uState.localZipPath || "")).trim();
    if (!targetPath) {
      showToast("Seleziona o inserisci il percorso di un file .zip.");
      return;
    }
    uState.localZipPath = targetPath;
    uState.isInspectingZip = true;
    uState.errorMsg = "";
    renderUpdatesModalBody();

    try {
      var summary = await api().inspectLocalUpdateZip(targetPath);
      uState.localInspection = summary;
      uState.isInspectingZip = false;
      renderUpdatesModalBody();
      showToast("Pacchetto .zip analizzato: v" + stripVersionPrefix((summary && summary.version) || ""));
    } catch (err) {
      uState.localInspection = null;
      uState.isInspectingZip = false;
      uState.errorMsg = getErrorMessage(err);
      renderUpdatesModalBody();
      showToast(uState.errorMsg);
    }
  }

  function handleApplyLocalUpdateZip() {
    var uState = state.updateState;
    var loc = uState.localInspection;
    var targetPath = (loc && loc.file_path) || uState.localZipPath;
    if (uState.isApplying || !targetPath) {
      return;
    }
    var targetVer = stripVersionPrefix((loc && loc.version) || "selezionata");
    var fileName = (loc && loc.file_name) || targetPath.split(/[\\/]/).pop() || "pacchetto.zip";

    openConfirmModal(
      "Installa da ZIP e riavvia",
      "Vuoi installare AI Chara-Play v" + targetVer + " dal file «" + fileName + "» e riavviare adesso? Le cartelle protette data/, models/ e runtime/ resteranno intatte.",
      "Installa da ZIP e riavvia",
      async function () {
        uState.isApplying = true;
        uState.applyingMessage = "Installazione da pacchetto «" + fileName + "» in corso… il programma si riavvierà tra pochi secondi.";
        uState.errorMsg = "";
        renderUpdatesModalBody();
        try {
          var res = await api().applyLocalUpdateZip(targetPath, true);
          uState.applyingMessage = (res && res.message) || uState.applyingMessage;
          if (!api().isTauriRuntime()) {
            uState.isApplying = false;
          }
          renderUpdatesModalBody();
          showToast(uState.applyingMessage);
        } catch (err) {
          uState.isApplying = false;
          uState.applyingMessage = "";
          uState.errorMsg = getErrorMessage(err);
          renderUpdatesModalBody();
          showToast(uState.errorMsg);
        }
      }
    );
  }

  function buildGithubProgressBlock(job, isApplying) {
    if (!job) {
      return null;
    }
    if (isGithubJobActive(job)) {
      var rawPct = job.percent != null ? job.percent : (job.progress_percent != null ? job.progress_percent : 0);
      var pct = clampInt(rawPct, 0, 100, 0);
      var dlMb = job.downloaded_mb != null
        ? Number(job.downloaded_mb)
        : (job.downloaded_bytes ? Math.round(job.downloaded_bytes / (1024 * 1024)) : 0);
      var totMb = job.total_mb != null
        ? Number(job.total_mb)
        : (job.total_bytes ? Math.round(job.total_bytes / (1024 * 1024)) : 0);
      var speed = job.speed_mb_s ? (" · " + Number(job.speed_mb_s).toFixed(1) + " MB/s") : "";
      var sizeText = totMb > 0
        ? (dlMb + " / " + totMb + " MB")
        : (dlMb > 0 ? dlMb + " MB" : (job.message || "Scaricamento in corso…"));
      var etaSec = computeEtaSeconds(job);

      var progEl = doc.createElement("progress");
      progEl.className = "progress-bar";
      progEl.max = 100;
      progEl.value = pct;

      return el("div", { className: "update-detail-box" }, [
        el("div", { className: "progress-wrap" }, [
          el("div", { className: "progress-meta" }, [
            el("span", { text: sizeText + speed }),
            el("span", { text: pct + "%" })
          ]),
          progEl,
          el("div", { className: "progress-meta" }, [
            el("span", { text: formatEtaHoursMinutes(etaSec) }),
            job.status === "verifying" ? el("span", { text: "Verifica SHA-256…" }) : null
          ])
        ]),
        el("div", { className: "row-wrap" }, [
          el("button", {
            type: "button",
            className: "btn btn-xs btn-danger",
            disabled: Boolean(isApplying),
            text: "Annulla",
            onClick: function () { handleCancelGithubUpdate(job.job_id); }
          })
        ])
      ]);
    }

    if (job.status === "ready") {
      var sha = (job.inspection && job.inspection.sha256) || job.sha256 || job.checksum_sha256 || "";
      var verText = job.version ? ("v" + stripVersionPrefix(job.version)) : "";
      return el("div", { className: "update-detail-box update-detail-box-ok" }, [
        el("div", { className: "row-between" }, [
          el("strong", { text: "Pacchetto pronto" + (verText ? " (" + verText + ")" : "") }),
          el("span", { className: "pill pill-sm pill-ok", text: "✓ SHA-256 verificato" })
        ]),
        sha ? el("div", { className: "update-sha-row" }, [
          el("span", { text: "SHA-256:" }),
          el("code", { className: "text-mono-sm", text: sha })
        ]) : null,
        el("div", { className: "row-wrap" }, [
          el("button", {
            type: "button",
            id: "btnApplyGithubUpdate",
            className: "btn btn-sm btn-primary",
            disabled: Boolean(isApplying),
            text: "Installa e riavvia",
            onClick: function () { handleApplyGithubUpdate(job.job_id); }
          }),
          el("button", {
            type: "button",
            className: "btn btn-sm btn-ghost",
            disabled: Boolean(isApplying),
            text: "Annulla",
            onClick: function () { handleCancelGithubUpdate(job.job_id); }
          })
        ])
      ]);
    }

    return null;
  }

  function renderUpdatesModalBody() {
    var body = byId("modalUpdatesBody");
    if (!body) {
      return;
    }
    clearNode(body);

    var uState = state.updateState;
    var currentVer = stripVersionPrefix((state.appInfo && state.appInfo.version) || "2.3.0-alpha.7");
    var upd = uState.updatesInfo || {
      app_name: "AI Chara-Play",
      current_version: currentVer,
      github_repo: "Blackstar90210/AI-Chara-Play",
      status: "never_checked",
      checked_at: null,
      message: "Premi «Controlla su GitHub» per verificare online, oppure scegli un pacchetto .zip locale.",
      update_available: false,
      latest_version: currentVer,
      latest_release: null,
      remote_releases: [],
      protected_dirs: ["data", "models", "runtime"],
      local_history: []
    };

    var installedVer = stripVersionPrefix(upd.current_version || currentVer);
    var statusMeta = getUpdateStatusMeta(upd, uState.isChecking);
    var protectedDirs = Array.isArray(upd.protected_dirs) && upd.protected_dirs.length
      ? upd.protected_dirs
      : ["data", "models", "runtime"];
    var protectedLabel = protectedDirs.map(function (d) {
      return String(d).replace(/\/+$/, "") + "/";
    }).join(", ");

    // Banner applicazione in corso
    if (uState.isApplying) {
      body.appendChild(el("section", { className: "panel-card panel-card-explicit" }, [
        el("div", { className: "panel-heading" }, [
          el("h3", { className: "panel-title", text: "Applicazione aggiornamento in corso…" }),
          el("span", { className: "pill pill-sm pill-accent", text: "Riavvio automatico" })
        ]),
        el("p", {
          className: "help-note",
          text: uState.applyingMessage || "Sostituzione file in corso senza toccare data/, models/ e runtime/…"
        })
      ]));
    }

    // 1. Stato attuale & Controllo Online (GitHub Releases)
    var includePreChk = el("input", {
      type: "checkbox",
      id: "chkUpdateIncludePrereleases",
      checked: upd.include_prereleases !== undefined ? Boolean(upd.include_prereleases) : (installedVer.indexOf("-") !== -1),
      disabled: Boolean(uState.isChecking || uState.isApplying || isGithubJobActive(uState.githubJob)),
      onChange: function (ev) {
        handleToggleIncludePrereleases(Boolean(ev.currentTarget.checked));
      }
    });
    var includePreEnabled = includePreChk.checked;

    var onlineChildren = [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "1. Stato attuale & Controllo Online (GitHub Releases)" }),
        el("span", { className: statusMeta.pillClass, text: statusMeta.label })
      ]),
      el("div", { className: "update-meta-strip" }, [
        el("span", { text: "Versione installata: v" + installedVer }),
        el("span", { text: "Repository: " + (upd.github_repo || "Blackstar90210/AI-Chara-Play") }),
        el("span", { text: "Ultimo controllo: " + formatUpdateDate(upd.checked_at) })
      ]),
      el("label", { className: "checkbox-row mt-sm" }, [
        includePreChk,
        doc.createTextNode("Consenti download build pre-release (alpha / rc)")
      ]),
      el("p", {
        className: "help-note",
        text: includePreEnabled
          ? "Le versioni in anteprima (alpha / rc) possono essere mostrate e scaricate."
          : "Download pre-release disattivato: verranno mostrate e scaricate solo le versioni stabili ufficiali."
      }),
      el("div", { className: "update-protected-box" }, [
        el("span", { text: "Cartelle protette: " + protectedLabel }),
        el("span", { className: "pill pill-sm pill-ok", text: "Dati e modelli al sicuro" })
      ]),
      upd.message ? el("p", { className: "help-note", text: upd.message }) : null
    ];

    var isPrivateOrOffline = upd.status === "private_or_unavailable" ||
      upd.status === "network_error" ||
      upd.status === "offline" ||
      upd.status === "unavailable";
    if (isPrivateOrOffline) {
      onlineChildren.push(el("p", {
        className: "update-info-note",
        text: "La repository GitHub è privata o non raggiungibile al momento. Puoi aggiornare AI Chara-Play anche completamente offline usando la sezione «Aggiornamento Offline da pacchetto .zip» qui sotto."
      }));
    }

    var remoteReleases = Array.isArray(upd.remote_releases) && upd.remote_releases.length
      ? upd.remote_releases
      : (Array.isArray(upd.releases) ? upd.releases : []);
    var latestRel = upd.latest_release || (remoteReleases.length > 0 ? remoteReleases[0] : null);
    var ghJob = uState.githubJob;

    if ((upd.update_available || upd.status === "update_available") && latestRel) {
      var relVer = stripVersionPrefix(latestRel.version || upd.latest_version || "");
      var relSize = latestRel.download_size_mb || latestRel.size_mb;
      var relBoxChildren = [
        el("div", { className: "row-between" }, [
          el("strong", { text: latestRel.name || ("Versione v" + relVer) }),
          latestRel.published_at ? el("span", { className: "help-note", text: latestRel.published_at }) : null
        ]),
        latestRel.notes ? el("p", { className: "help-note", text: String(latestRel.notes).slice(0, 260) }) : null
      ];

      if (!ghJob || (!isGithubJobActive(ghJob) && ghJob.status !== "ready")) {
        relBoxChildren.push(el("div", { className: "row-wrap" }, [
          el("button", {
            type: "button",
            id: "btnStartGithubDownload",
            className: "btn btn-sm btn-primary",
            disabled: Boolean(uState.isApplying),
            text: "Scarica e verifica (SHA-256)" + (relSize ? " (" + relSize + " MB)" : ""),
            onClick: function () { handleDownloadGithubUpdate(latestRel.tag || (relVer ? "v" + relVer : null)); }
          })
        ]));
      }
      onlineChildren.push(el("div", { className: "update-detail-box update-detail-box-ok" }, relBoxChildren));
    } else if (includePreEnabled && remoteReleases.length > 0 && (!ghJob || (!isGithubJobActive(ghJob) && ghJob.status !== "ready"))) {
      var newerPreview = remoteReleases.find(function (r) {
        if (!r || !r.download_url) { return false; }
        var rv = stripVersionPrefix(r.version || r.tag || "");
        return rv && compareVersions(rv, installedVer) === 1;
      });
      if (newerPreview) {
        var prevVer = stripVersionPrefix(newerPreview.version || newerPreview.tag || "");
        var prevSize = newerPreview.download_size_mb || newerPreview.size_mb;
        onlineChildren.push(el("div", { className: "update-detail-box" }, [
          el("div", { className: "row-between" }, [
            el("strong", { text: "Versione di anteprima disponibile: v" + prevVer }),
            newerPreview.published_at ? el("span", { className: "help-note", text: newerPreview.published_at }) : null
          ]),
          el("div", { className: "row-wrap" }, [
            el("button", {
              type: "button",
              className: "btn btn-sm btn-soft",
              disabled: Boolean(uState.isApplying),
              text: "Scarica e verifica (SHA-256)" + (prevSize ? " (" + prevSize + " MB)" : ""),
              onClick: function () { handleDownloadGithubUpdate(newerPreview.tag || ("v" + prevVer)); }
            })
          ])
        ]));
      }
    }

    var ghProgressNode = buildGithubProgressBlock(ghJob, uState.isApplying);
    if (ghProgressNode) {
      onlineChildren.push(ghProgressNode);
    }

    if (uState.errorMsg) {
      onlineChildren.push(el("p", { className: "update-error-note", text: uState.errorMsg }));
    }

    var onlineCardClass = "panel-card" +
      ((upd.update_available || (ghJob && ghJob.status === "ready")) ? " panel-card-ok" : "");
    body.appendChild(el("section", { className: onlineCardClass }, onlineChildren));

    // 2. Aggiornamento Offline da pacchetto .zip
    var zipInput = el("input", {
      type: "text",
      id: "localUpdateZipPath",
      className: "input",
      value: uState.localZipPath || "",
      placeholder: "C:\\Download\\AI-Chara-Play-v2.0.0-alpha.6-win64-portable.zip",
      disabled: Boolean(uState.isApplying)
    });
    zipInput.addEventListener("input", function (ev) {
      uState.localZipPath = ev.currentTarget.value;
    });

    var offlineChildren = [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "2. Aggiornamento Offline da pacchetto .zip" }),
        el("span", { className: "pill pill-sm", text: "100% Offline" })
      ]),
      el("p", {
        className: "help-note",
        text: "Hai già scaricato un archivio .zip di AI Chara-Play sul PC? Selezionalo qui per controllarne integrità, versione e file prima di installare. Le cartelle data/, models/ e runtime/ restano intatte."
      }),
      el("div", { className: "field" }, [
        el("label", { htmlFor: "localUpdateZipPath", text: "Percorso pacchetto .zip locale" }),
        el("div", { className: "import-path-row" }, [
          zipInput,
          el("button", {
            type: "button",
            id: "btnBrowseUpdateZipCard",
            className: "btn btn-sm",
            disabled: Boolean(uState.isApplying || uState.isInspectingZip),
            text: "Scegli file .zip dal PC…",
            onClick: handleBrowseUpdateZip
          }),
          el("button", {
            type: "button",
            id: "btnInspectUpdateZip",
            className: "btn btn-sm btn-soft",
            disabled: Boolean(uState.isApplying || uState.isInspectingZip),
            text: uState.isInspectingZip ? "Analisi…" : "Analizza pacchetto",
            onClick: function () { handleInspectLocalUpdateZip(); }
          })
        ])
      ])
    ];

    var loc = uState.localInspection;
    if (loc) {
      var locVer = stripVersionPrefix(loc.version || "");
      var cmp = loc.comparison === "newer"
        ? 1
        : (loc.comparison === "same"
          ? 0
          : (loc.comparison === "older" ? -1 : compareVersions(locVer, installedVer)));
      var cmpPillClass = cmp === 1 ? "pill pill-sm pill-ok" : "pill pill-sm pill-warn";
      var cmpLabel = cmp === 1
        ? "Versione più recente"
        : (cmp === 0 ? "Stessa versione installata" : (cmp === -1 ? "Versione precedente" : "Versione rilevata"));
      var autoWarning = "";
      if (loc.warning) {
        autoWarning = loc.warning;
      } else if (cmp === 0) {
        autoWarning = "Attenzione: questo pacchetto contiene la stessa versione già installata (v" + locVer + ").";
      } else if (cmp === -1) {
        autoWarning = "Attenzione: questo pacchetto (v" + locVer + ") è precedente alla versione installata (v" + installedVer + ").";
      }

      var locSha = loc.sha256 || loc.checksum_sha256 || "";
      var locFiles = Array.isArray(loc.will_update)
        ? loc.will_update
        : (Array.isArray(loc.files)
          ? loc.files
          : (Array.isArray(loc.files_to_update)
            ? loc.files_to_update
            : (Array.isArray(loc.entries) ? loc.entries : [])));
      var locFilesCount = loc.file_count != null ? loc.file_count : locFiles.length;

      var inspectionChildren = [
        el("div", { className: "row-between" }, [
          el("strong", { text: loc.file_name || "Pacchetto .zip" }),
          el("div", { className: "row-wrap" }, [
            locVer ? el("span", { className: "pill pill-sm pill-accent", text: "v" + locVer }) : null,
            el("span", { className: cmpPillClass, text: cmpLabel }),
            loc.size_mb != null ? el("span", { className: "pill pill-sm", text: loc.size_mb + " MB" }) : null
          ])
        ]),
        locSha ? el("div", { className: "update-sha-row" }, [
          el("span", { text: "SHA-256:" }),
          el("code", { className: "text-mono-sm", text: locSha })
        ]) : null,
        el("p", {
          className: "help-note",
          text: "File che verranno aggiornati: " + locFilesCount + " · Cartelle protette: " + protectedLabel
        })
      ];

      if (locFiles.length > 0) {
        inspectionChildren.push(el("ul", { className: "update-files-list" },
          locFiles.slice(0, 40).map(function (f) {
            return el("li", { text: String(f) });
          })
        ));
      }

      if (autoWarning) {
        inspectionChildren.push(el("p", { className: "update-warning-note", text: autoWarning }));
      }

      inspectionChildren.push(el("div", { className: "row-wrap" }, [
        el("button", {
          type: "button",
          id: "btnApplyLocalUpdateZip",
          className: "btn btn-sm btn-primary",
          disabled: Boolean(uState.isApplying),
          text: "Installa da ZIP e riavvia",
          onClick: handleApplyLocalUpdateZip
        }),
        el("button", {
          type: "button",
          className: "btn btn-sm btn-ghost",
          disabled: Boolean(uState.isApplying),
          text: "Pulisci selezione",
          onClick: function () {
            uState.localInspection = null;
            uState.errorMsg = "";
            renderUpdatesModalBody();
          }
        })
      ]));

      offlineChildren.push(el("div", {
        className: "update-detail-box" + (cmp === 1 ? " update-detail-box-ok" : "")
      }, inspectionChildren));
    }

    body.appendChild(el("section", { className: "panel-card" }, offlineChildren));

    // 3. Cronologia Versioni
    var historyItems = (Array.isArray(upd.changelog) && upd.changelog.length)
      ? upd.changelog
      : (Array.isArray(upd.local_history) && upd.local_history.length
        ? upd.local_history
        : (Array.isArray(upd.changelog_entries) && upd.changelog_entries.length
          ? upd.changelog_entries
          : remoteReleases));
    var historySource = (Array.isArray(remoteReleases) && remoteReleases.length && historyItems === remoteReleases)
      ? "GitHub Releases"
      : "CHANGELOG.md locale";

    var historyList = el("div", { className: "list-stack" });
    if (!historyItems || historyItems.length === 0) {
      historyList.appendChild(el("p", {
        className: "help-note",
        text: "Nessuna voce di cronologia disponibile al momento."
      }));
    } else {
      historyItems.forEach(function (entry) {
        if (typeof entry === "string") {
          historyList.appendChild(el("div", { className: "list-item" }, [
            el("p", { className: "help-note", text: entry })
          ]));
          return;
        }
        var relV = stripVersionPrefix(entry.version || "");
        var isCurrent = relV && relV === installedVer;
        var titleRow = el("div", { className: "list-item-row" }, [
          el("div", { className: "row-wrap" }, [
            el("span", { className: "list-item-title", text: entry.name || ("v" + relV) }),
            isCurrent ? el("span", { className: "pill pill-sm pill-accent", text: "Installata" }) : null
          ]),
          el("span", { className: "help-note", text: entry.published_at || entry.date || "" })
        ]);
        var itemChildren = [titleRow];
        if (Array.isArray(entry.highlights) && entry.highlights.length > 0) {
          itemChildren.push(el("ul", { className: "update-changelog-highlights" },
            entry.highlights.map(function (h) { return el("li", { text: String(h) }); })
          ));
        } else if (entry.notes || entry.summary) {
          itemChildren.push(el("p", {
            className: "help-note",
            text: String(entry.notes || entry.summary).slice(0, 300)
          }));
        }
        historyList.appendChild(el("div", { className: "list-item" }, itemChildren));
      });
    }

    body.appendChild(el("section", { className: "panel-card" }, [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "3. Cronologia Versioni" }),
        el("span", { className: "pill pill-sm", text: historySource })
      ]),
      historyList
    ]));

    // Aggiorna bottoni footer modale
    var btnCheck = byId("btnCheckUpdatesNow");
    if (btnCheck) {
      btnCheck.disabled = Boolean(uState.isChecking || uState.isApplying);
      btnCheck.textContent = uState.isChecking ? "Controllo in corso…" : "Controlla su GitHub";
    }
    var btnPickFooter = byId("btnPickLocalUpdateZip");
    if (btnPickFooter) {
      btnPickFooter.disabled = Boolean(uState.isApplying || uState.isInspectingZip);
    }
  }

  /* ========================================================================
     Fase 5 — Finestra Collega Smartphone Android (QR + PIN + Porta Auto/Manuale)
     ======================================================================== */
  function updateLanTopbarButton() {
    var lan = state.lanStatus;
    var dot = byId("lanBtnDot");
    var label = byId("lanBtnLabel");
    var btn = byId("btnOpenLan");
    var enabled = Boolean(lan && lan.enabled && lan.running);
    var sessions = lan && Number(lan.active_sessions || 0);

    if (dot) {
      dot.className = enabled ? "dot dot-ok" : "dot";
    }
    if (label) {
      if (enabled && sessions > 0) {
        label.textContent = "Smartphone (" + sessions + ")";
      } else if (enabled) {
        label.textContent = "Smartphone ON";
      } else {
        label.textContent = "Smartphone";
      }
    }
    if (btn) {
      var pairedText = sessions === 1 ? "1 abbinato" : sessions + " abbinati";
      btn.title = enabled
        ? "Wi-Fi locale attivo su porta " + lan.active_port + " (" + pairedText + ")"
        : "Collega Smartphone Android 15+ sulla rete Wi-Fi locale (QR + PIN)";
    }
  }

  async function refreshLanStatus() {
    if (!api() || typeof api().getLanStatus !== "function") {
      return null;
    }
    var status = await api().getLanStatus();
    state.lanStatus = status;
    if (status && status.manual_port) {
      state.lanManualPortDraft = String(status.manual_port);
    }
    updateLanTopbarButton();
    if (isModalOpen("modalLan")) {
      renderLanModalBody();
    }
    return status;
  }

  async function openLanModal() {
    state.lanErrorMsg = "";
    openModal("modalLan");
    try {
      await refreshLanStatus();
    } catch (err) {
      state.lanErrorMsg = getErrorMessage(err);
      renderLanModalBody();
    }
  }

  async function handleToggleLanEnabled(nextEnabled) {
    if (!api() || state.lanBusy) {
      return;
    }
    state.lanBusy = true;
    state.lanErrorMsg = "";
    renderLanModalBody();
    try {
      state.lanStatus = await api().setLanEnabled(Boolean(nextEnabled));
      updateLanTopbarButton();
      showToast(nextEnabled
        ? "Collegamento Wi-Fi locale attivato su porta " + state.lanStatus.active_port + "."
        : "Collegamento Wi-Fi locale spento (gli smartphone abbinati restano salvati).");
    } catch (err) {
      state.lanErrorMsg = getErrorMessage(err);
      showToast(state.lanErrorMsg);
    } finally {
      state.lanBusy = false;
      renderLanModalBody();
    }
  }

  async function handleToggleLanAutoStart(nextAutoStart) {
    if (!api() || state.lanBusy || typeof api().setLanAutoStart !== "function") {
      return;
    }
    state.lanBusy = true;
    state.lanErrorMsg = "";
    renderLanModalBody();
    try {
      state.lanStatus = await api().setLanAutoStart(Boolean(nextAutoStart));
      updateLanTopbarButton();
      showToast(nextAutoStart
        ? "Il collegamento Wi-Fi si attiverà automaticamente all'apertura del PC."
        : "Avvio automatico del collegamento Wi-Fi disattivato.");
    } catch (err) {
      state.lanErrorMsg = getErrorMessage(err);
      showToast(state.lanErrorMsg);
    } finally {
      state.lanBusy = false;
      renderLanModalBody();
    }
  }

  async function handleSetLanPortMode(mode, manualPortVal) {
    if (!api() || state.lanBusy) {
      return;
    }
    var parsedPort = null;
    if (mode === "manual") {
      var raw = String(manualPortVal != null ? manualPortVal : state.lanManualPortDraft || "").trim();
      var num = parseInt(raw, 10);
      if (isNaN(num) || num < 1024 || num > 65535) {
        state.lanErrorMsg = "Inserisci una porta valida compresa tra 1024 e 65535 (es. 8780).";
        renderLanModalBody();
        return;
      }
      parsedPort = num;
      state.lanManualPortDraft = String(num);
    }

    state.lanBusy = true;
    state.lanErrorMsg = "";
    renderLanModalBody();
    try {
      state.lanStatus = await api().setLanPortConfig(mode, parsedPort);
      updateLanTopbarButton();
      showToast(mode === "auto"
        ? "Impostata Porta Automatica."
        : "Impostata Porta Manuale: " + state.lanStatus.manual_port + ".");
    } catch (err) {
      state.lanErrorMsg = getErrorMessage(err);
      showToast(state.lanErrorMsg);
    } finally {
      state.lanBusy = false;
      renderLanModalBody();
    }
  }

  async function handleRegenerateLanPin(customPin) {
    if (!api() || state.lanBusy) {
      return;
    }
    state.lanBusy = true;
    state.lanErrorMsg = "";
    renderLanModalBody();
    try {
      state.lanStatus = await api().regenerateLanPin(customPin || null);
      if (customPin) {
        state.lanCustomPinDraft = "";
      }
      updateLanTopbarButton();
      showToast("PIN aggiornato per nuovi abbinamenti (gli smartphone già abbinati restano collegati).");
    } catch (err) {
      state.lanErrorMsg = getErrorMessage(err);
      showToast(state.lanErrorMsg);
    } finally {
      state.lanBusy = false;
      renderLanModalBody();
    }
  }

  function renderLanModalBody() {
    var body = byId("modalLanBody");
    if (!body) {
      return;
    }
    clearNode(body);

    var lan = state.lanStatus;
    if (!lan) {
      body.appendChild(el("p", { className: "help-note", text: "Caricamento stato rete locale…" }));
      return;
    }

    var isOn = Boolean(lan.enabled && lan.running);
    var pairedCount = Number(lan.active_sessions || 0);
    var pairedLabel = pairedCount === 1 ? "1 smartphone abbinato" : pairedCount + " smartphone abbinati";
    var savedLabel = pairedCount === 1 ? "1 smartphone salvato" : pairedCount + " smartphone salvati";
    setText(
      "lanFooterSummary",
      isOn
        ? "Attivo su " + lan.lan_url + " · " + pairedLabel
        : "Collegamento Wi-Fi spento · " + savedLabel
    );

    if (state.lanErrorMsg || lan.last_error) {
      body.appendChild(el("div", { className: "update-detail-box update-detail-box-warn" }, [
        el("p", { className: "help-note", text: state.lanErrorMsg || lan.last_error })
      ]));
    }

    // 1. Interruttore principale ON / OFF
    body.appendChild(el("section", {
      className: "lan-hero-card" + (isOn ? " lan-hero-active" : "")
    }, [
      el("div", { className: "col-grow stack-sm" }, [
        el("div", { className: "row-wrap" }, [
          el("span", { className: "list-item-title", text: isOn ? "Collegamento Wi-Fi ATTIVO" : "Collegamento Wi-Fi SPENTO" }),
          el("span", {
            className: "pill pill-sm " + (isOn ? "pill-ok" : ""),
            text: isOn ? "Porta " + lan.active_port : "Sicuro offline"
          })
        ]),
        el("p", {
          className: "help-note",
          text: isOn
            ? "Solo l'app companion Android (Android 15+) sulla tua rete Wi-Fi privata può collegarsi. Gli smartphone abbinati restano salvati anche dopo il riavvio."
            : "Nessuna porta di rete aperta al momento. Gli smartphone già abbinati restano salvati e si ricollegheranno appena riattivi il collegamento."
        })
      ]),
      el("button", {
        id: "btnToggleLanServer",
        type: "button",
        className: isOn ? "btn btn-danger" : "btn btn-primary",
        disabled: state.lanBusy,
        text: isOn ? "Spegni collegamento" : "Attiva collegamento",
        onClick: function () {
          handleToggleLanEnabled(!isOn);
        }
      })
    ]));

    // 1b. Avvio automatico collegamento Wi-Fi all'apertura del PC
    var autoStartSwitch = el("input", {
      type: "checkbox",
      id: "switchLanAutoStart",
      disabled: state.lanBusy
    });
    autoStartSwitch.checked = Boolean(lan.auto_start);
    autoStartSwitch.addEventListener("change", function () {
      handleToggleLanAutoStart(autoStartSwitch.checked);
    });
    body.appendChild(el("section", { className: "panel-card" }, [
      el("div", { className: "switch-row" }, [
        el("div", { className: "switch-meta" }, [
          el("label", {
            htmlFor: "switchLanAutoStart",
            className: "switch-label",
            text: "Avvia collegamento Wi-Fi all'apertura del PC"
          }),
          el("span", {
            className: "switch-state-text",
            text: lan.auto_start
              ? "Attivo — all'avvio di AI Chara-Play il telefono si ricollega da solo sulla Wi-Fi di casa"
              : "Spento — accendi il collegamento manualmente quando vuoi usare lo smartphone"
          })
        ]),
        el("label", { className: "switch switch-compact" }, [
          autoStartSwitch,
          el("span", { className: "switch-track" })
        ])
      ])
    ]));

    // 2. Scelta Porta Automatica / Porta Manuale + Scheda di rete
    var isManualPort = lan.port_mode === "manual";
    var portChildren = [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Porta di rete Wi-Fi locale" }),
        el("span", {
          className: "pill pill-sm",
          text: isManualPort ? "Manuale: " + lan.manual_port : "Automatica (" + lan.active_port + ")"
        })
      ]),
      el("div", { className: "lan-port-toggle-group" }, [
        el("button", {
          id: "btnLanPortAuto",
          type: "button",
          className: "lan-port-btn" + (!isManualPort ? " active" : ""),
          disabled: state.lanBusy,
          text: "Porta Automatica",
          onClick: function () {
            handleSetLanPortMode("auto", null);
          }
        }),
        el("button", {
          id: "btnLanPortManual",
          type: "button",
          className: "lan-port-btn" + (isManualPort ? " active" : ""),
          disabled: state.lanBusy,
          text: "Porta Manuale",
          onClick: function () {
            if (!isManualPort) {
              handleSetLanPortMode("manual", state.lanManualPortDraft || lan.manual_port || 8780);
            }
          }
        })
      ])
    ];

    if (isManualPort) {
      var portInput = el("input", {
        id: "inputLanManualPort",
        type: "number",
        className: "input col-grow",
        value: state.lanManualPortDraft || String(lan.manual_port || 8780),
        placeholder: "8780",
        attrs: { min: "1024", max: "65535" }
      });
      portInput.addEventListener("input", function (ev) {
        state.lanManualPortDraft = ev.target.value;
      });
      portChildren.push(el("div", { className: "row-inline mt-sm" }, [
        portInput,
        el("button", {
          id: "btnApplyLanManualPort",
          type: "button",
          className: "btn btn-soft",
          disabled: state.lanBusy,
          text: "Applica porta",
          onClick: function () {
            handleSetLanPortMode("manual", state.lanManualPortDraft);
          }
        })
      ]));
    } else {
      portChildren.push(el("p", {
        className: "help-note",
        text: "In modalità automatica AI Chara-Play sceglie la porta 8780 (o la prima porta libera disponibile se occupata)."
      }));
    }

    if (Array.isArray(lan.interfaces) && lan.interfaces.length > 0) {
      var ifaceSelect = el("select", { id: "selectLanInterface", className: "select", disabled: state.lanBusy });
      lan.interfaces.forEach(function (iface) {
        var opt = el("option", {
          value: iface.ip,
          selected: iface.ip === lan.selected_interface_ip,
          text: iface.name + " (" + iface.ip + ")" + (iface.kind === "virtual" ? " — virtuale" : "")
        });
        ifaceSelect.appendChild(opt);
      });
      ifaceSelect.addEventListener("change", async function (ev) {
        try {
          state.lanStatus = await api().setLanInterface(ev.target.value);
          renderLanModalBody();
        } catch (err) {
          showToast(getErrorMessage(err));
        }
      });
      portChildren.push(el("div", { className: "field mt-sm" }, [
        el("label", { className: "field-label", htmlFor: "selectLanInterface", text: "Scheda di rete per il QR Code" }),
        ifaceSelect
      ]));
    }

    body.appendChild(el("section", { className: "panel-card" }, portChildren));

    // 3. QR Code e PIN
    var qrImgSrc = lan.qr_svg
      ? "data:image/svg+xml;charset=utf-8," + encodeURIComponent(lan.qr_svg)
      : "";
    var customPinInput = el("input", {
      id: "inputLanCustomPin",
      type: "text",
      className: "input col-grow",
      value: state.lanCustomPinDraft,
      placeholder: "PIN fisso a 6 cifre (opzionale)",
      attrs: { maxlength: "6", inputmode: "numeric" }
    });
    customPinInput.addEventListener("input", function (ev) {
      state.lanCustomPinDraft = ev.target.value;
    });

    body.appendChild(el("section", { className: "panel-card" }, [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Abbinamento Smartphone (QR Code + PIN)" }),
        el("span", { className: "pill pill-sm", text: "Solo Android 15+" })
      ]),
      el("div", { className: "lan-grid" }, [
        el("div", { className: "lan-qr-card" }, [
          qrImgSrc
            ? el("div", { className: "lan-qr-frame" }, [
                el("img", {
                  className: "lan-qr-img",
                  attrs: { src: qrImgSrc, alt: "QR Code collegamento AI Chara-Play" }
                })
              ])
            : el("p", { className: "help-note", text: "QR non disponibile" }),
          el("p", { className: "help-note", text: "Inquadra dall'app Android (non contiene il PIN)." })
        ]),
        el("div", { className: "stack-md" }, [
          el("div", { className: "lan-pin-box" }, [
            el("div", { className: "stack-sm" }, [
              el("span", {
                className: "help-note",
                text: lan.pin_mode === "custom" ? "PIN personalizzato" : "PIN temporaneo di accesso"
              }),
              el("span", { id: "lanPinDisplay", className: "lan-pin-digits", text: lan.pin_display || "---" })
            ]),
            el("button", {
              id: "btnRegenerateLanPin",
              type: "button",
              className: "btn btn-sm",
              disabled: state.lanBusy,
              text: "Rigenera PIN",
              onClick: function () {
                handleRegenerateLanPin(null);
              }
            })
          ]),
          el("div", { className: "stack-sm" }, [
            el("span", { className: "field-label", text: "Indirizzo manuale (se non usi la fotocamera)" }),
            el("div", { className: "row-inline" }, [
              el("div", { className: "lan-url-mono col-grow", text: lan.lan_url }),
              el("button", {
                type: "button",
                className: "btn btn-sm",
                text: "Copia",
                onClick: function () {
                  if (global.navigator && global.navigator.clipboard) {
                    global.navigator.clipboard.writeText(lan.lan_url).then(function () {
                      showToast("Indirizzo copiato: " + lan.lan_url);
                    }).catch(function () {});
                  }
                }
              })
            ])
          ]),
          el("div", { className: "row-inline" }, [
            customPinInput,
            el("button", {
              type: "button",
              className: "btn btn-sm",
              disabled: state.lanBusy,
              text: "Imposta PIN",
              onClick: function () {
                handleRegenerateLanPin(state.lanCustomPinDraft);
              }
            })
          ]),
          el("p", {
            className: "help-note",
            text: "Nota Windows Firewall: alla prima attivazione consenti l'accesso esclusivamente su «Reti private» (Wi-Fi di casa)."
          })
        ])
      ])
    ]));

    // 4. Dispositivi abbinati (salvati in locale nel PC)
    var devices = Array.isArray(lan.active_devices) ? lan.active_devices : [];
    var devChildren = [
      el("div", { className: "panel-heading" }, [
        el("h3", { className: "panel-title", text: "Smartphone abbinati (" + devices.length + ")" }),
        devices.length > 0
          ? el("button", {
              type: "button",
              className: "btn btn-xs btn-danger",
              disabled: state.lanBusy,
              text: "Disconnetti tutti",
              onClick: async function () {
                if (state.lanBusy) {
                  return;
                }
                state.lanBusy = true;
                state.lanErrorMsg = "";
                renderLanModalBody();
                try {
                  state.lanStatus = await api().disconnectAllLanDevices();
                  updateLanTopbarButton();
                  showToast("Tutti gli smartphone abbinati sono stati rimossi.");
                } catch (err) {
                  state.lanErrorMsg = getErrorMessage(err);
                  showToast(state.lanErrorMsg);
                } finally {
                  state.lanBusy = false;
                  renderLanModalBody();
                }
              }
            })
          : null
      ])
    ];

    if (devices.length === 0) {
      devChildren.push(el("p", {
        className: "help-note",
        text: "Nessuno smartphone abbinato al momento. Una volta collegato con QR + PIN, verrà ricordato anche dopo la chiusura del PC."
      }));
    } else {
      var devList = el("div", { className: "list-stack" });
      devices.forEach(function (dev) {
        devList.appendChild(el("div", { className: "lan-device-row" }, [
          el("div", { className: "col-grow stack-sm" }, [
            el("span", { className: "list-item-title", text: dev.device_name || "Smartphone Android" }),
            el("span", { className: "help-note", text: "IP: " + dev.client_ip + " · Ultima attività: " + dev.last_seen_at })
          ]),
          el("button", {
            type: "button",
            className: "btn btn-xs btn-danger",
            disabled: state.lanBusy,
            text: "Disconnetti",
            onClick: async function () {
              if (state.lanBusy) {
                return;
              }
              state.lanBusy = true;
              state.lanErrorMsg = "";
              renderLanModalBody();
              try {
                state.lanStatus = await api().disconnectLanDevice(dev.id);
                updateLanTopbarButton();
                showToast("Smartphone scollegato.");
              } catch (err) {
                state.lanErrorMsg = getErrorMessage(err);
                showToast(state.lanErrorMsg);
              } finally {
                state.lanBusy = false;
                renderLanModalBody();
              }
            }
          })
        ]));
      });
      devChildren.push(devList);
    }

    body.appendChild(el("section", { className: "panel-card" }, devChildren));
  }

  /* ========================================================================
     Listener Eventi Tauri v2 (Runtime, Download Modelli, Streaming Chat)
     ======================================================================== */
  async function setupTauriEventListeners() {
    if (state.eventsBound || !api() || typeof api().onEvent !== "function") {
      return;
    }
    state.eventsBound = true;

    await api().onEvent("runtime_install_progress", function (payload) {
      if (!payload || typeof payload !== "object") {
        return;
      }
      var rtEtaSec = computeEtaSeconds(payload);
      state.runtimeInstallProgress = Object.assign({}, payload, {
        downloaded_mb: payload.downloaded_mb != null
          ? payload.downloaded_mb
          : (payload.downloaded_bytes ? Math.round(payload.downloaded_bytes / (1024 * 1024)) : 0),
        total_mb: payload.total_mb != null
          ? payload.total_mb
          : (payload.total_bytes ? Math.round(payload.total_bytes / (1024 * 1024)) : 0),
        speed_mb_s: payload.speed_mb_s || 0,
        eta_seconds: rtEtaSec
      });
      if (state.runtimeStatus) {
        if (payload.status) { state.runtimeStatus.status = payload.status; }
        if (payload.percent != null) { state.runtimeStatus.install_percent = payload.percent; }
        if (payload.step || payload.message) { state.runtimeStatus.step = payload.step || payload.message; }
        if (typeof payload.cuda_ready === "boolean") { state.runtimeStatus.cuda_ready = payload.cuda_ready; }
        if (typeof payload.cpu_ready === "boolean") { state.runtimeStatus.cpu_ready = payload.cpu_ready; }
      }
      updateModelsButtonState();
      if (isModalOpen("modalModels")) {
        renderModelsRuntimeSection();
      }
      if (payload.status === "completed" || payload.status === "error") {
        state.runtimeInstallProgress = null;
        updateModelsButtonState();
        refreshAiRuntimeAndCatalog().then(function () {
          renderAppAndMigrationInfo();
          renderRightPanel();
          renderCenterStage();
          if (isModalOpen("modalModels")) {
            renderModelsRuntimeSection();
          }
        }).catch(function () {});
        if (payload.status === "completed") {
          showToast(payload.message || "Motore AI pronto in runtime/.");
        } else {
          showToast(payload.message || payload.error || "Installazione motore non riuscita.");
        }
      }
    });

    await api().onEvent("model_download_progress", function (payload) {
      if (!payload || !payload.model_id) {
        return;
      }
      var mId = payload.model_id;
      var st = payload.status || "downloading";
      if (st === "completed" || st === "installed" || st === "cancelled" || st === "error") {
        delete state.modelDownloads[mId];
        updateModelsButtonState();
        refreshAiRuntimeAndCatalog().then(function () {
          renderAppAndMigrationInfo();
          if (isModalOpen("modalModels")) {
            renderModelsCatalogSection();
          }
          if (typeof state.visionPanelRefreshCallback === "function") {
            state.visionPanelRefreshCallback();
          }
        }).catch(function () {});
        if (st === "completed" || st === "installed") {
          showToast("Modello scaricato e pronto per essere attivato.");
        } else if (st === "error") {
          showToast(payload.message || payload.error || "Scaricamento modello non riuscito.");
        }
        return;
      }

      var dlMb = payload.downloaded_mb != null
        ? payload.downloaded_mb
        : (payload.downloaded_bytes ? Math.round(payload.downloaded_bytes / (1024 * 1024)) : 0);
      var totMb = payload.total_mb != null
        ? payload.total_mb
        : (payload.total_bytes ? Math.round(payload.total_bytes / (1024 * 1024)) : 0);
      var speedMbS = payload.speed_mb_s || 0;
      var etaSeconds = computeEtaSeconds({
        eta_seconds: payload.eta_seconds,
        downloaded_mb: dlMb,
        total_mb: totMb,
        speed_mb_s: speedMbS
      });

      state.modelDownloads[mId] = {
        job_id: payload.job_id || (state.modelDownloads[mId] && state.modelDownloads[mId].job_id) || null,
        status: "downloading",
        percent: payload.percent != null ? payload.percent : payload.progress,
        downloaded_mb: dlMb,
        total_mb: totMb,
        speed_mb_s: speedMbS,
        eta_seconds: etaSeconds
      };
      updateModelsButtonState();
      if (isModalOpen("modalModels")) {
        renderModelsCatalogSection();
      }
    });

    await api().onEvent("update_download_progress", function (payload) {
      if (!payload || typeof payload !== "object") {
        return;
      }
      var uState = state.updateState;
      var st = payload.status || "downloading";
      if (st === "cancelled") {
        uState.githubJob = null;
        updateUpdatesButtonState();
        if (isModalOpen("modalUpdates")) {
          renderUpdatesModalBody();
        }
        return;
      }
      if (st === "error") {
        uState.githubJob = null;
        uState.errorMsg = payload.message || payload.error || "Scaricamento aggiornamento non riuscito.";
        updateUpdatesButtonState();
        if (isModalOpen("modalUpdates")) {
          renderUpdatesModalBody();
        }
        showToast(uState.errorMsg);
        return;
      }

      var dlMb = payload.downloaded_mb != null
        ? payload.downloaded_mb
        : (payload.downloaded_bytes ? Math.round(payload.downloaded_bytes / (1024 * 1024)) : 0);
      var totMb = payload.total_mb != null
        ? payload.total_mb
        : (payload.total_bytes ? Math.round(payload.total_bytes / (1024 * 1024)) : 0);
      var speedMbS = payload.speed_mb_s || 0;
      var etaSeconds = computeEtaSeconds({
        eta_seconds: payload.eta_seconds,
        downloaded_mb: dlMb,
        total_mb: totMb,
        speed_mb_s: speedMbS
      });
      var pct = payload.percent != null
        ? payload.percent
        : (payload.progress_percent != null ? payload.progress_percent : payload.progress);

      uState.githubJob = Object.assign({}, uState.githubJob || {}, payload, {
        status: st,
        percent: pct,
        downloaded_mb: dlMb,
        total_mb: totMb,
        speed_mb_s: speedMbS,
        eta_seconds: etaSeconds
      });

      updateUpdatesButtonState();
      if (isModalOpen("modalUpdates")) {
        renderUpdatesModalBody();
      }
      if (st === "ready") {
        showToast(payload.message || "Aggiornamento scaricato e verificato (SHA-256).");
      }
    });

    await api().onEvent("vision_extraction_progress", function (payload) {
      if (typeof state.visionProgressCallback === "function") {
        state.visionProgressCallback(payload);
      }
    });

    await api().onEvent("chat_stream_event", function (payload) {
      if (!payload || typeof payload !== "object") {
        return;
      }
      var evType = payload.type || payload.kind || payload.event;
      var storyId = payload.story_id || state.activeStoryId;
      var story = getActiveStory();

      if (evType === "message_start") {
        if (!story || story.id !== storyId) {
          return;
        }
        var incomingMsg = payload.message || null;
        var msgId = (incomingMsg && incomingMsg.id) || payload.message_id;
        if (!msgId) {
          return;
        }
        if (!Array.isArray(story.messages)) {
          story.messages = [];
        }
        var existingIdx = story.messages.findIndex(function (m) { return m.id === msgId; });
        var isRegen = Boolean(
          payload.is_regeneration ||
          state.pendingRegenMessageId === msgId ||
          (existingIdx >= 0 && (Number(payload.variants_total || 0) > 1 || Number(payload.variant_index || 0) > 0))
        );
        if (existingIdx >= 0) {
          var existing = story.messages[existingIdx];
          if (incomingMsg && Array.isArray(incomingMsg.variants) && incomingMsg.variants.length > 0) {
            story.messages[existingIdx] = incomingMsg;
          } else if (isRegen) {
            if (!Array.isArray(existing.variants)) { existing.variants = []; }
            var targetIdx = payload.variant_index != null ? Number(payload.variant_index) : existing.variants.length;
            while (existing.variants.length <= targetIdx) {
              existing.variants.push("");
            }
            existing.active_variant = targetIdx;
          }
        } else {
          var newMsg = incomingMsg || {
            id: msgId,
            role: "assistant",
            speaker_id: payload.speaker_id || "",
            speaker_name: payload.speaker_name || "Personaggio AI",
            avatar_initials: payload.avatar_initials || "AI",
            avatar_accent: payload.avatar_accent || "#D4A359",
            active_variant: payload.variant_index != null ? Number(payload.variant_index) : 0,
            variants: [""],
            timestamp: payload.timestamp || ""
          };
          story.messages.push(newMsg);
        }
        var shouldFollowStart = Boolean(
          state.pendingScrollToBottom ||
          state.autoFollowBottom ||
          (!isRegen && isNarrativeNearBottom(byId("narrativeScroll")))
        );
        state.streaming = {
          storyId: storyId,
          messageId: msgId,
          text: "",
          isRegeneration: isRegen,
          stoppedRequested: false
        };
        state.isBusy = true;
        if (shouldFollowStart) {
          state.autoFollowBottom = true;
          state.pendingScrollToBottom = true;
        }
        renderCenterStage();
        if (shouldFollowStart) {
          scrollNarrativeToBottomIfNear(true);
        }
        return;
      }

      if (evType === "token") {
        if (!story || story.id !== storyId) {
          return;
        }
        var tokMsgId = payload.message_id || (state.streaming && state.streaming.messageId);
        if (!tokMsgId) {
          return;
        }
        if (!state.streaming || state.streaming.messageId !== tokMsgId) {
          state.streaming = {
            storyId: storyId,
            messageId: tokMsgId,
            text: "",
            isRegeneration: false,
            stoppedRequested: false
          };
        }
        var chunk = payload.token != null ? payload.token : (payload.delta != null ? payload.delta : payload.text);
        if (payload.full_text != null) {
          state.streaming.text = String(payload.full_text);
        } else if (chunk != null) {
          state.streaming.text += String(chunk);
        }
        var targetMsg = (story.messages || []).find(function (m) { return m.id === tokMsgId; });
        if (targetMsg && Array.isArray(targetMsg.variants)) {
          var vIdx = clampInt(targetMsg.active_variant, 0, Math.max(0, targetMsg.variants.length - 1), 0);
          targetMsg.variants[vIdx] = state.streaming.text;
        }
        if (!applyStreamingTokenToDom(tokMsgId, state.streaming.text)) {
          renderCenterStage();
          scrollNarrativeToBottomIfNear(false);
        }
        return;
      }

      if (evType === "message_done") {
        var doneMsg = payload.message || null;
        var doneId = (doneMsg && doneMsg.id) || payload.message_id || (state.streaming && state.streaming.messageId);
        var wasRegen = Boolean(
          (state.streaming && state.streaming.isRegeneration) ||
          payload.is_regeneration ||
          (doneId && state.pendingRegenMessageId === doneId) ||
          (payload.variants_total != null && Number(payload.variants_total) > 1) ||
          (payload.variant_index != null && Number(payload.variant_index) > 0)
        );
        var stopped = Boolean(payload.stopped || payload.interrupted || payload.cancelled);

        if (story && story.id === storyId && Array.isArray(story.messages) && doneId) {
          var dIdx = story.messages.findIndex(function (m) { return m.id === doneId; });
          var finalTxt = payload.full_text != null ? payload.full_text : payload.content;
          if (doneMsg) {
            if (dIdx >= 0) {
              story.messages[dIdx] = doneMsg;
            } else {
              story.messages.push(doneMsg);
            }
          } else if (dIdx >= 0 && finalTxt != null) {
            var mvIdx = payload.variant_index != null
              ? Number(payload.variant_index)
              : clampInt(story.messages[dIdx].active_variant, 0, Math.max(0, story.messages[dIdx].variants.length - 1), 0);
            while (story.messages[dIdx].variants.length <= mvIdx) {
              story.messages[dIdx].variants.push("");
            }
            story.messages[dIdx].variants[mvIdx] = String(finalTxt);
            story.messages[dIdx].active_variant = mvIdx;
          }
        }

        var shouldFollowDone = Boolean(state.autoFollowBottom);
        state.streaming = null;
        state.isBusy = false;
        state.streamCompleted = true;
        state.pendingSendDraft = null;
        state.pendingRegenMessageId = null;
        state.autoFollowBottom = false;
        state.pendingScrollToBottom = shouldFollowDone;
        renderCenterStage();
        renderLeftPanel();
        if (shouldFollowDone) {
          scrollNarrativeToBottomIfNear(true);
        }

        if (stopped) {
          showToast("Generazione interrotta.");
        } else if (wasRegen) {
          showToast("Nuova variante salvata: usa ‹ › per confrontarle.");
        }

        if (api().isTauriRuntime() && storyId) {
          Promise.all([api().getStory(storyId), api().listStories()]).then(function (syncRes) {
            if (syncRes[0]) { replaceStoryInList(syncRes[0]); }
            if (Array.isArray(syncRes[1])) { state.stories = syncRes[1]; }
            if (shouldFollowDone) {
              var scDone = byId("narrativeScroll");
              if (scDone && scDone.scrollTop >= state.lastAppliedBottomScrollTop - 20) {
                state.pendingScrollToBottom = true;
              }
            }
            renderCenterStage();
            renderLeftPanel();
          }).catch(function () {});
        }
        return;
      }

      if (evType === "director_status") {
        state.directorStreamStatus = payload.status || null;
        if (payload.status === "empty_retry") {
          setText("directorLiveLabel", "Nessuna risposta visibile: nuovo tentativo automatico…");
          return;
        }
        if (payload.status === "language_retry") {
          setText("directorLiveLabel", "Scudo lingua: correzione automatica in italiano…");
          return;
        }
        if (payload.status === "lore_auto_saved") {
          var savedTitle = payload.lore_event_title || "Nuova voce";
          state.directorStreamStatus = "ready";
          if (api().isTauriRuntime() && storyId) {
            api().getStory(storyId).then(function (freshStory) {
              replaceStoryInList(freshStory);
              renderRightPanel();
              renderCenterStage();
            }).catch(function () {});
          } else {
            renderRightPanel();
          }
          showToast("📜 Regista: salvato nel Lorebook «" + savedTitle + "»");
          return;
        }
        if (payload.status === "event_planning") {
          setText("directorLiveLabel", "Regista (RAM): sta ideando un evento dal Lorebook…");
          return;
        }
        if (payload.status === "lore_extracting") {
          setText("directorLiveLabel", "Regista (RAM): sta salvando il momento nel Lorebook…");
          return;
        }
        if (payload.status === "event_triggered") {
          var evTitle = payload.lore_event_title || "Lorebook";
          var evCliche = payload.lore_event_cliche || "";
          var evSummary = payload.lore_event_summary || "";
          state.lastLoreEvent = {
            storyId: storyId,
            title: evTitle,
            cliche: evCliche,
            summary: evSummary
          };
          state.directorStreamStatus = "ready";
          renderCenterStage();
          showToast("✦ Evento Regia (" + evTitle + (evCliche ? " · " + evCliche : "") + ")");
          return;
        }
        if (payload.status === "checking") {
          setText("directorLiveLabel", "Regista (RAM): verifica coerenza scena…");
          return;
        }
        if (payload.status === "updating") {
          setText("directorLiveLabel", "Regista (RAM): aggiornamento memoria...");
          return;
        }
        if (payload.status === "ready") {
          if (payload.memory && story && story.id === storyId) {
            story.memory = payload.memory;
          }
          if (payload.memory_updated) {
            if (api().isTauriRuntime() && storyId && !payload.memory) {
              api().getStory(storyId).then(function (freshStory) {
                replaceStoryInList(freshStory);
                renderRightPanel();
                renderCenterStage();
              }).catch(function () {});
            } else {
              renderRightPanel();
              renderCenterStage();
            }
            showToast("Regista (RAM): memoria e appunti aggiornati.");
          } else {
            renderCenterStage();
          }
          return;
        }
        if (payload.status === "error") {
          renderCenterStage();
          if (payload.message || payload.error) {
            showToast("Regista (RAM): " + (payload.message || payload.error));
          }
        }
        return;
      }

      if (evType === "error") {
        var draft = state.pendingSendDraft;
        state.streaming = null;
        state.isBusy = false;
        state.pendingSendDraft = null;
        state.pendingRegenMessageId = null;
        state.pendingScrollToBottom = false;
        state.autoFollowBottom = false;
        if (isActorNotReadyError(payload.message || payload.error, payload.code)) {
          state.actorNeedsSetupAlert = true;
          var composerNode = byId("composerInput");
          if (composerNode && draft && !composerNode.value) {
            composerNode.value = draft;
          }
        }
        renderCenterStage();
        showToast(payload.message || payload.error || "Errore durante la generazione.");
      }
    });

    await api().onEvent("ai_status_changed", function (payload) {
      if (!payload || typeof payload !== "object") {
        return;
      }
      var prevDual = getDualAiState();
      if (!state.appInfo) {
        state.appInfo = {};
      }
      state.appInfo.dual_ai = payload;
      if (typeof payload.director_enabled === "boolean") {
        state.directorEnabled = payload.director_enabled;
      }
      if (payload.actor_status === "ready") {
        state.startingRoles.actor = false;
        if (prevDual.actor_status !== "ready") {
          showToast("✓ AI Attore (GPU VRAM) avviata e pronta.");
        }
      } else if (payload.actor_status === "starting") {
        state.startingRoles.actor = true;
        if (prevDual.actor_status !== "starting") {
          showToast("Avvio AI Attore (GPU VRAM) in corso…");
        }
      } else if (payload.actor_status === "error" || payload.actor_status === "stopped") {
        state.startingRoles.actor = false;
      }

      if (payload.director_status === "ready") {
        state.startingRoles.director = false;
        if (prevDual.director_status !== "ready") {
          showToast("✓ AI Regista (CPU/RAM) avviata e pronta.");
        }
      } else if (payload.director_status === "starting") {
        state.startingRoles.director = true;
        if (prevDual.director_status !== "starting") {
          showToast("Avvio AI Regista (CPU/RAM) in corso…");
        }
      } else if (payload.director_status === "error" || payload.director_status === "stopped" || payload.director_status === "disabled") {
        state.startingRoles.director = false;
      }

      if (isDualAiReady()) {
        state.actorNeedsSetupAlert = false;
      }
      renderRightPanel();
      updateAiNotReadyUI();
      if (isModalOpen("modalModels")) {
        renderModelsModalSections();
      }
    });

    await api().onEvent("lan_state_changed", function (payload) {
      if (!payload || typeof payload !== "object") {
        return;
      }
      state.lanStatus = payload;
      if (payload.manual_port) {
        state.lanManualPortDraft = String(payload.manual_port);
      }
      updateLanTopbarButton();
      if (isModalOpen("modalLan")) {
        renderLanModalBody();
      }
    });

    await api().onEvent("stories_changed", function (payload) {
      if (state.streaming) {
        return;
      }
      var changedId = payload && payload.story_id;
      api().listStories().then(function (list) {
        if (Array.isArray(list)) {
          state.stories = list;
        }
        if (changedId && state.activeStoryId === changedId) {
          return api().getStory(changedId).then(function (fresh) {
            if (state.streaming) {
              return;
            }
            if (fresh) {
              replaceStoryInList(fresh);
            }
            renderLeftPanel();
            renderCenterStage();
            renderRightPanel();
          });
        }
        renderLeftPanel();
        return null;
      }).catch(function () {});
    });
  }

  /* ========================================================================
     Controlli Finestra Nativa & Eventi Globali
     ======================================================================== */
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
    if (!api()) {
      return;
    }
    var maximized = await api().windowIsMaximized();
    updateMaximizeButtonUI(maximized);
  }

  function bindWindowControls() {
    var btnMin = byId("btnWinMinimize");
    var btnMax = byId("btnWinMaximize");
    var btnClose = byId("btnWinClose");

    if (btnMin) {
      btnMin.addEventListener("click", function () {
        if (api()) { api().windowMinimize(); }
      });
    }
    if (btnMax) {
      btnMax.addEventListener("click", async function () {
        if (!api()) { return; }
        var nowMax = await api().windowToggleMaximize();
        updateMaximizeButtonUI(nowMax);
      });
    }
    if (btnClose) {
      btnClose.addEventListener("click", function () {
        if (api()) { api().windowClose(); }
      });
    }
    if (api()) {
      api().onWindowResized(function () {
        syncMaximizedState();
        applySidebars();
      });
    }
  }

  async function openFolderWithToast(kind) {
    if (!api()) {
      return;
    }
    var labels = {
      data: "Cartella dati (data/)",
      exports: "Cartella esportazioni (data/exports/)",
      models: "Cartella modelli (models/)",
      runtime: "Cartella motore (runtime/)",
      root: "Cartella principale portatile"
    };
    var res = await api().openPortableFolder(kind);
    if (res && res.ok) {
      showToast("Aperta: " + (labels[kind] || kind));
    } else if (res && res.fallback) {
      showToast("Disponibile nell'eseguibile nativo AI-Chara-Play.exe");
    } else {
      showToast((res && res.error) || "Impossibile aprire la cartella richiesta.");
    }
  }

  function bindUIEvents() {
    var btnLeft = byId("btnToggleLeft");
    var btnRight = byId("btnToggleRight");
    var backdrop = byId("drawerBackdrop");

    if (btnLeft) {
      btnLeft.addEventListener("click", function () { toggleSidebar("left"); });
    }
    if (btnRight) {
      btnRight.addEventListener("click", function () { toggleSidebar("right"); });
    }
    if (backdrop) {
      backdrop.addEventListener("click", closeDrawers);
    }

    // Tab Archivio e Regia
    var archiveTabs = doc.querySelectorAll("[data-archive-tab]");
    for (var i = 0; i < archiveTabs.length; i += 1) {
      archiveTabs[i].addEventListener("click", function (ev) {
        var tab = ev.currentTarget.getAttribute("data-archive-tab");
        if (tab) { setArchiveTab(tab); }
      });
    }

    var rightTabs = doc.querySelectorAll("[data-right-tab]");
    for (var j = 0; j < rightTabs.length; j += 1) {
      rightTabs[j].addEventListener("click", function (ev) {
        var tab = ev.currentTarget.getAttribute("data-right-tab");
        if (tab) { setRightTab(tab); }
      });
    }

    // Pillola Esplicito ON/OFF nella testata storia
    var explicitPill = byId("headerExplicitPill");
    if (explicitPill) {
      explicitPill.addEventListener("click", function () {
        var story = getActiveStory();
        if (!story) { return; }
        var next = !story.settings.explicit_mode;
        handleUpdateStorySettings(
          { explicit_mode: next },
          next ? "Modalità Esplicita attivata." : "Modalità Esplicita disattivata."
        );
      });
    }

    // Bottone Importa / Esporta e Diagnostica
    var btnExport = byId("btnOpenExport");
    if (btnExport) {
      btnExport.addEventListener("click", function () {
        var resultBox = byId("exportResultBox");
        if (resultBox) {
          resultBox.classList.add("is-hidden");
        }
        var hasActiveStory = Boolean(state.activeStoryId && getActiveStory());
        var noStoryNotice = byId("exportNoStoryNotice");
        if (noStoryNotice) {
          noStoryNotice.classList.toggle("is-hidden", hasActiveStory);
        }
        var fmtBtns = doc.querySelectorAll("#modalExport [data-export-format]");
        for (var eb = 0; eb < fmtBtns.length; eb += 1) {
          fmtBtns[eb].disabled = !hasActiveStory;
        }
        var btnImportInModal = byId("btnOpenImportFromExport");
        if (btnImportInModal) {
          btnImportInModal.disabled = false;
        }
        openModal("modalExport");
      });
    }

    var btnDiagnostics = byId("btnOpenDiagnostics");
    if (btnDiagnostics) {
      btnDiagnostics.addEventListener("click", async function () {
        if (api()) {
          state.appInfo = await api().getAppInfo();
          state.migration = await api().getMigrationStatus();
          renderAppAndMigrationInfo();
        }
        openModal("modalDiagnostics");
      });
    }

    var btnOpenModels = byId("btnOpenModels");
    if (btnOpenModels) {
      btnOpenModels.addEventListener("click", openModelsModal);
    }

    var btnOpenLan = byId("btnOpenLan");
    if (btnOpenLan) {
      btnOpenLan.addEventListener("click", openLanModal);
    }

    var btnOpenUpdates = byId("btnOpenUpdates");
    if (btnOpenUpdates) {
      btnOpenUpdates.addEventListener("click", openUpdatesModal);
    }

    var btnCheckUpdatesNow = byId("btnCheckUpdatesNow");
    if (btnCheckUpdatesNow) {
      btnCheckUpdatesNow.addEventListener("click", handleCheckGithubUpdates);
    }

    var btnPickLocalUpdateZip = byId("btnPickLocalUpdateZip");
    if (btnPickLocalUpdateZip) {
      btnPickLocalUpdateZip.addEventListener("click", handleBrowseUpdateZip);
    }

    var btnAlertStartBoth = byId("btnAlertStartBoth");
    if (btnAlertStartBoth) {
      btnAlertStartBoth.addEventListener("click", handleStartBothAiRoles);
    }

    var btnAlertStartActor = byId("btnAlertStartActor");
    if (btnAlertStartActor) {
      btnAlertStartActor.addEventListener("click", function () {
        handleStartAiRole("actor");
      });
    }

    var btnAlertStartDirector = byId("btnAlertStartDirector");
    if (btnAlertStartDirector) {
      btnAlertStartDirector.addEventListener("click", function () {
        handleStartAiRole("director");
      });
    }

    var btnAlertOpenModels = byId("btnAlertOpenModels");
    if (btnAlertOpenModels) {
      btnAlertOpenModels.addEventListener("click", openModelsModal);
    }

    var btnAlertEnableSim = byId("btnAlertEnableSim");
    if (btnAlertEnableSim) {
      btnAlertEnableSim.addEventListener("click", function () {
        handleToggleSimulationMode(true);
      });
    }

    var btnAiModalOpenModels = byId("btnAiModalOpenModels");
    if (btnAiModalOpenModels) {
      btnAiModalOpenModels.addEventListener("click", function () {
        closeModal("modalAiNotReady");
        openModelsModal();
      });
    }

    var btnAiModalEnableSim = byId("btnAiModalEnableSim");
    if (btnAiModalEnableSim) {
      btnAiModalEnableSim.addEventListener("click", function () {
        handleToggleSimulationMode(true);
      });
    }

    var btnAiModalStartActor = byId("btnAiModalStartActor");
    if (btnAiModalStartActor) {
      btnAiModalStartActor.addEventListener("click", function () {
        handleStartAiRole("actor");
      });
    }

    var btnAiModalStartDirector = byId("btnAiModalStartDirector");
    if (btnAiModalStartDirector) {
      btnAiModalStartDirector.addEventListener("click", function () {
        handleStartAiRole("director");
      });
    }

    var btnAiModalStartBoth = byId("btnAiModalStartBoth");
    if (btnAiModalStartBoth) {
      btnAiModalStartBoth.addEventListener("click", handleStartBothAiRoles);
    }

    var chkSimulationMode = byId("chkSimulationMode");
    if (chkSimulationMode) {
      chkSimulationMode.addEventListener("change", function (ev) {
        handleToggleSimulationMode(Boolean(ev.currentTarget.checked));
      });
    }

    // Rileva lo scroll manuale dell'utente verso l'alto durante la generazione per non forzare il fondo
    var narrativeScroll = byId("narrativeScroll");
    if (narrativeScroll) {
      narrativeScroll.addEventListener("scroll", function () {
        var distFromBottom = narrativeScroll.scrollHeight - narrativeScroll.scrollTop - narrativeScroll.clientHeight;
        if (narrativeScroll.scrollTop < state.lastAppliedBottomScrollTop - 20 && distFromBottom > 24) {
          state.autoFollowBottom = false;
          state.pendingScrollToBottom = false;
        } else if ((state.isBusy || state.streaming) && distFromBottom <= 24) {
          state.autoFollowBottom = true;
        }
      });
    }

    // Copia formattata dai fumetti della chat: preserva *azioni*, «dialoghi» e ((pensieri)) per Utente e AI
    var narrativeContainer = byId("narrativeContainer");
    if (narrativeContainer) {
      narrativeContainer.addEventListener("copy", function (ev) {
        if (!ev.clipboardData) {
          return;
        }
        var formatted = extractFormattedSelectionText(global.getSelection ? global.getSelection() : null, narrativeContainer);
        if (formatted !== null) {
          ev.preventDefault();
          ev.clipboardData.setData("text/plain", formatted);
        }
      });
    }

    // Azioni esportazione
    var exportButtons = doc.querySelectorAll("[data-export-format]");
    for (var k = 0; k < exportButtons.length; k += 1) {
      exportButtons[k].addEventListener("click", function (ev) {
        var fmt = ev.currentTarget.getAttribute("data-export-format");
        if (fmt) { handleExportStory(fmt); }
      });
    }

    var btnOpenExportsFolder = byId("btnOpenExportsFolder");
    if (btnOpenExportsFolder) {
      btnOpenExportsFolder.addEventListener("click", function () {
        openFolderWithToast("exports");
      });
    }

    // Importazione Chat
    var btnOpenImportFromExport = byId("btnOpenImportFromExport");
    if (btnOpenImportFromExport) {
      btnOpenImportFromExport.addEventListener("click", function () {
        closeModal("modalExport");
        openImportChatModal();
      });
    }

    var btnBrowseChatImport = byId("btnBrowseChatImport");
    if (btnBrowseChatImport) {
      btnBrowseChatImport.addEventListener("click", handleBrowseChatImport);
    }

    var btnConfirmChatImport = byId("btnConfirmChatImport");
    if (btnConfirmChatImport) {
      btnConfirmChatImport.addEventListener("click", handleConfirmChatImport);
    }

    // Apertura cartelle portatili
    var folderButtons = doc.querySelectorAll("[data-open-folder]");
    for (var f = 0; f < folderButtons.length; f += 1) {
      folderButtons[f].addEventListener("click", function (ev) {
        openFolderWithToast(ev.currentTarget.getAttribute("data-open-folder") || "root");
      });
    }

    // Composer: invio, *Azione*, «Dialogo», selettore persona
    var composer = byId("composerInput");
    if (composer) {
      composer.addEventListener("keydown", function (ev) {
        if (ev.key === "Enter" && !ev.shiftKey) {
          ev.preventDefault();
          handleSendMessage();
        }
      });
    }

    var btnSend = byId("btnSend");
    if (btnSend) {
      btnSend.addEventListener("click", handleSendMessage);
    }

    var btnStopGeneration = byId("btnStopGeneration");
    if (btnStopGeneration) {
      btnStopGeneration.addEventListener("click", handleStopGeneration);
    }

    function insertFormattingPair(inputEl, openToken, closeToken) {
      if (!inputEl) {
        return;
      }
      var value = inputEl.value || "";
      var start = typeof inputEl.selectionStart === "number" ? inputEl.selectionStart : value.length;
      var end = typeof inputEl.selectionEnd === "number" ? inputEl.selectionEnd : start;
      if (end > start) {
        var selected = value.slice(start, end);
        inputEl.setRangeText(openToken + selected + closeToken, start, end, "end");
      } else {
        var before = value.slice(0, start);
        var needsSpace = before.length > 0 && !/[\s(\[\n]$/.test(before);
        var prefix = (needsSpace ? " " : "") + openToken;
        inputEl.setRangeText(prefix + closeToken, start, end, "end");
        var caret = start + prefix.length;
        inputEl.setSelectionRange(caret, caret);
      }
      inputEl.focus();
      inputEl.dispatchEvent(new Event("input", { bubbles: true }));
    }

    var btnInsertAction = byId("btnInsertAction");
    if (btnInsertAction && composer) {
      btnInsertAction.addEventListener("click", function () {
        insertFormattingPair(composer, "*", "*");
      });
    }

    var btnInsertDialogue = byId("btnInsertDialogue");
    if (btnInsertDialogue && composer) {
      btnInsertDialogue.addEventListener("click", function () {
        insertFormattingPair(composer, "«", "»");
      });
    }

    var btnInsertThought = byId("btnInsertThought");
    if (btnInsertThought && composer) {
      btnInsertThought.addEventListener("click", function () {
        insertFormattingPair(composer, "((", "))");
      });
    }

    var btnTriggerLoreEvent = byId("btnTriggerLoreEvent");
    if (btnTriggerLoreEvent) {
      btnTriggerLoreEvent.addEventListener("click", function () {
        handleTriggerLoreEvent();
      });
    }

    var userPersonaSelect = byId("userPersonaSelect");
    if (userPersonaSelect) {
      userPersonaSelect.addEventListener("change", function (ev) {
        handleSetStoryUserPersona(ev.currentTarget.value);
      });
    }

    var speakerTargetSelect = byId("speakerTargetSelect");
    if (speakerTargetSelect) {
      speakerTargetSelect.addEventListener("change", function (ev) {
        state.composerTargetCharId = ev.currentTarget.value || "";
        renderCenterStage();
      });
    }

    // Form Modale Editor
    var editorForm = byId("modalEditorForm");
    if (editorForm) {
      editorForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        try {
          if (state.editorSubmitHandler) {
            await state.editorSubmitHandler();
          }
          closeModal("modalEditor");
        } catch (err) {
          showToast(getErrorMessage(err));
        }
      });
    }

    var btnEditorDelete = byId("btnEditorDelete");
    if (btnEditorDelete) {
      btnEditorDelete.addEventListener("click", function () {
        if (state.editorDeleteHandler) {
          state.editorDeleteHandler();
        }
      });
    }

    var btnConfirmOk = byId("btnConfirmOk");
    if (btnConfirmOk) {
      btnConfirmOk.addEventListener("click", async function () {
        var handler = state.confirmHandler;
        state.confirmHandler = null;
        closeModal("modalConfirm");
        if (handler) {
          try {
            await handler();
          } catch (err) {
            showToast(getErrorMessage(err));
          }
        }
      });
    }

    // Chiusura modali e cassetti
    var closeBtns = doc.querySelectorAll("[data-close-modal]");
    for (var c = 0; c < closeBtns.length; c += 1) {
      closeBtns[c].addEventListener("click", function (ev) {
        closeModal(ev.currentTarget.getAttribute("data-close-modal"));
      });
    }

    var backdrops = doc.querySelectorAll(".modal-backdrop");
    for (var b = 0; b < backdrops.length; b += 1) {
      backdrops[b].addEventListener("click", function (ev) {
        if (ev.target === ev.currentTarget) {
          if (ev.currentTarget.id) {
            closeModal(ev.currentTarget.id);
          } else {
            ev.currentTarget.classList.remove("open");
          }
        }
      });
    }

    doc.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape") {
        closeAllModals();
        closeDrawers();
      }
    });
  }

  function renderAll() {
    applyVisualPreferences();
    applySidebars();
    renderAppAndMigrationInfo();
    renderLeftPanel();
    renderCenterStage();
    renderRightPanel();
  }

  async function init() {
    bindWindowControls();
    bindUIEvents();
    readLegacyPhase1Style();
    state.simulationMode = loadSimulationPreference();

    if (!api()) {
      return;
    }

    try {
      await setupTauriEventListeners();

      var results = await Promise.all([
        api().getAppInfo(),
        api().getMigrationStatus(),
        api().getPreferences(),
        api().getDirectorEnabled(),
        api().listPersonas(),
        api().listCharacters(),
        api().listScenarios(),
        api().listStories(),
        typeof api().getRuntimeStatus === "function"
          ? api().getRuntimeStatus().catch(function () { return null; })
          : Promise.resolve(null),
        typeof api().listModelsCatalog === "function"
          ? api().listModelsCatalog().catch(function () { return []; })
          : Promise.resolve([])
      ]);

      state.appInfo = results[0];
      state.migration = results[1];
      state.preferences = results[2] || state.preferences;
      state.directorEnabled = Boolean(results[3]);
      state.personas = Array.isArray(results[4]) ? results[4] : [];
      state.characters = Array.isArray(results[5]) ? results[5] : [];
      state.scenarios = Array.isArray(results[6]) ? results[6] : [];
      state.stories = Array.isArray(results[7]) ? results[7] : [];
      state.runtimeStatus = results[8];
      state.models = Array.isArray(results[9]) ? results[9] : [];

      var preferredStoryId = state.preferences.active_story_id;
      var hasPreferred = preferredStoryId && state.stories.some(function (s) { return s.id === preferredStoryId; });
      state.activeStoryId = hasPreferred ? preferredStoryId : (state.stories[0] ? state.stories[0].id : null);
      if (state.activeStoryId) {
        state.activeStory = await api().getStory(state.activeStoryId);
        replaceStoryInList(state.activeStory);
      }

      renderAll();
      await syncMaximizedState();
      refreshLanStatus().catch(function () {});
      refreshUpdatesStatus(true).catch(function () {});
    } catch (err) {
      showToast(getErrorMessage(err));
    }
  }

  if (doc.readyState === "loading") {
    doc.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})(window, document);
