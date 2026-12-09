/* ==========================================================================
   AI Chara-Play v2.0 — Bridge Nativo Tauri v2
   Contratto IPC con il backend Rust (window.__TAURI__.core.invoke)
   + fallback pulito per sola anteprima browser senza errori in console.
   ========================================================================== */
(function (global) {
  "use strict";

  var FALLBACK_INFO = {
    app_name: "AI Chara-Play",
    version: "2.0.0-alpha.1",
    phase: "Fase 1 — Scheletro Nativo Portatile",
    runtime_mode: "preview-browser",
    portable_root: "Modalità anteprima browser (avvia AI-Chara-Play.exe per i percorsi reali)",
    paths: {
      data_dir: "./data",
      models_dir: "./models",
      runtime_dir: "./runtime",
      webview_data_dir: "./data/webview2"
    },
    legacy_db_detected: false,
    legacy_db_name: null,
    hardware: {
      cpu_threads: typeof navigator !== "undefined" && navigator.hardwareConcurrency ? navigator.hardwareConcurrency : 0,
      ram_total_mb: 0,
      os: "Anteprima Web"
    },
    dual_ai: {
      actor_status: "In collegamento nella Fase 3",
      actor_device: "GPU CUDA — 16 GB VRAM",
      director_enabled: true,
      director_status: "In collegamento nella Fase 3",
      director_device: "CPU + RAM — 32 GB RAM"
    }
  };

  function getInvoke() {
    if (
      global.__TAURI__ &&
      global.__TAURI__.core &&
      typeof global.__TAURI__.core.invoke === "function"
    ) {
      return global.__TAURI__.core.invoke;
    }
    return null;
  }

  function isTauriRuntime() {
    return getInvoke() !== null;
  }

  async function safeInvoke(command, args, fallbackValue) {
    var invoke = getInvoke();
    if (!invoke) {
      return fallbackValue;
    }
    try {
      return await invoke(command, args || {});
    } catch (_err) {
      return fallbackValue;
    }
  }

  async function getAppInfo() {
    var invoke = getInvoke();
    if (!invoke) {
      return Object.assign({}, FALLBACK_INFO, { _is_fallback: true });
    }
    try {
      var info = await invoke("get_app_info");
      if (info && typeof info === "object") {
        return Object.assign({}, info, { _is_fallback: false });
      }
      return Object.assign({}, FALLBACK_INFO, { _is_fallback: true });
    } catch (_err) {
      return Object.assign({}, FALLBACK_INFO, { _is_fallback: true });
    }
  }

  async function windowMinimize() {
    return safeInvoke("window_minimize", {}, false);
  }

  async function windowToggleMaximize() {
    var result = await safeInvoke("window_toggle_maximize", {}, false);
    return Boolean(result);
  }

  async function windowIsMaximized() {
    var result = await safeInvoke("window_is_maximized", {}, false);
    return Boolean(result);
  }

  async function windowClose() {
    return safeInvoke("window_close", {}, false);
  }

  async function openPortableFolder(kind) {
    var allowed = { root: true, data: true, models: true, runtime: true };
    var safeKind =
      typeof kind === "string" && Object.prototype.hasOwnProperty.call(allowed, kind)
        ? kind
        : "root";
    var invoke = getInvoke();
    if (!invoke) {
      return { ok: false, fallback: true, error: "" };
    }
    try {
      await invoke("open_portable_folder", { kind: safeKind });
      return { ok: true, fallback: false, error: "" };
    } catch (err) {
      var errorMessage =
        typeof err === "string"
          ? err
          : err && err.message
            ? String(err.message)
            : "";
      return { ok: false, fallback: false, error: errorMessage };
    }
  }

  function onWindowResized(callback) {
    var timer = null;
    function schedule() {
      if (timer) {
        clearTimeout(timer);
      }
      timer = setTimeout(function () {
        callback();
      }, 75);
    }

    global.addEventListener("resize", schedule);

    try {
      if (
        global.__TAURI__ &&
        global.__TAURI__.window &&
        typeof global.__TAURI__.window.getCurrentWindow === "function"
      ) {
        var win = global.__TAURI__.window.getCurrentWindow();
        if (win && typeof win.onResized === "function") {
          Promise.resolve(win.onResized(schedule)).catch(function () {});
        }
      } else if (
        global.__TAURI__ &&
        global.__TAURI__.event &&
        typeof global.__TAURI__.event.listen === "function"
      ) {
        Promise.resolve(global.__TAURI__.event.listen("tauri://resize", schedule)).catch(function () {});
      }
    } catch (_err) {
      // Fallback silenzioso sul solo evento DOM resize
    }
  }

  global.CharaTauri = {
    isTauriRuntime: isTauriRuntime,
    getAppInfo: getAppInfo,
    windowMinimize: windowMinimize,
    windowToggleMaximize: windowToggleMaximize,
    windowIsMaximized: windowIsMaximized,
    windowClose: windowClose,
    openPortableFolder: openPortableFolder,
    onWindowResized: onWindowResized
  };
})(window);
