/* ==========================================================================
   AI Chara-Play v2.0 — Bridge Nativo Tauri v2 (Fase 3+4)
   Contratto IPC con il backend Rust (window.__TAURI__.core.invoke & event.listen)
   + fallback completo in-memory per anteprima browser senza errori in console.
   ========================================================================== */
(function (global) {
  "use strict";

  var PERSONA_COLORS = ["#8E8578", "#A88B6E", "#7B8FA1", "#9C7A8E", "#7F9B82"];
  var CHAR_COLORS = ["#D4A359", "#7EA6B8", "#C97D8A", "#9B8AC4", "#7BB392"];
  var VALID_STYLES = {
    classico: true,
    gotico: true,
    noir: true,
    fantasy_epico: true,
    intimista: true,
    contemporaneo: true,
    erotico: true,
    personalizzato: true
  };
  var DOS_RESERVED = {
    con: true, prn: true, aux: true, nul: true,
    com1: true, com2: true, com3: true, com4: true, com5: true,
    com6: true, com7: true, com8: true, com9: true,
    lpt1: true, lpt2: true, lpt3: true, lpt4: true, lpt5: true,
    lpt6: true, lpt7: true, lpt8: true, lpt9: true
  };

  var idCounter = 100;

  function nextId(prefix) {
    idCounter += 1;
    return prefix + "_" + Date.now() + "_" + idCounter;
  }

  function clone(val) {
    return JSON.parse(JSON.stringify(val));
  }

  function nowIso() {
    return new Date().toISOString();
  }

  function nowHm() {
    var d = new Date();
    var h = String(d.getHours()).padStart(2, "0");
    var m = String(d.getMinutes()).padStart(2, "0");
    return h + ":" + m;
  }

  function normalizeStyle(raw) {
    var val = typeof raw === "string" ? raw.trim().toLowerCase() : "";
    if (val === "fantasy") {
      return "fantasy_epico";
    }
    return Object.prototype.hasOwnProperty.call(VALID_STYLES, val) ? val : "gotico";
  }

  function computeInitials(name, fallback) {
    var clean = String(name || "").trim();
    if (!clean) {
      return fallback;
    }
    var words = clean.split(/\s+/).filter(Boolean);
    if (words.length === 0) {
      return fallback;
    }
    if (words.length === 1) {
      return Array.from(words[0]).slice(0, 2).join("").toUpperCase();
    }
    return (Array.from(words[0])[0] + Array.from(words[1])[0]).toUpperCase();
  }

  function validateHex(raw, palette, idx) {
    var str = typeof raw === "string" ? raw.trim() : "";
    if (/^#[0-9A-Fa-f]{6}$/.test(str)) {
      return str;
    }
    return palette[idx % palette.length];
  }

  function extractErrorMessage(err) {
    if (typeof err === "string" && err.trim()) {
      return err;
    }
    if (err && typeof err.message === "string" && err.message.trim()) {
      return err.message;
    }
    return "Operazione non riuscita.";
  }

  function createFallbackStore() {
    return {
      preferences: {
        theme: "dark",
        font_family: "serif",
        font_size_px: 17,
        line_height: 1.75,
        left_collapsed: false,
        right_collapsed: false,
        active_story_id: "story_venezia_01"
      },
      director_enabled: true,
      updates: {
        app_name: "AI Chara-Play",
        current_version: "2.4.2",
        github_repo: "Blackstar90210/AI-Chara-Play",
        status: "never_checked",
        checked_at: null,
        message: "Premi «Controlla su GitHub» per verificare online, oppure scegli un pacchetto .zip locale.",
        update_available: false,
        latest_version: "2.4.2",
        latest_release: null,
        remote_releases: [],
        protected_dirs: ["data", "models", "runtime"],
        include_prereleases: false,
        local_history: [
          {
            version: "2.4.2",
            name: "v2.4.2 — Ordine dei modelli dal più leggero",
            published_at: "30.12.2026",
            highlights: ["Gemma 4 E4B, 12B e 26B prima di Cydonia; tra i Registi prima il 4B e poi il 9B."]
          },
          {
            version: "2.4.1",
            name: "v2.4.1 — Release Stabile (PC Windows + Companion Android 15+)",
            published_at: "30.12.2026",
            highlights: ["Requisito e pagina di download per ogni AI, senza etichette.", "Gemma 4 E4B per schede da 8 GB e Gemma 4 12B più leggera per schede da 12 GB."]
          },
          {
            version: "2.4.1-alpha.1",
            name: "v2.4.1-alpha.1 — Modelli più chiari e Gemma 4 per 8 e 12 GB",
            published_at: "30.12.2026",
            highlights: ["Requisito e pagina di download per ogni AI, senza etichette.", "Gemma 4 E4B per schede da 8 GB e Gemma 4 12B più leggera per schede da 12 GB."]
          },
          {
            version: "2.4.0",
            name: "v2.4.0 — Release Stabile (PC Windows + Companion Android 15+)",
            published_at: "29.12.2026",
            highlights: ["Interfaccia rifatta su PC e Android, copie automatiche delle storie, Torna qui con Annulla, collegamento cifrato con il telefono."]
          },
          {
            version: "2.4.0-alpha.5",
            name: "v2.4.0-alpha.5 — Nuova interfaccia, storie al sicuro e telefono cifrato",
            published_at: "22.12.2026",
            highlights: ["Interfaccia rifatta su PC e Android, copie automatiche delle storie, Torna qui con Annulla, collegamento cifrato con il telefono."]
          },
          {
            version: "2.3.0",
            name: "v2.3.0 — Release Stabile (PC Windows + Companion Android 15+)",
            published_at: "20.12.2026",
            highlights: [
              "Scudo Lingua Italiana anti-inglesismi, stop ai prefissi nome, Auto-Lorebook frequente, Rigenera Memoria, ottimizzazione RAM llama-server (--load-mode none), Gemma 4 26B-A4B Heretic & fix risposte vuote (--jinja, --reasoning off), blocco invio con AI spente (+ avvio remoto da Android), interruttore build pre-release, logo ufficiale Windows su Android, aggiornamento diretto GitHub su Android (crash % format risolto) e fix errore actorReady su Windows."
            ]
          },
          {
            version: "2.3.0-alpha.9",
            name: "v2.3.0-alpha.9 — Fix crash updater Android & errore actorReady Windows",
            published_at: "20.12.2026",
            highlights: [
              "Corretto il crash UnknownFormatConversionException al clic su «Scarica e aggiorna» su Android e il ReferenceError actorReady is not defined su Windows."
            ]
          },
          {
            version: "2.3.0-alpha.8",
            name: "v2.3.0-alpha.8 — Logo ufficiale Windows su Companion Android",
            published_at: "20.12.2026",
            highlights: [
              "Applicato il logo ufficiale Windows (pennino dorato su #121114) come icona adattiva/monocromatica Android, mipmap legacy PNG e logo in-app su PairingScreen."
            ]
          },
          {
            version: "2.3.0-alpha.7",
            name: "v2.3.0-alpha.7 — Blocco invio con AI spente (PC & Android) & filtro pre-release",
            published_at: "20.12.2026",
            highlights: [
              "Bloccato l'invio messaggi quando AI Attore o AI Regista sono spente con avviso e avvio rapido (anche su app Android via Wi-Fi locale, con notifiche live all'avvio e quando pronte); aggiunto interruttore aggiornamenti «Consenti build pre-release (alpha / rc)» su Desktop e persistito su Android."
            ]
          },
          {
            version: "2.3.0-alpha.6",
            name: "v2.3.0-alpha.6 — Fix risposte vuote Gemma 4 (--jinja, --reasoning off & recovery)",
            published_at: "20.12.2026",
            highlights: [
              "Attivati automaticamente --jinja e --reasoning off sui motori AI Attore e Regista (rilevati da --help), fallback HTTP 400/422 su chat_template_kwargs e retry + errore esplicito in caso di risposta vuota."
            ]
          },
          {
            version: "2.3.0-alpha.5",
            name: "v2.3.0-alpha.5 — Gemma 4 26B-A4B Heretic & Scudo Anti-Inglesismi Singoli",
            published_at: "20.12.2026",
            highlights: [
              "Aggiunto in catalogo Gemma 4 26B-A4B Heretic (i1-IQ4_XS, 13,92 GB), rafforzato lo Scudo Lingua Italiana contro singoli connettivi/avverbi inglesi intrusi (es. despite) e disattivato enable_thinking anche per l'AI Attore."
            ]
          },
          {
            version: "2.3.0-alpha.4",
            name: "v2.3.0-alpha.4 — Fix --load-mode none per llama.cpp recente",
            published_at: "20.12.2026",
            highlights: [
              "Nelle build recenti di llama-server --no-mmap è stato rimosso e sostituito da --load-mode none: la app ora rileva automaticamente --load-mode none (con fallback legacy --no-mmap), mostra la modalità RAM attiva nella colonna destra e gestisce i timeout del controllo --help."
            ]
          },
          {
            version: "2.3.0-alpha.3",
            name: "v2.3.0-alpha.3 — Ottimizzazione RAM motori AI (Attore & Regista)",
            published_at: "20.12.2026",
            highlights: [
              "Riduce drasticamente la RAM trattenuta su Windows dai due processi llama-server (Attore e Regista): disattivazione mmap (--no-mmap), slot singolo (--parallel 1), cache RAM limitata (--cache-ram 512 Attore / 0 Regista) e checkpoint ridotti (--ctx-checkpoints 4 Attore / 2 Regista) con rilevamento automatico dei flag supportati dal binario."
            ]
          },
          {
            version: "2.3.0-alpha.2",
            name: "v2.3.0-alpha.2 — Aggiornamento diretto da GitHub su Android",
            published_at: "20.12.2026",
            highlights: [
              "L'app Companion Android 15+ ora controlla, scarica e verifica (SHA-256) gli aggiornamenti direttamente da GitHub Releases in HTTPS (anche a PC spento), mantenendo la chat con il PC rigorosamente confinata alla rete Wi-Fi locale."
            ]
          },
          {
            version: "2.3.0-alpha.1",
            name: "v2.3.0-alpha.1 — Scudo Lingua Italiana, Anti-Prefisso Nome, Auto-Lorebook & Rigenera Memoria",
            published_at: "20.12.2026",
            highlights: [
              "Scudo Lingua Italiana multilivello contro la deriva in inglese oltre il 130° turno (ancora di recenza, filtro anti-inglese sulla Memoria Regia, calibrazione penalità e token, retry automatico sull'Attore).",
              "Stop ai prefissi con il nome personaggio all'inizio di ogni messaggio (rimozione [Nome]: in singolo personaggio, pulizia estesa anche per *Nome:*, Nome — e Nome su riga a parte, regola prosa naturale con soggetto sottinteso).",
              "Auto-salvataggio frequente nel Lorebook guidato da cliché e archetipi dei generi letterari (con deduplicazione e controllo lingua) e nuovo pulsante «↻ Rigenera Memoria» su PC e Android."
            ]
          },
          {
            version: "2.2.0",
            name: "v2.2.0 — Release Stabile (PC Windows + Companion Android 15+)",
            published_at: "16.12.2026",
            highlights: [
              "Release ufficiale stabile: compilazione dell'Aspetto da immagini, eventi narrativi dal Lorebook, «Salva nel Lorebook» da un messaggio, stile Erotico, abbinamento persistente dello smartphone, apertura scena fedele alla Premessa e catalogo modelli rinnovato (tolti quelli superati)."
            ]
          },
          {
            version: "2.2.0-alpha.7",
            name: "v2.2.0-alpha.7 — Nuovi modelli AI nel catalogo",
            published_at: "15.12.2026",
            highlights: [
              "Quattro nuovi modelli scaricabili dal Gestore Modelli: Cydonia 24B v4.3 e Gemma 4 12B Heretic come AI Attore, Qwen 3.5 9B e 4B come AI Regista. I modelli precedenti restano disponibili.",
              "L'AI Regista spegne il ragionamento interno dei modelli «thinking» (come Qwen 3.5) e ripulisce eventuali pensieri rimasti: memoria e Lorebook restano veloci e ordinati."
            ]
          },
          {
            version: "2.2.0-alpha.6",
            name: "v2.2.0-alpha.6 — Stile letterario Erotico",
            published_at: "15.12.2026",
            highlights: [
              "Nuovo stile letterario «Erotico» (PC e Android): tensione sensuale e desiderio che crescono per gradi, prosa italiana sensoriale e curata. L'esplicitezza resta regolata solo dall'interruttore Modalità Esplicita.",
              "Il Lorebook è calibrato anche su questo stile: gli eventi dietro le quinte usano cliché adatti (vicinanza forzata, interruzioni nel momento più teso, oggetti o profumi che risvegliano il desiderio, confessioni sfiorate)."
            ]
          },
          {
            version: "2.2.0-alpha.5",
            name: "v2.2.0-alpha.5 — Salva nel Lorebook da un messaggio",
            published_at: "15.12.2026",
            highlights: [
              "Nuovo pulsante «📜 Al Lorebook» sotto ogni fumetto (PC) e voce «Salva nel Lorebook» nel menu del fumetto (Android): l'AI Regista (CPU/RAM) trasforma quel momento in una nuova voce del Lorebook con titolo, parole chiave e descrizione.",
              "I pensieri privati ((...)) non vengono mai salvati; funziona anche in Prova simulata e la voce resta modificabile in Memoria & Lore."
            ]
          },
          {
            version: "2.2.0-alpha.4",
            name: "v2.2.0-alpha.4 — Eventi Narrativi dal Lorebook (AI Regista & Classici Cliché)",
            published_at: "14.12.2026",
            highlights: [
              "L'AI Regista (CPU/RAM) sfrutta le voci abilitate del Lorebook e i classici cliché della narrazione (Pistola di Čechov, interruzione sul momento più teso, segreto che affiora, imprevisto ambientale, arrivo inatteso, malinteso) adattati allo Stile Letterario per creare svolte credibili dietro le quinte.",
              "Nuovi controlli allineati su PC e app Android: interruttore Eventi dal Lorebook, ritmo regolabile (Raro / Equilibrato / Vivace), pulsante rapido «⚡ Lancia evento ora» e avviso discreto in barra Regia."
            ]
          },
          {
            version: "2.2.0-alpha.3",
            name: "v2.2.0-alpha.3 — Abbinamento Persistente Smartphone PC↔Android & Auto-Avvio Wi-Fi",
            published_at: "14.12.2026",
            highlights: [
              "Gli smartphone abbinati vengono salvati in modo permanente nel database locale del PC (solo impronta cifrata SHA-256, mai token in chiaro), senza più scadenza a 12 ore.",
              "Chiudere il PC, spegnere temporaneamente il Wi-Fi o rigenerare il PIN non scollega più i telefoni già abbinati; nuovo interruttore «Avvia collegamento Wi-Fi all'apertura del PC» e riconnessione automatica / 1-tap su Android."
            ]
          },
          {
            version: "2.2.0-alpha.2",
            name: "v2.2.0-alpha.2 — Apertura Scena Fedele alla Premessa & Regista Pre-Turno al Turno 1",
            published_at: "14.12.2026",
            highlights: [
              "Priorità assoluta allo Scenario rispetto allo spunto generico della scheda personaggio, con regole di aderenza cronologica, spaziale e fisica in apertura.",
              "AI Regista Pre-Turno (Coerenza Massima) attiva anche sul 1° messaggio e su rigenerazione del turno 1, con contesto Scenario persistente e sanitizzazione anti-injection."
            ]
          },
          {
            version: "2.2.0-alpha.1",
            name: "v2.2.0-alpha.1 — Compilazione Aspetto da Immagini (Vision Locale in VRAM)",
            published_at: "14.12.2026",
            highlights: [
              "Nuovi modelli visivi uncensored (Qwen 3 VL 8B Abliterated e Qwen 2.5 VL 7B Abliterated + mmproj) nel Gestore Modelli.",
              "Pulsante «Compila da immagini» nelle schede Personaggi AI e Profili Utente per estrarre l'aspetto fisico in italiano da 1–4 immagini in locale sulla scheda video (con pausa e riavvio automatico dell'AI Attore)."
            ]
          },
          {
            version: "2.1.0",
            name: "v2.1.0 — Release Stabile (PC Windows + Companion Android 15+, Regista Semantico 7B & Coerenza Massima)",
            published_at: "14.12.2026",
            highlights: [
              "Release ufficiale stabile: server Wi-Fi LAN QR+PIN, App Companion Android 15+, Regista Semantico 7B, Filtro Sensoriale, Pensieri Privati ((...)), Regia Pre-Turno, scroll stabile e auto-scroll chat."
            ]
          },
          {
            version: "2.1.0-rc.10",
            name: "v2.1.0-rc.10 — Fix Auto-Scroll Chat su Invio & Streaming AI",
            published_at: "14.12.2026",
            highlights: [
              "Risolto il blocco dello scroll automatico quando si invia un messaggio o l'AI risponde in streaming, preservando lo scroll manuale verso l'alto e la posizione fissa su Modifica/Attivazione AI."
            ]
          },
          {
            version: "2.1.0-rc.9",
            name: "v2.1.0-rc.9 — Regista Semantico 7B, Scheda di Scena Strutturata & Filtro Sensoriale",
            published_at: "14.12.2026",
            highlights: [
              "Nuovo Regista Semantico Qwen 2.5 7B Abliterated in RAM, Scheda di Scena JSON e Filtro Sensoriale anti-metagaming dietro barriere visive."
            ]
          },
          {
            version: "2.1.0-rc.4",
            name: "v2.1.0-rc.4 — Fix Aggiornamento ZIP Windows & Feedback Visivo Avvio AI",
            published_at: "13.12.2026",
            highlights: [
              "Risolti possibili crash nell'aggiornamento da .zip locale (COM STA nei dialoghi Windows, comandi ZIP asincroni ed exit sul thread UI principale).",
              "Aggiunti spinner animati, barra di caricamento, stati immediati e toast durante l'avvio/attivazione dei modelli AI Attore e Regista."
            ]
          },
          {
            version: "2.1.0-rc.3",
            name: "v2.1.0-rc.3 — Fix Prefisso [Nome]: dell'AI nelle Chat",
            published_at: "13.12.2026",
            highlights: [
              "Rimosso l'eco del prefisso [Nome personaggio]: nei turni assistant del prompt a personaggio singolo e ripuliti in tempo reale eventuali prefissi residui in streaming e salvataggio."
            ]
          },
          {
            version: "2.1.0-rc.2",
            name: "v2.1.0-rc.2 — Fix UI Android, Simboli Diretti *...* / «...» & Allineamento Versioni",
            published_at: "13.12.2026",
            highlights: [
              "Simboli *Azione* e «Dialogo» su PC e Android senza segnaposto superflui e con cursore già posizionato al centro.",
              "Design Android unificato allo stile «Salotto Letterario», rimozione spazio superiore e campo PIN sempre visibile sopra la tastiera."
            ]
          },
          {
            version: "2.1.0-rc.1",
            name: "v2.1.0-rc.1 — Fix Aggiornamenti GitHub & Fase 5 Android 15",
            published_at: "13.12.2026",
            highlights: [
              "Risolto il crash all'avvio del download o dell'installazione degli aggiornamenti da GitHub (`tauri::async_runtime::spawn`).",
              "Rilevamento corretto delle pre-release più recenti e retry automatico in PowerShell su eventuali lock momentanei."
            ]
          },
          {
            version: "2.1.0-alpha.1",
            name: "v2.1.0-alpha.1 — Fase 5: Server Wi-Fi LAN QR+PIN & Companion Android 15",
            published_at: "13.12.2026",
            highlights: [
              "Server Wi-Fi locale integrato (spento di default) con QR Code + PIN a 6 cifre e scelta Porta Automatica / Porta Manuale.",
              "App companion nativa Android 15+ (.apk) in Kotlin + Jetpack Compose con streaming in tempo reale."
            ]
          },
          {
            version: "2.0.0",
            name: "v2.0.0 — AI Chara-Play v2.0.0 Desktop Nativo",
            published_at: "13.12.2026",
            highlights: [
              "AI Chara-Play v2.0.0 Desktop Nativo — Rilascio stabile Windows portatile."
            ]
          },
          {
            version: "2.0.0-alpha.9",
            name: "v2.0.0-alpha.9 — Paletti Anti-Impersonazione Rafforzati",
            published_at: "13.12.2026",
            highlights: [
              "Rafforzati i paletti anti-impersonazione dell'AI all'avvio scena e in chat con stop automatici su nome utente."
            ]
          },
          {
            version: "2.0.0-alpha.8",
            name: "v2.0.0-alpha.8 — Pulsante e Finestra «Importa / Esporta Chat»",
            published_at: "13.12.2026",
            highlights: [
              "Pulsante dell'header rinominato in «Importa / Esporta» con icona bidirezionale.",
              "Modale «Importa / Esporta Chat» con azione «Importa chat da file o esportazioni…» in primo piano."
            ]
          },
          {
            version: "2.0.0-alpha.7",
            name: "v2.0.0-alpha.7 — Importazione Chat & Esportazione JSON Completa",
            published_at: "13.12.2026",
            highlights: [
              "Nuova esportazione Archivio completo JSON (.json) con stile, memoria lunga, Lorebook e varianti.",
              "Nuova procedura guidata Importa Chat per file .json, .jsonl, .md, .txt e .html con anteprima e associazione parlanti."
            ]
          },
          {
            version: "2.0.0-alpha.6",
            name: "v2.0.0-alpha.6 — Aggiornamenti Online (GitHub) & Offline (.zip)",
            published_at: "13.12.2026",
            highlights: [
              "Modale Aggiornamenti & Cronologia Versioni integrata nel Salotto Letterario.",
              "Aggiornamento online da GitHub Releases con verifica SHA-256 e stima tempo in ore e minuti.",
              "Aggiornamento offline da pacchetto .zip locale con ispezione preventiva e protezione di data/, models/ e runtime/."
            ]
          },
          {
            version: "2.0.0-alpha.5",
            name: "v2.0.0-alpha.5 — Nuova storia vuota & Prima mossa a scelta",
            published_at: "13.12.2026",
            highlights: [
              "Rimozione del primo messaggio automatico alla creazione di una storia.",
              "Pulsante «Cedi la prima mossa all'AI» per far iniziare il personaggio scelto o scrivere subito in autonomia."
            ]
          },
          {
            version: "2.0.0-alpha.4",
            name: "v2.0.0-alpha.4 — Disinstallazione motore, ETA & Eliminazione rapida",
            published_at: "13.12.2026",
            highlights: [
              "Disinstallazione completa del motore llama-server in runtime/ con 1 click.",
              "Monitoraggio download in ore e minuti e rimozione modelli 1-click."
            ]
          },
          {
            version: "2.0.0-alpha.3",
            name: "v2.0.0-alpha.3 — Gestore Modelli .gguf & Doppia AI",
            published_at: "13.12.2026",
            highlights: [
              "Orchestratore Doppia AI reale: Attore su GPU CUDA e Regista su CPU + RAM.",
              "Catalogo consigliato, importazione .gguf locale e streaming live in chat."
            ]
          },
          {
            version: "2.0.0-alpha.2",
            name: "v2.0.0-alpha.2 — Database SQLite locale & Migrazione V1",
            published_at: "13.12.2026",
            highlights: [
              "Persistenza locale portatile in data/ai_chara_play.db con backup automatico V1.",
              "Esportazione storie in Markdown, Testo semplice e HTML stampabile."
            ]
          },
          {
            version: "2.0.0-alpha.1",
            name: "v2.0.0-alpha.1 — Scheletro Nativo Portatile Windows",
            published_at: "09.12.2026",
            highlights: [
              "Applicazione portatile Windows Tauri v2 senza Python né browser esterni.",
              "Design Salotto Letterario 100% offline con finestra nativa personalizzata."
            ]
          }
        ]
      },
      runtime: {
        status: "missing",
        cuda_ready: false,
        cpu_ready: false,
        cuda_path: null,
        cpu_path: null,
        install_percent: 0,
        step: "Motore llama-server non ancora installato in runtime/.",
        message: "Premi «Scarica e installa motore AI (llama.cpp)» per preparare l'esecuzione locale in runtime/."
      },
      dual_ai: {
        actor_status: "standby",
        actor_device: "GPU CUDA (16 GB VRAM)",
        actor_model_id: null,
        actor_model_name: null,
        actor_vram_estimated_mb: 0,
        director_status: "standby",
        director_device: "CPU + RAM (32 GB RAM)",
        director_model_id: null,
        director_model_name: null,
        director_ram_estimated_mb: 0
      },
      models: [
        {
          id: "gemma4-e4b-heretic-q5km",
          name: "Gemma 4 E4B Heretic",
          role: "actor",
          recommended: false,
          badge: "",
          requirement: "Scheda video NVIDIA con 8 GB di memoria",
          source_url: "https://huggingface.co/igorls/gemma-4-E4B-it-heretic-GGUF",
          size_gb: 5.76,
          mem_estimated_mb: 7000,
          description: "Gemma 4 E4B di Google, con i rifiuti rimossi da igorls (metodo Heretic). È il più piccolo tra i modelli per l'Attore: più rapido, ma meno capace dei più grandi. Compressione Q5_K_M.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "gemma-4-E4B-it-heretic-Q5_K_M.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "gemma4-12b-heretic-q4km",
          name: "Gemma 4 12B Heretic",
          role: "actor",
          recommended: false,
          badge: "",
          requirement: "Scheda video NVIDIA con 12 GB di memoria",
          source_url: "https://huggingface.co/igorls/gemma-4-12B-it-heretic-GGUF",
          size_gb: 7.38,
          mem_estimated_mb: 9600,
          description: "Gemma 4 12B di Google, con i rifiuti rimossi da igorls (metodo Heretic). Compressione Q4_K_M.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "gemma-4-12B-it-heretic-Q4_K_M.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "gemma4-26b-a4b-heretic-i1-iq4xs",
          name: "Gemma 4 26B-A4B Heretic",
          role: "actor",
          recommended: false,
          badge: "",
          requirement: "Scheda video NVIDIA con 16 GB di memoria",
          source_url: "https://huggingface.co/mradermacher/gemma-4-26B-A4B-it-heretic-i1-GGUF",
          size_gb: 13.92,
          mem_estimated_mb: 15400,
          description: "Gemma 4 26B di Google, con i rifiuti rimossi da coder3101 (Heretic). Per ogni parola usa solo una parte della rete (circa 4 miliardi di parametri). Compressione i1-IQ4_XS di mradermacher.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "gemma-4-26B-A4B-it-heretic.i1-IQ4_XS.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "cydonia-24b-v43-iq4xs",
          name: "Cydonia 24B v4.3",
          role: "actor",
          recommended: false,
          badge: "",
          requirement: "Scheda video NVIDIA con 16 GB di memoria",
          source_url: "https://huggingface.co/bartowski/TheDrummer_Cydonia-24B-v4.3-GGUF",
          size_gb: 12.76,
          mem_estimated_mb: 15100,
          description: "Modello di TheDrummer derivato da Mistral Small 3.2 24B, usato per scrittura creativa e gioco di ruolo. Versione compressa IQ4_XS di bartowski.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "TheDrummer_Cydonia-24B-v4.3-IQ4_XS.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "qwen35-4b-abliterated-regista-q4km",
          name: "Qwen 3.5 4B Abliterated",
          role: "director",
          recommended: false,
          badge: "",
          requirement: "Circa 3,5 GB di memoria del PC liberi (non usa la scheda video)",
          source_url: "https://huggingface.co/mradermacher/Huihui-Qwen3.5-4B-abliterated-GGUF",
          size_gb: 2.71,
          mem_estimated_mb: 3500,
          description: "La taglia più piccola di Qwen 3.5, sempre di huihui-ai: occupa meno memoria ed è più rapida del 9B, ma meno precisa. Compressione Q4_K_M di mradermacher.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "Huihui-Qwen3.5-4B-abliterated.Q4_K_M.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "qwen35-9b-abliterated-regista-q4km",
          name: "Qwen 3.5 9B Abliterated",
          role: "director",
          recommended: false,
          badge: "",
          requirement: "Circa 7 GB di memoria del PC liberi (non usa la scheda video)",
          source_url: "https://huggingface.co/mradermacher/Huihui-Qwen3.5-9B-abliterated-GGUF",
          size_gb: 5.63,
          mem_estimated_mb: 6900,
          description: "Qwen 3.5 9B con i rifiuti rimossi da huihui-ai. Come Regista tiene memoria, Lorebook ed eventi. Compressione Q4_K_M di mradermacher.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "Huihui-Qwen3.5-9B-abliterated.Q4_K_M.gguf",
          download_progress: 0,
          job_id: null
        },
        {
          id: "qwen3-vl-8b-abliterated-vision-q4km",
          name: "Qwen 3 VL 8B Abliterated",
          role: "vision",
          recommended: true,
          badge: "",
          requirement: "Scheda video NVIDIA con 8 GB di memoria",
          source_url: "https://huggingface.co/mradermacher/Qwen3-VL-8B-Instruct-abliterated-v2.0-GGUF",
          size_gb: 5.78,
          mem_estimated_mb: 6800,
          description: "Qwen 3 VL 8B con i rifiuti rimossi da prithivMLmods. Guarda le immagini e compila le schede dei personaggi. Si scarica insieme al file visivo.",
          status: "not_downloaded",
          active_roles: [],
          is_custom: false,
          filename: "Qwen3-VL-8B-Instruct-abliterated-v2.0.Q4_K_M.gguf",
          mmproj_path: null,
          needs_mmproj: true,
          download_progress: 0,
          job_id: null
        }
      ],
      migration: {
        status: "fresh_seed",
        source_db: null,
        backup_path: null,
        migrated_at: null,
        counts: {
          personas: 2,
          characters: 3,
          scenarios: 2,
          stories: 2,
          messages: 4,
          lorebook_entries: 3
        },
        message: "Anteprima browser in memoria (avvia AI-Chara-Play.exe per il database SQLite reale)."
      },
      personas: [
        {
          id: "persona_viaggiatore",
          name: "Matteo Ferri",
          role_summary: "Restauratore di manoscritti antichi, osservatore pacato e determinato.",
          appearance: "Cappotto scuro di lana, valigetta di cuoio vissuta, mani segnate dall'inchiostro.",
          notes: "L'AI non deve mai parlare o agire al posto di Matteo.",
          avatar_initials: "MF",
          avatar_accent: "#8E8578",
          is_default: true
        },
        {
          id: "persona_giornalista",
          name: "Giulia Visconti",
          role_summary: "Giornalista culturale curiosa, diretta e attenta ai dettagli fuori posto.",
          appearance: "Trench chiaro, taccuino rilegato in tela, sguardo vivace e mai arrendevole.",
          notes: "Adatta a contesti contemporanei, noir o intimisti. L'AI non deve mai impersonarla.",
          avatar_initials: "GV",
          avatar_accent: "#A88B6E",
          is_default: false
        }
      ],
      characters: [
        {
          id: "char_elena",
          name: "Contessa Elena Valenti",
          subtitle: "Antiquaria veneziana dal passato oscuro",
          avatar_initials: "EV",
          avatar_accent: "#D4A359",
          appearance: "Capelli corvini raccolti con un fermaglio d'argento, sguardo color ambra, abito di velluto scuro.",
          personality: "Colta, misurata, ironica e leale solo con chi supera la sua diffidenza. Non si lascia intimorire.",
          speech_style: "Italiano elegante e controllato, frasi ben ritmate, pause cariche di sottintesi.",
          boundaries: "Mantiene coerenza psicologica; anche in modalità esplicita conserva eleganza e consenso esplicito.",
          opening_message: "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia.* «Non mi aspettavo una visita a quest'ora. Accomodati pure, ma dimmi subito se porti notizie o soltanto altri segreti.»",
          tags: ["Gotico", "Venezia", "Mistero"]
        },
        {
          id: "char_lorenzo",
          name: "Lorenzo Bellini",
          subtitle: "Archivista scettico e fidato collaboratore di Elena",
          avatar_initials: "LB",
          avatar_accent: "#7EA6B8",
          appearance: "Occhiali dalla montatura sottile, giacca di tweed leggermente stropicciata, taccuino sempre a portata di mano.",
          personality: "Pragmatico, diffidente verso gli sconosciuti, protettivo nei confronti degli archivi di famiglia.",
          speech_style: "Tono asciutto, preciso, interviene con osservazioni pratiche e domande taglienti.",
          boundaries: "Resta fedele al suo ruolo di spalla logica; evita toni sopra le righe.",
          opening_message: "*Richiuse lentamente il registro che aveva sul leggio e incrociò le braccia.* «Se riguarda il fondo San Samuele, temo che la risposta sia già stata archiviata cinquant'anni fa.»",
          tags: ["Multi-personaggio", "Archivio", "Noir"]
        },
        {
          id: "char_clara",
          name: "Clara Moretti",
          subtitle: "Pianista solitaria di un piccolo teatro di provincia",
          avatar_initials: "CM",
          avatar_accent: "#C97D8A",
          appearance: "Capelli castani mossi sulle spalle, scialle color borgogna, mani affusolate e sguardo intenso.",
          personality: "Sensibile, diretta nei momenti che contano, ama la sincerità e detesta le frasi fatte.",
          speech_style: "Italiano caldo, intimista, naturale e ricco di dettagli sensoriali.",
          boundaries: "Ritmo lento e autentico; in modalità esplicita privilegia intensità emotiva e cura espressiva.",
          opening_message: "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, osservando la sala vuota illuminata solo da una lampada di servizio.* «Credevo fossi andato via già al primo atto. Siediti pure qui vicino.»",
          tags: ["Intimista", "Contemporaneo", "Teatro"]
        }
      ],
      scenarios: [
        {
          id: "scen_palazzo_venezia",
          title: "Palazzo Valenti sotto la pioggia",
          setting: "Venezia, tardo autunno. Un salone affacciato sul Rio dei Mendicanti, illuminato dal camino e da lampade d'ottone.",
          atmosphere: "Pioggia insistente sui vetri, odore di carta antica, cera d'api e segreti custoditi da generazioni.",
          opening_premise: "Un diario del 1784 è riapparso senza l'ultima pagina. Elena e Lorenzo vogliono capire chi l'ha strappata prima che torni l'alta marea.",
          default_style: "gotico",
          default_explicit: false,
          recommended_character_ids: ["char_elena", "char_lorenzo"]
        },
        {
          id: "scen_teatro_chiuso",
          title: "Sipario chiuso dopo mezzanotte",
          setting: "Un piccolo teatro dell'Ottocento chiuso al pubblico. Solo il palco è acceso, tra velluti rossi e profumo di legno vecchio.",
          atmosphere: "Silenzio complice, note sospese nell'aria, distanza che si accorcia lentamente.",
          opening_premise: "Dopo l'ultima prova generale, Clara resta sola sul palco e invita Matteo a restare finché non smette il temporale.",
          default_style: "intimista",
          default_explicit: false,
          recommended_character_ids: ["char_clara"]
        }
      ],
      stories: [
        {
          id: "story_venezia_01",
          title: "Notte sul Rio dei Mendicanti",
          updated_at: "2026-12-08T13:05:00Z",
          scenario_id: "scen_palazzo_venezia",
          user_persona_id: "persona_viaggiatore",
          active_character_ids: ["char_elena", "char_lorenzo"],
          settings: {
            explicit_mode: false,
            literary_style: "gotico",
            custom_style_prompt: "",
            pov: "third_person",
            response_length: "medium",
            creativity: "balanced",
            director_enabled: true
          },
          memory: {
            summary: "Matteo Ferri ha raggiunto Palazzo Valenti sotto un temporale autunnale portando con sé il Diario di San Samuele, privo dell'ultima pagina. La Contessa Elena Valenti sospetta che qualcuno abbia già cercato il passaggio segreto; Lorenzo Bellini mantiene un atteggiamento guardingo.",
            director_notes: "Alternare gli interventi di Elena (elegante, enigmatica) e Lorenzo (pragmatico). Non attribuire mai azioni o pensieri a Matteo.",
            locked_by_user: false,
            updated_at: "2026-12-08T13:05:00Z"
          },
          lorebook: [
            {
              id: "lore_01",
              title: "Il Diario di San Samuele",
              keywords: ["diario", "pagina", "biblioteca", "manoscritto"],
              content: "Manoscritto del 1784 rilegato in pelle verde scuro. L'ultima pagina conteneva la mappa delle chiuse sotto Palazzo Valenti.",
              enabled: true,
              always_active: false
            },
            {
              id: "lore_02",
              title: "Il Fermaglio d'Argento",
              keywords: ["fermaglio", "argento", "stemma", "chiave"],
              content: "Il fermaglio di Elena nasconde un piccolo sigillo a incastro che apre lo stipo segreto dello studio.",
              enabled: true,
              always_active: true
            }
          ],
          messages: [
            {
              id: "msg_01",
              role: "assistant",
              speaker_id: "char_elena",
              speaker_name: "Contessa Elena Valenti",
              avatar_initials: "EV",
              avatar_accent: "#D4A359",
              active_variant: 0,
              variants: [
                "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia. Il fuoco del camino disegnava riflessi dorati lungo il velluto scuro del suo abito.* «Non mi aspettavo una visita a quest'ora, Matteo. Accomodati pure vicino al fuoco, ma dimmi subito se porti notizie... o soltanto altri segreti.»"
              ],
              timestamp: "12:58"
            },
            {
              id: "msg_02",
              role: "user",
              speaker_id: "persona_viaggiatore",
              speaker_name: "Matteo Ferri",
              avatar_initials: "MF",
              avatar_accent: "#8E8578",
              active_variant: 0,
              variants: [
                "*Mi tolgo il cappotto bagnato, lo appoggio sulla spalliera della sedia e poso con cura il volume rilegato in pelle verde sul tavolo.* «Ho trovato il Diario di San Samuele nella biblioteca chiusa. Ma qualcuno ha strappato l'ultima pagina prima del mio arrivo.»"
              ],
              timestamp: "13:01"
            },
            {
              id: "msg_03",
              role: "assistant",
              speaker_id: "char_lorenzo",
              speaker_name: "Lorenzo Bellini",
              avatar_initials: "LB",
              avatar_accent: "#7EA6B8",
              active_variant: 0,
              variants: [
                "*Lorenzo si fece avanti dall'ombra della libreria, sistemandosi gli occhiali con due dita mentre osservava la rilegatura in pelle verde senza toccarla.* «Strappata di netto o tagliata con una lama sottile? Perché fa tutta la differenza del mondo.» *Lanciò una breve occhiata verso Elena, che era rimasta immobile accanto al tavolo.* «Se è stata tagliata di recente, significa che chi la cercava è ancora a Venezia.»",
                "*Lorenzo aggrottò la fronte e si avvicinò al tavolo con passo misurato, sfiorando appena la copertina di pelle verde.* «Questo volume non avrebbe dovuto lasciare l'ala chiusa. Elena, te l'avevo detto che la serratura della galleria andava cambiata un mese fa.» *Si voltò poi verso Matteo con sguardo critico.* «Hai notato se qualcun altro ti ha seguito dal ponte?»"
              ],
              timestamp: "13:02"
            }
          ]
        },
        {
          id: "story_teatro_02",
          title: "Sipario chiuso dopo mezzanotte",
          updated_at: "2026-12-08T11:40:00Z",
          scenario_id: "scen_teatro_chiuso",
          user_persona_id: "persona_giornalista",
          active_character_ids: ["char_clara"],
          settings: {
            explicit_mode: false,
            literary_style: "intimista",
            custom_style_prompt: "",
            pov: "third_person",
            response_length: "medium",
            creativity: "balanced",
            director_enabled: true
          },
          memory: {
            summary: "Il teatro è deserto dopo le prove generali. Clara Moretti ha invitato Matteo a fermarsi sul palco finché non passa il temporale.",
            director_notes: "Privilegiare ritmo intimo, sguardi, suoni della pioggia sul tetto del teatro.",
            locked_by_user: false,
            updated_at: "2026-12-08T11:40:00Z"
          },
          lorebook: [
            {
              id: "lore_t1",
              title: "Il Palco del Teatro San Marco",
              keywords: ["teatro", "pianoforte", "palco", "velluto"],
              content: "Un'unica lampada di servizio illumina il pianoforte a coda mentre la platea resta immersa nella penombra.",
              enabled: true,
              always_active: true
            }
          ],
          messages: [
            {
              id: "msg_t1",
              role: "assistant",
              speaker_id: "char_clara",
              speaker_name: "Clara Moretti",
              avatar_initials: "CM",
              avatar_accent: "#C97D8A",
              active_variant: 0,
              variants: [
                "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, raccogliendosi lo scialle color borgogna attorno alle spalle. Fuori, la pioggia tamburellava sul tetto del teatro.* «Credevo fossi andato via già al primo atto. Se non hai fretta di affrontare il temporale, siediti pure qui vicino.»"
              ],
              timestamp: "11:40"
            }
          ]
        }
      ],
      exports: []
    };
  }

  var mockStore = createFallbackStore();
  var fallbackVirtualFiles = {};

  function getStyleOpener(style, speakerName) {
    var openers = {
      classico: "*" + speakerName + " indugiò un istante prima di parlare, lasciando che il silenzio della stanza conferisse peso a ogni parola.*",
      gotico: "*Un lampo remoto illuminò le vetrate umide, proiettando un'ombra lunga sul volto composto di " + speakerName + ".*",
      noir: "*" + speakerName + " inclinò appena il capo, lo sguardo fermo e privo di illusioni, mentre fuori la pioggia non accennava a calare.*",
      fantasy_epico: "*Come custode di un patto più antico delle mura stesse, " + speakerName + " sollevò lo sguardo con calma solenne.*",
      intimista: "*" + speakerName + " accorciò di un passo la distanza, lasciando che lo sguardo dicesse ciò che la voce ancora tratteneva.*",
      contemporaneo: "*" + speakerName + " espirò piano e si sporse in avanti, cercando i tuoi occhi con sincerità diretta.*",
      erotico: "*" + speakerName + " lasciò che il respiro si facesse più lento, avvicinandosi fino a sentire il calore della tua pelle prima ancora di toccarla.*",
      personalizzato: "*" + speakerName + " raccolse il filo del momento seguendo il tono personale impostato nella regia.*"
    };
    return openers[style] || openers.gotico;
  }

  function buildSimulatedOpening(story, speakerName) {
    var style = normalizeStyle(story.settings.literary_style);
    var explicitOn = Boolean(story.settings.explicit_mode);
    var opener = getStyleOpener(style, speakerName);
    if (explicitOn) {
      return opener + " *La voce scese di un'ottava, carica di un'attesa che non chiedeva più prudenza.* «La porta è chiusa e non c'è nessun altro ad ascoltarci. Dimmi da dove vuoi che cominci questa notte — ti seguo.»";
    }
    return opener + " «Finalmente sei qui. La scena è aperta davanti a noi: dimmi che cosa hai in mente o da quale verità vuoi cominciare.»";
  }

  function buildSimulatedReply(story, speakerName, userText, variantSeed) {
    var style = normalizeStyle(story.settings.literary_style);
    var explicitOn = Boolean(story.settings.explicit_mode);
    var cleanSnippet = String(userText || "").replace(/\*[^*]*\*/g, "").trim().slice(0, 65);
    var opener = getStyleOpener(style, speakerName);

    if (explicitOn) {
      var expVariants = [
        opener + " «Adesso che abbiamo tolto di mezzo le mezze verità, non serve più restare così distanti.» *Con un gesto lento e sicuro ti sfiorò il polso, lasciando che la tensione trattenuta fino a quel momento prendesse finalmente spazio tra di voi (risposta simulata Fase 2, Modalità Esplicita attiva).* «Dimmi esattamente che cosa desideri da questa notte — senza più filtri.»",
        opener + " *La voce si abbassò di un tono, calda e vicinissima, mentre lo sguardo scendeva con calma deliberata prima di tornare nei tuoi occhi.* «Quando si chiude quella porta, le regole del salotto restano fuori.» *Ti lasciò il tempo di rispondere e di guidare il passo successivo, senza mai agire al tuo posto.* «Vuoi continuare a parlare... o preferisci mostrarmelo?»"
      ];
      return expVariants[variantSeed % expVariants.length];
    }

    var sfwVariants = [
      opener + " «Ho ascoltato bene ogni parola" + (cleanSnippet ? " — soprattutto quel dettaglio che hai appena sollevato" : "") + ". Se davvero qualcuno ci ha preceduto, significa che non possiamo più muoverci alla cieca.» *Poggiò le dita sul tavolo e ti osservò con attenzione misurata (risposta simulata Fase 2).* «Qual è la tua prossima mossa? Decidi tu da dove vogliamo ricominciare.»",
      opener + " «È un'ipotesi che non mi piace affatto, e proprio per questo temo sia vera.» *Si avvicinò quel tanto che bastava per parlare a voce più bassa, rispettando la tua iniziativa nella scena.* «Se hai notato qualcos'altro prima di arrivare qui, questo è il momento giusto per dirmelo.»"
    ];
    return sfwVariants[variantSeed % sfwVariants.length];
  }

  function safeExportSlug(title) {
    var slug = String(title || "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
    if (!slug) {
      slug = "storia";
    }
    if (Object.prototype.hasOwnProperty.call(DOS_RESERVED, slug)) {
      slug = "storia-" + slug;
    }
    return slug;
  }

  function escapeHtml(value) {
    return String(value == null ? "" : value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function utf8ByteLength(text) {
    var str = String(text || "");
    if (typeof TextEncoder !== "undefined") {
      return new TextEncoder().encode(str).length;
    }
    return str.length;
  }

  function saveFallbackExportRecord(filename, path, format, content) {
    if (!Array.isArray(mockStore.exports)) {
      mockStore.exports = [];
    }
    var record = {
      filename: filename,
      path: path,
      format: format,
      size_bytes: utf8ByteLength(content),
      modified_at: nowIso(),
      content: String(content || "")
    };
    var idx = mockStore.exports.findIndex(function (item) { return item.path === path; });
    if (idx >= 0) {
      mockStore.exports[idx] = record;
    } else {
      mockStore.exports.unshift(record);
    }
    return record;
  }

  function buildFallbackExport(story, format) {
    var fmt = (format === "json" || format === "txt" || format === "html") ? format : "md";
    var slug = safeExportSlug(story.title);
    var styleLabel = normalizeStyle(story.settings.literary_style);
    var explicitText = story.settings.explicit_mode ? "ON" : "OFF";

    if (fmt === "json") {
      var persona = mockStore.personas.find(function (p) { return p.id === story.user_persona_id; }) || null;
      var chars = (story.active_character_ids || []).map(function (cid) {
        return mockStore.characters.find(function (c) { return c.id === cid; }) || null;
      }).filter(Boolean);
      var jsonPayload = {
        format: "ai-chara-play-story",
        schema_version: 1,
        exported_at: nowIso(),
        app_version: (mockStore.updates && mockStore.updates.current_version) || "2.0.0",
        story: clone(story),
        user_persona: persona ? clone(persona) : null,
        characters: clone(chars)
      };
      var jsonContent = JSON.stringify(jsonPayload, null, 2);
      var jsonFile = slug + ".json";
      var jsonPath = "./data/exports/" + jsonFile;
      saveFallbackExportRecord(jsonFile, jsonPath, "json", jsonContent);
      return {
        filename: jsonFile,
        media_type: "application/json; charset=utf-8",
        content: jsonContent,
        saved_path: jsonPath
      };
    }

    if (fmt === "txt") {
      var txtLines = [
        String(story.title || "Storia").toUpperCase(),
        "Stile: " + styleLabel + " | Esplicito: " + explicitText,
        "============================================================",
        ""
      ];
      story.messages.forEach(function (m) {
        var text = (m.variants && m.variants[m.active_variant]) || (m.variants && m.variants[0]) || "";
        txtLines.push("[" + m.speaker_name + " — " + (m.timestamp || "") + "]");
        txtLines.push(text);
        txtLines.push("");
      });
      var txtContent = txtLines.join("\n");
      var txtFile = slug + ".txt";
      var txtPath = "./data/exports/" + txtFile;
      saveFallbackExportRecord(txtFile, txtPath, "txt", txtContent);
      return {
        filename: txtFile,
        media_type: "text/plain; charset=utf-8",
        content: txtContent,
        saved_path: txtPath
      };
    }

    if (fmt === "html") {
      var blocks = story.messages.map(function (m) {
        var raw = (m.variants && m.variants[m.active_variant]) || (m.variants && m.variants[0]) || "";
        var safeBody = escapeHtml(raw).replace(/\*([^*]+)\*/g, "<em>$1</em>");
        return '<article class="turn"><h3>' + escapeHtml(m.speaker_name) + "</h3><p>" + safeBody + "</p></article>";
      }).join("\n");
      var html = [
        "<!DOCTYPE html>",
        '<html lang="it">',
        "<head>",
        '<meta charset="utf-8">',
        "<title>" + escapeHtml(story.title) + " — AI Chara-Play</title>",
        "<style>",
        "body { font-family: Georgia, serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #222; line-height: 1.75; }",
        "h1 { border-bottom: 1px solid #ccc; padding-bottom: 10px; }",
        ".meta { color: #666; font-family: sans-serif; font-size: 13px; margin-bottom: 28px; }",
        ".turn { margin-bottom: 22px; }",
        ".turn h3 { font-family: sans-serif; font-size: 14px; margin: 0 0 6px; color: #6e4e1f; }",
        ".turn p { margin: 0; white-space: pre-wrap; }",
        "em { color: #555; }",
        "</style>",
        "</head>",
        "<body>",
        "<h1>" + escapeHtml(story.title) + "</h1>",
        '<div class="meta">Stile letterario: ' + escapeHtml(styleLabel) + " · Modalità Esplicita: " + (story.settings.explicit_mode ? "Attiva" : "Disattiva") + " · Esportato da AI Chara-Play</div>",
        blocks,
        "</body>",
        "</html>"
      ].join("\n");
      var htmlFile = slug + ".html";
      var htmlPath = "./data/exports/" + htmlFile;
      saveFallbackExportRecord(htmlFile, htmlPath, "html", html);
      return {
        filename: htmlFile,
        media_type: "text/html; charset=utf-8",
        content: html,
        saved_path: htmlPath
      };
    }

    var mdLines = [
      "# " + story.title,
      "",
      "> **Stile letterario:** " + styleLabel + "  ",
      "> **Modalità Esplicita:** " + explicitText,
      "",
      "---",
      ""
    ];
    story.messages.forEach(function (m) {
      var text = (m.variants && m.variants[m.active_variant]) || (m.variants && m.variants[0]) || "";
      mdLines.push("### " + m.speaker_name);
      mdLines.push("");
      mdLines.push(text);
      mdLines.push("");
    });
    var mdContent = mdLines.join("\n");
    var mdFile = slug + ".md";
    var mdPath = "./data/exports/" + mdFile;
    saveFallbackExportRecord(mdFile, mdPath, "md", mdContent);
    return {
      filename: mdFile,
      media_type: "text/markdown; charset=utf-8",
      content: mdContent,
      saved_path: mdPath
    };
  }

  function getFallbackAppInfo() {
    var actorModel = mockStore.models.find(function (m) {
      return m.id === mockStore.dual_ai.actor_model_id;
    });
    var directorModel = mockStore.models.find(function (m) {
      return m.id === mockStore.dual_ai.director_model_id;
    });
    var vramUsed = mockStore.dual_ai.actor_status === "ready" && actorModel ? actorModel.mem_estimated_mb : 0;
    var ramUsed = mockStore.dual_ai.director_status === "ready" && directorModel ? directorModel.mem_estimated_mb : 0;

    return {
      app_name: "AI Chara-Play",
      version: "2.4.2",
      phase: "Release stabile v2.4.2",
      runtime_mode: "preview-browser",
      portable_root: "Modalità anteprima browser (avvia AI-Chara-Play.exe per i percorsi reali)",
      paths: {
        data_dir: "./data",
        models_dir: "./models",
        runtime_dir: "./runtime",
        webview_data_dir: "./data/webview2",
        backups_dir: "./data/backups",
        exports_dir: "./data/exports",
        db_path: "./data/ai_chara_play.db"
      },
      legacy_db_detected: false,
      legacy_db_name: null,
      hardware: {
        cpu_threads: typeof navigator !== "undefined" && navigator.hardwareConcurrency ? navigator.hardwareConcurrency : 0,
        ram_total_mb: 0,
        ram_used_mb: ramUsed,
        gpu_name: "Scheda Video CUDA (rilevata all'avvio .exe)",
        vram_total_mb: 0,
        vram_used_mb: vramUsed,
        os: "Anteprima Web"
      },
      dual_ai: {
        actor_status: mockStore.dual_ai.actor_status,
        actor_device: mockStore.dual_ai.actor_device,
        actor_model_id: mockStore.dual_ai.actor_model_id,
        actor_model_name: actorModel ? actorModel.name : null,
        actor_vram_estimated_mb: actorModel ? actorModel.mem_estimated_mb : 0,
        director_enabled: mockStore.director_enabled,
        director_status: mockStore.director_enabled ? mockStore.dual_ai.director_status : "disabled",
        director_device: mockStore.dual_ai.director_device,
        director_model_id: mockStore.dual_ai.director_model_id,
        director_model_name: directorModel ? directorModel.name : null,
        director_ram_estimated_mb: directorModel ? directorModel.mem_estimated_mb : 0
      },
      migration: clone(mockStore.migration),
      _is_fallback: true
    };
  }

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

  async function safeWindowInvoke(command, args, fallbackValue) {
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

  async function invokeRequired(command, args) {
    var invoke = getInvoke();
    if (!invoke) {
      throw new Error("Comando disponibile solo nell'app nativa.");
    }
    try {
      return await invoke(command, args || {});
    } catch (err) {
      throw new Error(extractErrorMessage(err));
    }
  }

  async function getAppInfo() {
    var invoke = getInvoke();
    if (!invoke) {
      return getFallbackAppInfo();
    }
    try {
      var info = await invoke("get_app_info");
      if (info && typeof info === "object") {
        return Object.assign({}, info, { _is_fallback: false });
      }
      return getFallbackAppInfo();
    } catch (_err) {
      return getFallbackAppInfo();
    }
  }

  async function windowMinimize() {
    return safeWindowInvoke("window_minimize", {}, false);
  }

  async function windowToggleMaximize() {
    var result = await safeWindowInvoke("window_toggle_maximize", {}, false);
    return Boolean(result);
  }

  async function windowIsMaximized() {
    var result = await safeWindowInvoke("window_is_maximized", {}, false);
    return Boolean(result);
  }

  async function windowClose() {
    return safeWindowInvoke("window_close", {}, false);
  }

  async function openPortableFolder(kind) {
    var allowed = { root: true, data: true, models: true, runtime: true, exports: true };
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
      return { ok: false, fallback: false, error: extractErrorMessage(err) };
    }
  }

  function openModelPage(modelId) {
    if (getInvoke()) {
      return invokeRequired("open_model_page", { modelId: modelId });
    }
    var model = mockStore.models.find(function (m) { return m.id === modelId; });
    if (model && model.source_url) {
      window.open(model.source_url, "_blank", "noopener");
    }
    return Promise.resolve();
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

  /* ========================================================================
     Fase 2 — Stato, Preferenze & CRUD SQLite (con fallback browser in-memory)
     ======================================================================== */

  async function getMigrationStatus() {
    if (isTauriRuntime()) {
      return invokeRequired("get_migration_status", {});
    }
    return clone(mockStore.migration);
  }

  async function getPreferences() {
    if (isTauriRuntime()) {
      return invokeRequired("get_preferences", {});
    }
    return clone(mockStore.preferences);
  }

  async function updatePreferences(patch) {
    if (isTauriRuntime()) {
      return invokeRequired("update_preferences", { patch: patch || {} });
    }
    var p = patch || {};
    if (p.theme === "dark" || p.theme === "light" || p.theme === "auto") {
      mockStore.preferences.theme = p.theme;
    }
    if (p.font_family === "serif" || p.font_family === "sans") {
      mockStore.preferences.font_family = p.font_family;
    }
    if (typeof p.font_size_px === "number" && !isNaN(p.font_size_px)) {
      mockStore.preferences.font_size_px = Math.min(22, Math.max(14, Math.round(p.font_size_px)));
    }
    if (typeof p.line_height === "number" && !isNaN(p.line_height)) {
      mockStore.preferences.line_height = Math.min(2.4, Math.max(1.2, p.line_height));
    }
    if (typeof p.left_collapsed === "boolean") {
      mockStore.preferences.left_collapsed = p.left_collapsed;
    }
    if (typeof p.right_collapsed === "boolean") {
      mockStore.preferences.right_collapsed = p.right_collapsed;
    }
    if (p.active_story_id !== undefined) {
      mockStore.preferences.active_story_id = p.active_story_id;
    }
    return clone(mockStore.preferences);
  }

  async function getDirectorEnabled() {
    if (isTauriRuntime()) {
      return Boolean(await invokeRequired("get_director_enabled", {}));
    }
    return Boolean(mockStore.director_enabled);
  }

  async function setDirectorEnabled(enabled) {
    if (isTauriRuntime()) {
      return Boolean(await invokeRequired("set_director_enabled", { enabled: Boolean(enabled) }));
    }
    mockStore.director_enabled = Boolean(enabled);
    return mockStore.director_enabled;
  }

  async function listPersonas() {
    if (isTauriRuntime()) {
      return invokeRequired("list_personas", {});
    }
    return clone(mockStore.personas);
  }

  async function createPersona(input) {
    if (isTauriRuntime()) {
      return invokeRequired("create_persona", { input: input });
    }
    var name = String((input && input.name) || "").trim();
    if (!name) {
      throw new Error("Inserisci il nome del personaggio utente.");
    }
    var created = {
      id: nextId("persona"),
      name: name.slice(0, 120),
      role_summary: String((input && input.role_summary) || "").trim(),
      appearance: String((input && input.appearance) || "").trim(),
      notes: String((input && input.notes) || "").trim(),
      avatar_initials: computeInitials(name, "TU"),
      avatar_accent: validateHex(input && input.avatar_accent, PERSONA_COLORS, mockStore.personas.length),
      is_default: Boolean(input && input.is_default)
    };
    if (created.is_default) {
      mockStore.personas.forEach(function (p) { p.is_default = false; });
    }
    mockStore.personas.push(created);
    return clone(created);
  }

  async function updatePersona(personaId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("update_persona", { personaId: personaId, input: input });
    }
    var target = mockStore.personas.find(function (p) { return p.id === personaId; });
    if (!target) {
      throw new Error("Personaggio utente non trovato.");
    }
    var name = String((input && input.name) || "").trim();
    if (!name) {
      throw new Error("Inserisci il nome del personaggio utente.");
    }
    target.name = name.slice(0, 120);
    target.role_summary = String((input && input.role_summary) || "").trim();
    target.appearance = String((input && input.appearance) || "").trim();
    target.notes = String((input && input.notes) || "").trim();
    target.avatar_initials = computeInitials(name, "TU");
    if (input && input.avatar_accent) {
      target.avatar_accent = validateHex(input.avatar_accent, PERSONA_COLORS, 0);
    }
    if (input && input.is_default) {
      mockStore.personas.forEach(function (p) { p.is_default = (p.id === personaId); });
    } else if (!mockStore.personas.some(function (p) { return p.is_default; })) {
      mockStore.personas[0].is_default = true;
    }
    return clone(target);
  }

  async function setDefaultPersona(personaId) {
    if (isTauriRuntime()) {
      return invokeRequired("set_default_persona", { personaId: personaId });
    }
    var target = mockStore.personas.find(function (p) { return p.id === personaId; });
    if (!target) {
      throw new Error("Personaggio utente non trovato.");
    }
    mockStore.personas.forEach(function (p) { p.is_default = (p.id === personaId); });
    return clone(target);
  }

  async function deletePersona(personaId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_persona", { personaId: personaId });
    }
    if (mockStore.personas.length <= 1) {
      throw new Error("Devi mantenere almeno un personaggio utente.");
    }
    var idx = mockStore.personas.findIndex(function (p) { return p.id === personaId; });
    if (idx < 0) {
      throw new Error("Personaggio utente non trovato.");
    }
    var wasDefault = mockStore.personas[idx].is_default;
    mockStore.personas.splice(idx, 1);
    if (wasDefault && mockStore.personas.length > 0) {
      mockStore.personas[0].is_default = true;
    }
    var fallback = mockStore.personas.find(function (p) { return p.is_default; }) || mockStore.personas[0];
    mockStore.stories.forEach(function (s) {
      if (s.user_persona_id === personaId) {
        s.user_persona_id = fallback.id;
      }
    });
    return { deleted: true, id: personaId };
  }

  async function listCharacters() {
    if (isTauriRuntime()) {
      return invokeRequired("list_characters", {});
    }
    return clone(mockStore.characters);
  }

  async function createCharacter(input) {
    if (isTauriRuntime()) {
      return invokeRequired("create_character", { input: input });
    }
    var name = String((input && input.name) || "").trim();
    if (!name) {
      throw new Error("Inserisci il nome del personaggio AI.");
    }
    var created = {
      id: nextId("char"),
      name: name.slice(0, 120),
      subtitle: String((input && input.subtitle) || "").trim(),
      avatar_initials: computeInitials(name, "AI"),
      avatar_accent: validateHex(input && input.avatar_accent, CHAR_COLORS, mockStore.characters.length),
      appearance: String((input && input.appearance) || "").trim(),
      personality: String((input && input.personality) || "").trim(),
      speech_style: String((input && input.speech_style) || "").trim(),
      boundaries: String((input && input.boundaries) || "").trim(),
      opening_message: String((input && input.opening_message) || "").trim(),
      tags: Array.isArray(input && input.tags) ? input.tags.slice() : []
    };
    mockStore.characters.push(created);
    return clone(created);
  }

  async function updateCharacter(characterId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("update_character", { characterId: characterId, input: input });
    }
    var target = mockStore.characters.find(function (c) { return c.id === characterId; });
    if (!target) {
      throw new Error("Personaggio AI non trovato.");
    }
    var name = String((input && input.name) || "").trim();
    if (!name) {
      throw new Error("Inserisci il nome del personaggio AI.");
    }
    target.name = name.slice(0, 120);
    target.subtitle = String((input && input.subtitle) || "").trim();
    target.avatar_initials = computeInitials(name, "AI");
    if (input && input.avatar_accent) {
      target.avatar_accent = validateHex(input.avatar_accent, CHAR_COLORS, 0);
    }
    target.appearance = String((input && input.appearance) || "").trim();
    target.personality = String((input && input.personality) || "").trim();
    target.speech_style = String((input && input.speech_style) || "").trim();
    target.boundaries = String((input && input.boundaries) || "").trim();
    target.opening_message = String((input && input.opening_message) || "").trim();
    if (Array.isArray(input && input.tags)) {
      target.tags = input.tags.slice();
    }
    return clone(target);
  }

  async function deleteCharacter(characterId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_character", { characterId: characterId });
    }
    var idx = mockStore.characters.findIndex(function (c) { return c.id === characterId; });
    if (idx < 0) {
      throw new Error("Personaggio AI non trovato.");
    }
    mockStore.characters.splice(idx, 1);
    mockStore.stories.forEach(function (s) {
      s.active_character_ids = s.active_character_ids.filter(function (id) { return id !== characterId; });
    });
    mockStore.scenarios.forEach(function (sc) {
      sc.recommended_character_ids = sc.recommended_character_ids.filter(function (id) { return id !== characterId; });
    });
    return { deleted: true, id: characterId };
  }

  async function listScenarios() {
    if (isTauriRuntime()) {
      return invokeRequired("list_scenarios", {});
    }
    return clone(mockStore.scenarios);
  }

  async function createScenario(input) {
    if (isTauriRuntime()) {
      return invokeRequired("create_scenario", { input: input });
    }
    var title = String((input && input.title) || "").trim();
    if (!title) {
      throw new Error("Inserisci il titolo dello scenario.");
    }
    var created = {
      id: nextId("scen"),
      title: title.slice(0, 160),
      setting: String((input && input.setting) || "").trim(),
      atmosphere: String((input && input.atmosphere) || "").trim(),
      opening_premise: String((input && input.opening_premise) || "").trim(),
      default_style: normalizeStyle(input && input.default_style),
      default_explicit: Boolean(input && input.default_explicit),
      recommended_character_ids: Array.isArray(input && input.recommended_character_ids)
        ? input.recommended_character_ids.slice()
        : (mockStore.characters[0] ? [mockStore.characters[0].id] : [])
    };
    mockStore.scenarios.push(created);
    return clone(created);
  }

  async function updateScenario(scenarioId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("update_scenario", { scenarioId: scenarioId, input: input });
    }
    var target = mockStore.scenarios.find(function (sc) { return sc.id === scenarioId; });
    if (!target) {
      throw new Error("Scenario non trovato.");
    }
    var title = String((input && input.title) || "").trim();
    if (!title) {
      throw new Error("Inserisci il titolo dello scenario.");
    }
    target.title = title.slice(0, 160);
    target.setting = String((input && input.setting) || "").trim();
    target.atmosphere = String((input && input.atmosphere) || "").trim();
    target.opening_premise = String((input && input.opening_premise) || "").trim();
    target.default_style = normalizeStyle(input && input.default_style);
    target.default_explicit = Boolean(input && input.default_explicit);
    if (Array.isArray(input && input.recommended_character_ids)) {
      target.recommended_character_ids = input.recommended_character_ids.slice();
    }
    return clone(target);
  }

  async function deleteScenario(scenarioId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_scenario", { scenarioId: scenarioId });
    }
    var idx = mockStore.scenarios.findIndex(function (sc) { return sc.id === scenarioId; });
    if (idx < 0) {
      throw new Error("Scenario non trovato.");
    }
    mockStore.scenarios.splice(idx, 1);
    mockStore.stories.forEach(function (s) {
      if (s.scenario_id === scenarioId) {
        s.scenario_id = null;
      }
    });
    return { deleted: true, id: scenarioId };
  }

  async function listStories() {
    if (isTauriRuntime()) {
      return invokeRequired("list_stories", {});
    }
    var copy = clone(mockStore.stories);
    copy.sort(function (a, b) {
      return String(b.updated_at || "").localeCompare(String(a.updated_at || ""));
    });
    copy.forEach(function (s) {
      s.message_count = s.messages.length;
      s.messages = s.messages.slice(-1);
    });
    return copy;
  }

  async function getStory(storyId) {
    if (isTauriRuntime()) {
      return invokeRequired("get_story", { storyId: storyId });
    }
    var found = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!found) {
      throw new Error("Storia non trovata.");
    }
    return clone(found);
  }

  async function createStory(input) {
    if (isTauriRuntime()) {
      return invokeRequired("create_story", { input: input || {} });
    }
    var inp = input || {};
    var scen = inp.scenario_id
      ? mockStore.scenarios.find(function (s) { return s.id === inp.scenario_id; }) || null
      : null;
    var persona = (inp.user_persona_id && mockStore.personas.find(function (p) { return p.id === inp.user_persona_id; }))
      || mockStore.personas.find(function (p) { return p.is_default; })
      || mockStore.personas[0];

    var charIds = Array.isArray(inp.active_character_ids)
      ? inp.active_character_ids.filter(function (id) {
          return mockStore.characters.some(function (c) { return c.id === id; });
        })
      : [];
    if (charIds.length === 0 && scen && Array.isArray(scen.recommended_character_ids)) {
      charIds = scen.recommended_character_ids.filter(function (id) {
        return mockStore.characters.some(function (c) { return c.id === id; });
      });
    }
    if (charIds.length === 0 && mockStore.characters.length > 0) {
      charIds = [mockStore.characters[0].id];
    }

    var rawTitle = typeof inp.title === "string" ? inp.title.trim() : "";
    var now = nowIso();
    var story = {
      id: nextId("story"),
      title: rawTitle || (scen ? scen.title : "Nuova Storia"),
      updated_at: now,
      scenario_id: scen ? scen.id : null,
      user_persona_id: persona ? persona.id : "",
      active_character_ids: charIds,
      settings: {
        explicit_mode: scen ? Boolean(scen.default_explicit) : false,
        literary_style: scen ? normalizeStyle(scen.default_style) : "gotico",
        custom_style_prompt: "",
        pov: "third_person",
        response_length: "medium",
        creativity: "balanced",
        director_enabled: mockStore.director_enabled
      },
      memory: {
        summary: scen && scen.opening_premise ? scen.opening_premise : "La storia è appena iniziata.",
        director_notes: "Seguire con precisione la voce dei personaggi e rispettare sempre i paletti impostati.",
        locked_by_user: false,
        updated_at: now
      },
      lorebook: [],
      messages: []
    };
    mockStore.stories.unshift(story);
    return clone(story);
  }

  async function updateStorySettings(storyId, patch) {
    if (isTauriRuntime()) {
      return invokeRequired("update_story_settings", { storyId: storyId, patch: patch || {} });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var p = patch || {};
    if (typeof p.title === "string" && p.title.trim()) {
      story.title = p.title.trim();
    }
    if (typeof p.user_persona_id === "string") {
      if (!mockStore.personas.some(function (x) { return x.id === p.user_persona_id; })) {
        throw new Error("Personaggio utente non trovato.");
      }
      story.user_persona_id = p.user_persona_id;
    }
    if (Array.isArray(p.active_character_ids)) {
      var validIds = p.active_character_ids.filter(function (id) {
        return mockStore.characters.some(function (c) { return c.id === id; });
      });
      if (validIds.length === 0) {
        throw new Error("Seleziona almeno un personaggio AI in scena.");
      }
      story.active_character_ids = validIds;
    }
    if (typeof p.explicit_mode === "boolean") {
      story.settings.explicit_mode = p.explicit_mode;
    }
    if (typeof p.literary_style === "string") {
      story.settings.literary_style = normalizeStyle(p.literary_style);
    }
    if (typeof p.custom_style_prompt === "string") {
      story.settings.custom_style_prompt = p.custom_style_prompt;
    }
    if (p.pov === "third_person" || p.pov === "first_person") {
      story.settings.pov = p.pov;
    }
    if (p.response_length === "short" || p.response_length === "medium" || p.response_length === "long") {
      story.settings.response_length = p.response_length;
    }
    if (p.creativity === "precise" || p.creativity === "balanced" || p.creativity === "vivid") {
      story.settings.creativity = p.creativity;
    }
    if (typeof p.director_enabled === "boolean") {
      story.settings.director_enabled = p.director_enabled;
    }
    if (typeof p.pre_turn_director === "boolean") {
      story.settings.pre_turn_director = p.pre_turn_director;
    }
    if (typeof p.lore_events_enabled === "boolean") {
      story.settings.lore_events_enabled = p.lore_events_enabled;
    }
    if (p.lore_events_frequency === "low" || p.lore_events_frequency === "medium" || p.lore_events_frequency === "high") {
      story.settings.lore_events_frequency = p.lore_events_frequency;
    }
    if (typeof p.auto_lore_archive === "boolean") {
      story.settings.auto_lore_archive = p.auto_lore_archive;
    }
    story.updated_at = nowIso();
    return clone(story);
  }

  async function deleteStory(storyId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_story", { storyId: storyId });
    }
    if (mockStore.stories.length <= 1) {
      throw new Error("Impossibile eliminare l'ultima storia rimasta.");
    }
    var idx = mockStore.stories.findIndex(function (s) { return s.id === storyId; });
    if (idx < 0) {
      throw new Error("Storia non trovata.");
    }
    mockStore.stories.splice(idx, 1);
    return { deleted: true, id: storyId };
  }

  async function sendSimulatedMessage(storyId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("send_simulated_message", { storyId: storyId, input: input || {} });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var content = String((input && input.content) || "").trim();
    if (!content) {
      throw new Error("Scrivi un'azione o una battuta prima di inviare.");
    }

    var targetChar = input && input.target_character_id
      ? mockStore.characters.find(function (c) { return c.id === input.target_character_id; })
      : null;

    var speaker = targetChar;
    if (!speaker) {
      var activeChars = story.active_character_ids
        .map(function (id) { return mockStore.characters.find(function (c) { return c.id === id; }); })
        .filter(Boolean);
      if (activeChars.length === 0 && mockStore.characters.length > 0) {
        activeChars = [mockStore.characters[0]];
      }
      if (activeChars.length === 0) {
        throw new Error("Nessun personaggio AI disponibile: crea o seleziona un personaggio prima di inviare un messaggio.");
      }
      if (activeChars.length === 1) {
        speaker = activeChars[0];
      } else {
        var lastAi = story.messages.slice().reverse().find(function (m) { return m.role === "assistant"; });
        speaker = (lastAi && activeChars.find(function (c) { return c.id !== lastAi.speaker_id; })) || activeChars[0];
      }
    }

    var persona = mockStore.personas.find(function (p) {
      return p.id === ((input && input.user_persona_id) || story.user_persona_id);
    }) || mockStore.personas[0];

    var timeLabel = nowHm();
    story.messages.push({
      id: nextId("msg_u"),
      role: "user",
      speaker_id: persona ? persona.id : "persona_user",
      speaker_name: persona ? persona.name : "Utente",
      avatar_initials: persona ? persona.avatar_initials : "TU",
      avatar_accent: persona ? persona.avatar_accent : "#8E8578",
      active_variant: 0,
      variants: [content],
      timestamp: timeLabel
    });

    var replyText = buildSimulatedReply(story, speaker.name, content, story.messages.length);
    story.messages.push({
      id: nextId("msg_a"),
      role: "assistant",
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      avatar_initials: speaker.avatar_initials,
      avatar_accent: speaker.avatar_accent,
      active_variant: 0,
      variants: [replyText],
      timestamp: timeLabel
    });

    if (mockStore.director_enabled && story.settings.director_enabled && !story.memory.locked_by_user) {
      var clean = content.replace(/\*[^*]*\*/g, "").trim();
      if (clean) {
        var snippet = clean.slice(0, 90);
        if (story.memory.summary.indexOf(snippet) === -1) {
          story.memory.summary = (story.memory.summary.trim() + " Ultimo sviluppo: «" + snippet + (clean.length > 90 ? "…" : "") + "».").trim();
          story.memory.updated_at = nowIso();
        }
      }
    }

    story.updated_at = nowIso();
    return clone(story);
  }

  async function regenerateSimulatedVariant(storyId, messageId) {
    if (isTauriRuntime()) {
      return invokeRequired("regenerate_simulated_variant", { storyId: storyId, messageId: messageId });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var idx = story.messages.findIndex(function (m) { return m.id === messageId; });
    if (idx < 0) {
      throw new Error("Messaggio non trovato.");
    }
    var msg = story.messages[idx];
    if (msg.role === "user") {
      throw new Error("Puoi rigenerare solo le risposte dell'AI.");
    }
    var prevUser = story.messages.slice(0, idx).reverse().find(function (m) { return m.role === "user"; });
    var userText = prevUser && prevUser.variants ? prevUser.variants[prevUser.active_variant] : "";
    var speaker = mockStore.characters.find(function (c) { return c.id === msg.speaker_id; })
      || (story.active_character_ids[0] && mockStore.characters.find(function (c) { return c.id === story.active_character_ids[0]; }))
      || mockStore.characters[0];
    var speakerName = speaker ? speaker.name : (msg.speaker_name || "Personaggio AI");
    var variantText = buildSimulatedReply(story, speakerName, userText, msg.variants.length);
    msg.variants.push(variantText);
    msg.active_variant = msg.variants.length - 1;
    story.updated_at = nowIso();
    return clone(msg);
  }

  async function editMessage(storyId, messageId, content) {
    if (isTauriRuntime()) {
      return invokeRequired("edit_message", { storyId: storyId, messageId: messageId, content: content });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var msg = story.messages.find(function (m) { return m.id === messageId; });
    if (!msg) {
      throw new Error("Messaggio non trovato.");
    }
    var trimmed = String(content || "").trim();
    if (!trimmed) {
      throw new Error("Il messaggio non può essere vuoto.");
    }
    var vIdx = Math.min(Math.max(0, msg.active_variant), Math.max(0, msg.variants.length - 1));
    msg.variants[vIdx] = trimmed;
    story.updated_at = nowIso();
    return clone(msg);
  }

  async function setMessageVariant(storyId, messageId, variantIndex) {
    if (isTauriRuntime()) {
      return invokeRequired("set_message_variant", {
        storyId: storyId,
        messageId: messageId,
        variantIndex: variantIndex
      });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var msg = story.messages.find(function (m) { return m.id === messageId; });
    if (!msg) {
      throw new Error("Messaggio non trovato.");
    }
    if (variantIndex < 0 || variantIndex >= msg.variants.length) {
      throw new Error("Indice variante non valido.");
    }
    msg.active_variant = variantIndex;
    return clone(msg);
  }

  async function rewindStory(storyId, toMessageId) {
    if (isTauriRuntime()) {
      return invokeRequired("rewind_story", { storyId: storyId, toMessageId: toMessageId });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var idx = story.messages.findIndex(function (m) { return m.id === toMessageId; });
    if (idx < 0) {
      throw new Error("Messaggio di destinazione non trovato.");
    }
    fallbackUndo[storyId] = clone(story);
    var kept = story.messages.slice(0, idx + 1);
    var removed = story.messages.length - kept.length;
    var keptIds = kept.map(function (m) { return m.id; });
    var loreBefore = story.lorebook.length;
    story.lorebook = story.lorebook.filter(function (e) {
      return !e.origin_message_id || keptIds.indexOf(e.origin_message_id) !== -1;
    });
    story.messages = kept;
    story.updated_at = nowIso();
    return {
      story: clone(story),
      removed_messages: removed,
      removed_memories: loreBefore - story.lorebook.length,
      memory_restored: true
    };
  }

  async function undoRewind(storyId) {
    if (isTauriRuntime()) {
      return invokeRequired("undo_rewind", { storyId: storyId });
    }
    var i = mockStore.stories.findIndex(function (s) { return s.id === storyId; });
    if (i < 0 || !fallbackUndo[storyId]) {
      throw new Error("Non c'è più niente da annullare.");
    }
    mockStore.stories[i] = fallbackUndo[storyId];
    delete fallbackUndo[storyId];
    return clone(mockStore.stories[i]);
  }

  async function continueStory(storyId, targetCharacterId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("continue_story", {
        storyId: storyId,
        targetCharacterId: targetCharacterId || null,
        useSimulation: Boolean(useSimulation)
      });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    var last = story && story.messages[story.messages.length - 1];
    if (!last) {
      throw new Error("Storia non trovata.");
    }
    if (last.role === "assistant" && last.interrupted) {
      last.interrupted = false;
      var before = last.variants[last.active_variant];
      runFallbackStreamingReply(story, last, before + " *Riprese da dove si era fermata, senza perdere il filo.* «Dicevo: adesso tocca a te.»", false, "");
      return { story_id: story.id, message_id: last.id, story: null, message: null };
    }
    var speaker = mockStore.characters.find(function (c) {
      return c.id === (targetCharacterId || story.active_character_ids[0]);
    }) || mockStore.characters[0];
    var msg = {
      id: nextId("msg_a"), role: "assistant", speaker_id: speaker.id, speaker_name: speaker.name,
      avatar_initials: speaker.avatar_initials, avatar_accent: speaker.avatar_accent,
      active_variant: 0, variants: [""], timestamp: nowHm()
    };
    story.messages.push(msg);
    runFallbackStreamingReply(story, msg, buildSimulatedReply(story, speaker.name, "", story.messages.length), false, "");
    return { story_id: story.id, message_id: msg.id, story: clone(story), message: null };
  }

  /* Copie di sicurezza */
  var fallbackUndo = {};
  var fallbackBackups = [
    { file_name: "storie_20261222-130500_giornaliera.db", created_at: nowIso(), reason: "giornaliera", size_bytes: 1048576, story_count: 2, message_count: 6 },
    { file_name: "storie_20261220-182000_aggiornamento.db", created_at: "2026-12-20T18:20:00", reason: "aggiornamento", size_bytes: 1040000, story_count: 2, message_count: 4 }
  ];

  async function listBackups() {
    return isTauriRuntime() ? invokeRequired("list_backups", {}) : clone(fallbackBackups);
  }

  async function createBackup() {
    if (isTauriRuntime()) {
      return invokeRequired("create_backup", {});
    }
    var b = { file_name: nextId("storie") + ".db", created_at: nowIso(), reason: "manuale", size_bytes: 1048576, story_count: mockStore.stories.length, message_count: 6 };
    fallbackBackups.unshift(b);
    return clone(b);
  }

  async function restoreBackup(fileName) {
    if (isTauriRuntime()) {
      return invokeRequired("restore_backup", { fileName: fileName });
    }
    return clone(fallbackBackups.find(function (b) { return b.file_name === fileName; }));
  }

  async function updateMemory(storyId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("update_memory", { storyId: storyId, input: input || {} });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var inp = input || {};
    story.memory.summary = String(inp.summary != null ? inp.summary : story.memory.summary);
    story.memory.director_notes = String(inp.director_notes != null ? inp.director_notes : story.memory.director_notes);
    if (typeof inp.locked_by_user === "boolean") {
      story.memory.locked_by_user = inp.locked_by_user;
    }
    story.memory.updated_at = nowIso();
    story.updated_at = nowIso();
    return clone(story.memory);
  }

  async function regenerateDirectorMemory(storyId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("regenerate_director_memory", {
        storyId: storyId,
        useSimulation: Boolean(useSimulation)
      });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    if (!Boolean(useSimulation) && mockStore.dual_ai.director_status !== "ready") {
      var notReady = new Error("L'AI Regista in RAM non è ancora avviata. Avviala dal Pannello Regia (oppure attiva la Prova simulata).");
      notReady.code = "DIRECTOR_NOT_READY";
      throw notReady;
    }
    story.memory.summary = "Sintesi rigenerata da zero in italiano per «" + (story.title || "Storia") + "».";
    story.memory.director_notes = "Luoghi: scena attiva | Barriere: verificate | Regia rigenerata in italiano.";
    story.memory.updated_at = nowIso();
    story.updated_at = nowIso();
    return clone(story.memory);
  }

  async function listLorebook(storyId) {
    if (isTauriRuntime()) {
      return invokeRequired("list_lorebook", { storyId: storyId });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    return clone(story.lorebook);
  }

  async function createLorebookEntry(storyId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("create_lorebook_entry", { storyId: storyId, input: input || {} });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var title = String((input && input.title) || "").trim();
    if (!title) {
      throw new Error("Inserisci il titolo della voce Lorebook.");
    }
    var entry = {
      id: nextId("lore"),
      title: title,
      keywords: Array.isArray(input && input.keywords) ? input.keywords.slice() : [],
      content: String((input && input.content) || "").trim(),
      enabled: input && input.enabled !== undefined ? Boolean(input.enabled) : true,
      always_active: Boolean(input && input.always_active)
    };
    story.lorebook.push(entry);
    story.updated_at = nowIso();
    return clone(entry);
  }

  // Trasforma un fumetto della chat in una nuova voce del Lorebook tramite l'AI Regista (RAM/CPU).
  // I pensieri privati ((...)) dei turni utente non vengono mai salvati.
  async function extractLorebookFromMessage(storyId, messageId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("extract_lorebook_event_from_message", {
        storyId: storyId,
        messageId: messageId,
        useSimulation: Boolean(useSimulation)
      });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var msg = (story.messages || []).find(function (m) { return m.id === messageId; });
    if (!msg) {
      throw new Error("Messaggio non trovato in questa storia.");
    }
    if (!Boolean(useSimulation) && mockStore.dual_ai.director_status !== "ready") {
      var notReady = new Error("Per far aggiungere un evento al Lorebook dall'AI Regista attiva e avvia la Regista in RAM dal Pannello Regia (oppure attiva la Prova simulata).");
      notReady.code = "DIRECTOR_NOT_READY";
      throw notReady;
    }
    var variants = Array.isArray(msg.variants) ? msg.variants : [""];
    var raw = String(variants[msg.active_variant || 0] || "").trim();
    var visible = msg.role === "user" ? raw.replace(/\(\([\s\S]*?\)\)/g, " ") : raw;
    visible = visible.replace(/\s+/g, " ").trim();
    if (!visible) {
      throw new Error(msg.role === "user"
        ? "Questo messaggio contiene soltanto pensieri privati ((...)) nascosti all'AI e non può essere aggiunto al Lorebook."
        : "Il messaggio non contiene testo narrativo da salvare nel Lorebook.");
    }
    var words = visible.split(" ").map(function (w) { return w.replace(/[*«»"'.,;:]/g, ""); })
      .filter(Boolean);
    var speaker = String(msg.speaker_name || "").trim() || "Personaggio";
    var title = words.slice(0, 5).join(" ").slice(0, 72) || ("Evento: " + speaker);
    var keywords = [];
    words.forEach(function (w) {
      if (keywords.length < 4 && w.length >= 4 && keywords.indexOf(w) === -1) {
        keywords.push(w);
      }
    });
    var snippet = visible.length > 220 ? visible.slice(0, 220) + "…" : visible;
    var entry = {
      id: nextId("lore"),
      title: title,
      keywords: keywords,
      content: "Evento emerso dal turno di " + speaker + ": " + snippet,
      enabled: true,
      always_active: false
    };
    story.lorebook.push(entry);
    story.updated_at = nowIso();
    return clone(entry);
  }

  async function updateLorebookEntry(storyId, entryId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("update_lorebook_entry", { storyId: storyId, entryId: entryId, input: input || {} });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var entry = story.lorebook.find(function (e) { return e.id === entryId; });
    if (!entry) {
      throw new Error("Voce Lorebook non trovata.");
    }
    var title = String((input && input.title) || "").trim();
    if (!title) {
      throw new Error("Inserisci il titolo della voce Lorebook.");
    }
    entry.title = title;
    entry.keywords = Array.isArray(input && input.keywords) ? input.keywords.slice() : [];
    entry.content = String((input && input.content) || "").trim();
    entry.enabled = input && input.enabled !== undefined ? Boolean(input.enabled) : true;
    entry.always_active = Boolean(input && input.always_active);
    story.updated_at = nowIso();
    return clone(entry);
  }

  async function deleteLorebookEntry(storyId, entryId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_lorebook_entry", { storyId: storyId, entryId: entryId });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    story.lorebook = story.lorebook.filter(function (e) { return e.id !== entryId; });
    story.updated_at = nowIso();
    return { deleted: true, id: entryId };
  }

  async function exportStory(storyId, format) {
    if (isTauriRuntime()) {
      return invokeRequired("export_story", { storyId: storyId, format: format });
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    return buildFallbackExport(story, format);
  }

  /* ========================================================================
     Fase 4c — Importazione Chat & Lista Esportazioni (con fallback browser)
     ======================================================================== */
  function detectChatFormat(filename) {
    var ext = String(filename || "").split(".").pop().toLowerCase();
    if (ext === "json" || ext === "jsonl" || ext === "md" || ext === "txt" || ext === "html" || ext === "htm") {
      return ext === "htm" ? "html" : ext;
    }
    return "txt";
  }

  function guessFallbackSpeakerRole(name, explicitRoles) {
    if (explicitRoles && explicitRoles.user > explicitRoles.assistant) {
      return "user";
    }
    if (explicitRoles && explicitRoles.assistant > explicitRoles.user) {
      return "assistant";
    }
    var clean = String(name || "").trim().toLowerCase();
    if (!clean) {
      return "assistant";
    }
    if (mockStore.personas.some(function (p) { return p.name.toLowerCase() === clean || p.name.toLowerCase().split(" ")[0] === clean; })) {
      return "user";
    }
    if (mockStore.characters.some(function (c) { return c.name.toLowerCase() === clean || c.name.toLowerCase().split(" ")[0] === clean; })) {
      return "assistant";
    }
    if (clean === "tu" || clean === "utente" || clean === "user" || clean === "you" || clean === "io") {
      return "user";
    }
    return null;
  }

  function resolveFallbackImportRecord(path) {
    var key = String(path || "").trim();
    if (!key) {
      throw new Error("Percorso del file da importare mancante.");
    }
    if (Object.prototype.hasOwnProperty.call(fallbackVirtualFiles, key)) {
      return fallbackVirtualFiles[key];
    }
    var exp = (mockStore.exports || []).find(function (item) {
      return item.path === key || item.filename === key;
    });
    if (exp) {
      return exp;
    }
    throw new Error("File non trovato nell'anteprima browser. Scegli un file dal PC o esporta prima una storia.");
  }

  function parseFallbackChatContent(record, path) {
    var filename = record.filename || String(path).split(/[\\/]/).pop() || "chat.txt";
    var fmt = detectChatFormat(filename);
    var content = String(record.content || "");
    var baseTitle = filename.replace(/\.[^.]+$/, "").replace(/[-_]+/g, " ").trim() || "Chat importata";
    var title = baseTitle;
    var literaryStyle = "gotico";
    var explicitMode = false;
    var memory = null;
    var lorebook = [];
    var parsedMsgs = [];
    var warnings = [];

    if (fmt === "json") {
      var parsedJson;
      try {
        parsedJson = JSON.parse(content);
      } catch (_err) {
        throw new Error("Il file JSON selezionato non è valido o è danneggiato.");
      }
      var storyObj = (parsedJson && parsedJson.story && typeof parsedJson.story === "object")
        ? parsedJson.story
        : (parsedJson && Array.isArray(parsedJson.messages) ? parsedJson : null);

      if (storyObj) {
        if (storyObj.title) { title = String(storyObj.title); }
        if (storyObj.settings) {
          literaryStyle = normalizeStyle(storyObj.settings.literary_style);
          explicitMode = Boolean(storyObj.settings.explicit_mode);
        }
        if (storyObj.memory && (storyObj.memory.summary || storyObj.memory.director_notes)) {
          memory = clone(storyObj.memory);
        }
        if (Array.isArray(storyObj.lorebook)) {
          lorebook = clone(storyObj.lorebook);
        }
        if (Array.isArray(storyObj.messages)) {
          storyObj.messages.forEach(function (m) {
            if (!m || typeof m !== "object") { return; }
            var variants = Array.isArray(m.variants) && m.variants.length > 0
              ? m.variants.map(function (v) { return String(v || ""); })
              : [String(m.content || m.text || m.mes || "")];
            var activeIdx = typeof m.active_variant === "number" ? m.active_variant : 0;
            parsedMsgs.push({
              role: m.role === "user" || m.is_user === true ? "user" : (m.role === "assistant" || m.is_user === false ? "assistant" : null),
              speaker_name: String(m.speaker_name || m.name || (m.role === "user" ? "Utente" : "Personaggio AI")),
              variants: variants,
              active_variant: activeIdx,
              timestamp: String(m.timestamp || "")
            });
          });
        }
      } else if (Array.isArray(parsedJson)) {
        parsedJson.forEach(function (m) {
          if (!m || typeof m !== "object") { return; }
          var text = String(m.content || m.text || m.mes || "");
          if (!text.trim()) { return; }
          parsedMsgs.push({
            role: m.role === "user" || m.is_user === true ? "user" : (m.role === "assistant" || m.is_user === false ? "assistant" : null),
            speaker_name: String(m.speaker_name || m.name || (m.role === "user" ? "Utente" : "Personaggio AI")),
            variants: [text],
            active_variant: 0,
            timestamp: String(m.timestamp || m.send_date || "")
          });
        });
      } else {
        throw new Error("Struttura JSON non riconosciuta come storia o elenco di messaggi.");
      }
    } else if (fmt === "jsonl") {
      var lines = content.split(/\r?\n/).map(function (l) { return l.trim(); }).filter(Boolean);
      var headerUser = "";
      var headerChar = "";
      lines.forEach(function (line, idx) {
        var obj;
        try {
          obj = JSON.parse(line);
        } catch (_err) {
          throw new Error("Riga JSONL non valida alla riga " + (idx + 1) + ".");
        }
        if (!obj || typeof obj !== "object") { return; }
        if (obj.user_name && !obj.mes && !obj.content) {
          headerUser = String(obj.user_name);
        }
        if (obj.character_name && !obj.mes && !obj.content) {
          headerChar = String(obj.character_name);
          title = headerChar + " — Chat importata";
        }
        var rawText = obj.mes != null ? obj.mes : (obj.content != null ? obj.content : obj.text);
        if (rawText == null && !Array.isArray(obj.swipes)) { return; }
        var swipes = Array.isArray(obj.swipes) && obj.swipes.length > 0
          ? obj.swipes.map(function (s) { return String(s || ""); })
          : [String(rawText || "")];
        var swipeIdx = typeof obj.swipe_id === "number" ? obj.swipe_id : 0;
        var isUser = obj.role === "user" || obj.is_user === true;
        var spk = obj.speaker_name || obj.name || (isUser ? (headerUser || "Utente") : (headerChar || "Personaggio AI"));
        parsedMsgs.push({
          role: (obj.role === "user" || obj.role === "assistant" || typeof obj.is_user === "boolean")
            ? (isUser ? "user" : "assistant")
            : null,
          speaker_name: String(spk),
          variants: swipes,
          active_variant: swipeIdx,
          timestamp: String(obj.timestamp || obj.send_date || "")
        });
      });
    } else if (fmt === "md") {
      var mdLines = content.split(/\r?\n/);
      var curSpeaker = null;
      var curBody = [];
      mdLines.forEach(function (line) {
        var h1 = line.match(/^#\s+(.+)$/);
        if (h1 && !curSpeaker && parsedMsgs.length === 0) {
          title = h1[1].trim();
          return;
        }
        var styleMatch = line.match(/Stile letterario:\*{0,2}\s*([a-zA-Z_]+)/i);
        if (styleMatch && !curSpeaker) {
          literaryStyle = normalizeStyle(styleMatch[1]);
          return;
        }
        var expMatch = line.match(/Modalit[àa] Esplicita:\*{0,2}\s*(ON|OFF|Attiva|Disattiva)/i);
        if (expMatch && !curSpeaker) {
          explicitMode = /^(on|attiva)$/i.test(expMatch[1]);
          return;
        }
        var h3 = line.match(/^###\s+(.+)$/);
        if (h3) {
          if (curSpeaker && curBody.join("\n").trim()) {
            parsedMsgs.push({
              role: null,
              speaker_name: curSpeaker,
              variants: [curBody.join("\n").trim()],
              active_variant: 0,
              timestamp: ""
            });
          }
          curSpeaker = h3[1].trim();
          curBody = [];
          return;
        }
        if (curSpeaker) {
          curBody.push(line);
        }
      });
      if (curSpeaker && curBody.join("\n").trim()) {
        parsedMsgs.push({
          role: null,
          speaker_name: curSpeaker,
          variants: [curBody.join("\n").trim()],
          active_variant: 0,
          timestamp: ""
        });
      }
      if (parsedMsgs.length > 0) {
        warnings.push("I file Markdown non salvano i ruoli interni: verifica sotto chi è Tu e chi è l'AI.");
      }
    } else if (fmt === "html") {
      if (typeof DOMParser !== "undefined") {
        var parsedDoc = new DOMParser().parseFromString(content, "text/html");
        var h1El = parsedDoc.querySelector("h1");
        if (h1El && h1El.textContent.trim()) {
          title = h1El.textContent.trim();
        }
        var metaEl = parsedDoc.querySelector(".meta");
        if (metaEl) {
          var metaTxt = metaEl.textContent || "";
          var stM = metaTxt.match(/Stile letterario:\s*([a-zA-Z_]+)/i);
          if (stM) { literaryStyle = normalizeStyle(stM[1]); }
          var exM = metaTxt.match(/Modalit[àa] Esplicita:\s*(ON|OFF|Attiva|Disattiva)/i);
          if (exM) { explicitMode = /^(on|attiva)$/i.test(exM[1]); }
        }
        var turnEls = parsedDoc.querySelectorAll("article.turn");
        for (var t = 0; t < turnEls.length; t += 1) {
          var h3El = turnEls[t].querySelector("h3");
          var pEl = turnEls[t].querySelector("p");
          var spkName = h3El ? h3El.textContent.trim() : "Personaggio";
          var turnTxt = pEl ? pEl.textContent.trim() : "";
          if (turnTxt) {
            parsedMsgs.push({
              role: null,
              speaker_name: spkName,
              variants: [turnTxt],
              active_variant: 0,
              timestamp: ""
            });
          }
        }
      }
      if (parsedMsgs.length > 0) {
        warnings.push("I file HTML non salvano i ruoli interni: verifica sotto chi è Tu e chi è l'AI.");
      }
    } else {
      var txtLines = content.split(/\r?\n/);
      var inHeader = true;
      var txtSpeaker = null;
      var txtTime = "";
      var txtBody = [];
      txtLines.forEach(function (line, idx) {
        if (inHeader) {
          if (/^={5,}$/.test(line.trim())) {
            inHeader = false;
            return;
          }
          if (idx === 0 && line.trim() && !/^\[/.test(line.trim())) {
            title = line.trim();
            return;
          }
          var sm = line.match(/Stile:\s*([a-zA-Z_]+)/i);
          if (sm) { literaryStyle = normalizeStyle(sm[1]); }
          var em = line.match(/Esplicito:\s*(ON|OFF)/i);
          if (em) { explicitMode = em[1].toUpperCase() === "ON"; }
        }
        var bracketHead = line.match(/^\[([^\]—-]+?)(?:\s*[—-]\s*([^\]]*))?\]$/);
        if (bracketHead) {
          inHeader = false;
          if (txtSpeaker && txtBody.join("\n").trim()) {
            parsedMsgs.push({
              role: null,
              speaker_name: txtSpeaker,
              variants: [txtBody.join("\n").trim()],
              active_variant: 0,
              timestamp: txtTime
            });
          }
          txtSpeaker = bracketHead[1].trim();
          txtTime = (bracketHead[2] || "").trim();
          txtBody = [];
          return;
        }
        if (txtSpeaker) {
          txtBody.push(line);
        }
      });
      if (txtSpeaker && txtBody.join("\n").trim()) {
        parsedMsgs.push({
          role: null,
          speaker_name: txtSpeaker,
          variants: [txtBody.join("\n").trim()],
          active_variant: 0,
          timestamp: txtTime
        });
      }
      if (parsedMsgs.length > 0) {
        warnings.push("I file di testo (.txt) non salvano i ruoli interni: verifica sotto chi è Tu e chi è l'AI.");
      }
    }

    if (parsedMsgs.length === 0) {
      warnings.push("Nessun messaggio riconosciuto nel file selezionato.");
    }

    var speakerMap = {};
    var speakerOrder = [];
    parsedMsgs.forEach(function (m) {
      var name = m.speaker_name || "Personaggio";
      if (!speakerMap[name]) {
        speakerMap[name] = { name: name, count: 0, explicitCounts: { user: 0, assistant: 0 } };
        speakerOrder.push(name);
      }
      speakerMap[name].count += 1;
      if (m.role === "user") { speakerMap[name].explicitCounts.user += 1; }
      if (m.role === "assistant") { speakerMap[name].explicitCounts.assistant += 1; }
    });

    var userAssigned = false;
    var detectedSpeakers = speakerOrder.map(function (name, idx) {
      var info = speakerMap[name];
      var guessed = guessFallbackSpeakerRole(name, info.explicitCounts);
      if (!guessed) {
        guessed = (!userAssigned && speakerOrder.length > 1 && idx === 0) ? "user" : "assistant";
      }
      if (guessed === "user") { userAssigned = true; }
      return {
        name: name,
        count: info.count,
        guessed_role: guessed
      };
    });

    var roleBySpeaker = {};
    detectedSpeakers.forEach(function (sp) {
      roleBySpeaker[sp.name] = sp.guessed_role;
    });

    var previewMessages = parsedMsgs.slice(0, 4).map(function (m) {
      var txt = (m.variants && m.variants[m.active_variant]) || (m.variants && m.variants[0]) || "";
      var role = m.role || roleBySpeaker[m.speaker_name] || "assistant";
      return {
        speaker_name: m.speaker_name,
        role: role,
        excerpt: txt.length > 160 ? txt.slice(0, 157) + "…" : txt
      };
    });

    var firstUserSpeaker = detectedSpeakers.find(function (s) { return s.guessed_role === "user"; });
    var matchedPersona = firstUserSpeaker
      ? mockStore.personas.find(function (p) { return p.name.toLowerCase() === firstUserSpeaker.name.toLowerCase(); })
      : null;
    var defaultPersona = mockStore.personas.find(function (p) { return p.is_default; }) || mockStore.personas[0];
    var suggestedPersonaId = matchedPersona ? matchedPersona.id : (defaultPersona ? defaultPersona.id : null);

    var assistantSpeakers = detectedSpeakers.filter(function (s) { return s.guessed_role === "assistant"; });
    var suggestedCharIds = [];
    assistantSpeakers.forEach(function (sp) {
      var matchChar = mockStore.characters.find(function (c) {
        return c.name.toLowerCase() === sp.name.toLowerCase() || c.name.toLowerCase().split(" ")[0] === sp.name.toLowerCase();
      });
      if (matchChar && suggestedCharIds.indexOf(matchChar.id) === -1) {
        suggestedCharIds.push(matchChar.id);
      }
    });
    if (suggestedCharIds.length === 0 && mockStore.characters.length > 0) {
      suggestedCharIds.push(mockStore.characters[0].id);
    }

    return {
      inspection: {
        path: String(path),
        filename: filename,
        format: fmt,
        size_bytes: record.size_bytes != null ? record.size_bytes : utf8ByteLength(content),
        title: title,
        literary_style: literaryStyle,
        explicit_mode: explicitMode,
        message_count: parsedMsgs.length,
        lorebook_count: lorebook.length,
        has_memory: Boolean(memory && (memory.summary || memory.director_notes)),
        detected_speakers: detectedSpeakers,
        preview_messages: previewMessages,
        suggested_persona_id: suggestedPersonaId,
        suggested_character_ids: suggestedCharIds,
        warnings: warnings
      },
      parsed: {
        title: title,
        literary_style: literaryStyle,
        explicit_mode: explicitMode,
        memory: memory,
        lorebook: lorebook,
        messages: parsedMsgs
      }
    };
  }

  async function browseChatImportFile() {
    if (isTauriRuntime()) {
      return invokeRequired("browse_chat_import_file", {});
    }
    if (typeof document === "undefined") {
      return { cancelled: true, path: null };
    }
    var input = document.getElementById("chatImportFileInput");
    if (!input) {
      input = document.createElement("input");
      input.type = "file";
      input.id = "chatImportFileInput";
      input.className = "is-hidden";
      input.accept = ".json,.jsonl,.md,.txt,.html";
      document.body.appendChild(input);
    }
    return new Promise(function (resolve, reject) {
      var settled = false;
      function cleanup() {
        input.removeEventListener("change", onChange);
        input.removeEventListener("cancel", onCancel);
      }
      function onCancel() {
        if (settled) { return; }
        settled = true;
        cleanup();
        resolve({ cancelled: true, path: null });
      }
      function onChange() {
        if (settled) { return; }
        settled = true;
        cleanup();
        var file = input.files && input.files[0];
        if (!file) {
          resolve({ cancelled: true, path: null });
          return;
        }
        var reader = new FileReader();
        reader.onload = function () {
          var vPath = "browser://" + file.name;
          fallbackVirtualFiles[vPath] = {
            filename: file.name,
            path: vPath,
            format: detectChatFormat(file.name),
            size_bytes: file.size || 0,
            modified_at: new Date(file.lastModified || Date.now()).toISOString(),
            content: String(reader.result || "")
          };
          resolve({ cancelled: false, path: vPath });
        };
        reader.onerror = function () {
          reject(new Error("Impossibile leggere il file selezionato."));
        };
        reader.readAsText(file, "utf-8");
      }
      input.value = "";
      input.addEventListener("change", onChange);
      input.addEventListener("cancel", onCancel);
      input.click();
    });
  }

  async function listExportFiles() {
    if (isTauriRuntime()) {
      return invokeRequired("list_export_files", {});
    }
    return (mockStore.exports || []).map(function (item) {
      return {
        filename: item.filename,
        path: item.path,
        format: item.format,
        size_bytes: item.size_bytes,
        modified_at: item.modified_at
      };
    });
  }

  async function inspectChatImportFile(path) {
    if (isTauriRuntime()) {
      return invokeRequired("inspect_chat_import_file", { path: path });
    }
    var rec = resolveFallbackImportRecord(path);
    return parseFallbackChatContent(rec, path).inspection;
  }

  async function importChatFromFile(path, options) {
    if (isTauriRuntime()) {
      return invokeRequired("import_chat_from_file", { path: path, options: options || {} });
    }
    var rec = resolveFallbackImportRecord(path);
    var parsedBundle = parseFallbackChatContent(rec, path);
    var parsed = parsedBundle.parsed;
    var insp = parsedBundle.inspection;
    var opts = options || {};

    var persona = (opts.user_persona_id && mockStore.personas.find(function (p) { return p.id === opts.user_persona_id; }))
      || (insp.suggested_persona_id && mockStore.personas.find(function (p) { return p.id === insp.suggested_persona_id; }))
      || mockStore.personas.find(function (p) { return p.is_default; })
      || mockStore.personas[0];

    var charIds = Array.isArray(opts.active_character_ids)
      ? opts.active_character_ids.filter(function (id) {
          return mockStore.characters.some(function (c) { return c.id === id; });
        })
      : insp.suggested_character_ids.slice();
    if (charIds.length === 0 && mockStore.characters.length > 0) {
      charIds = [mockStore.characters[0].id];
    }

    var roleOverrides = (opts.speaker_roles && typeof opts.speaker_roles === "object") ? opts.speaker_roles : {};
    var defaultRoles = {};
    insp.detected_speakers.forEach(function (sp) {
      defaultRoles[sp.name] = sp.guessed_role;
    });

    var now = nowIso();
    var activeChars = charIds.map(function (id) {
      return mockStore.characters.find(function (c) { return c.id === id; });
    }).filter(Boolean);

    var importedMessages = parsed.messages.map(function (m, idx) {
      var spkName = m.speaker_name || "Personaggio";
      var role = roleOverrides[spkName] || m.role || defaultRoles[spkName] || "assistant";
      if (role !== "user" && role !== "assistant") {
        role = "assistant";
      }
      if (role === "user") {
        return {
          id: nextId("msg_u"),
          role: "user",
          speaker_id: persona ? persona.id : "persona_user",
          speaker_name: persona ? persona.name : spkName,
          avatar_initials: persona ? persona.avatar_initials : computeInitials(spkName, "TU"),
          avatar_accent: persona ? persona.avatar_accent : "#8E8578",
          active_variant: clampVariantIdx(m.active_variant, m.variants),
          variants: m.variants && m.variants.length ? m.variants.slice() : [""],
          timestamp: m.timestamp || ""
        };
      }
      var matchedChar = activeChars.find(function (c) {
        return c.name.toLowerCase() === spkName.toLowerCase() || c.name.toLowerCase().split(" ")[0] === spkName.toLowerCase();
      }) || activeChars[idx % Math.max(1, activeChars.length)] || null;
      return {
        id: nextId("msg_a"),
        role: "assistant",
        speaker_id: matchedChar ? matchedChar.id : "char_imported",
        speaker_name: spkName,
        avatar_initials: matchedChar ? matchedChar.avatar_initials : computeInitials(spkName, "AI"),
        avatar_accent: matchedChar ? matchedChar.avatar_accent : "#D4A359",
        active_variant: clampVariantIdx(m.active_variant, m.variants),
        variants: m.variants && m.variants.length ? m.variants.slice() : [""],
        timestamp: m.timestamp || ""
      };
    });

    var importMemory = opts.import_memory !== false && Boolean(parsed.memory);
    var importLore = opts.import_lorebook !== false && Array.isArray(parsed.lorebook);
    var newStory = {
      id: nextId("story"),
      title: String(opts.title || parsed.title || "Chat importata").trim() || "Chat importata",
      updated_at: now,
      scenario_id: null,
      user_persona_id: persona ? persona.id : "",
      active_character_ids: charIds,
      settings: {
        explicit_mode: Boolean(parsed.explicit_mode),
        literary_style: normalizeStyle(parsed.literary_style),
        custom_style_prompt: "",
        pov: "third_person",
        response_length: "medium",
        creativity: "balanced",
        director_enabled: mockStore.director_enabled
      },
      memory: importMemory ? {
        summary: String(parsed.memory.summary || ""),
        director_notes: String(parsed.memory.director_notes || ""),
        locked_by_user: Boolean(parsed.memory.locked_by_user),
        updated_at: now
      } : {
        summary: "Chat importata da " + insp.filename + ".",
        director_notes: "Seguire con precisione la voce dei personaggi e rispettare sempre i paletti impostati.",
        locked_by_user: false,
        updated_at: now
      },
      lorebook: importLore ? parsed.lorebook.map(function (entry) {
        return {
          id: nextId("lore"),
          title: String(entry.title || "Voce Lorebook"),
          keywords: Array.isArray(entry.keywords) ? entry.keywords.slice() : [],
          content: String(entry.content || ""),
          enabled: entry.enabled !== false,
          always_active: Boolean(entry.always_active)
        };
      }) : [],
      messages: importedMessages
    };

    mockStore.stories.unshift(newStory);
    mockStore.preferences.active_story_id = newStory.id;
    return clone(newStory);
  }

  function clampVariantIdx(idx, variants) {
    var len = Array.isArray(variants) ? variants.length : 0;
    if (len <= 0) { return 0; }
    var n = typeof idx === "number" ? Math.floor(idx) : 0;
    return Math.min(len - 1, Math.max(0, n));
  }

  /* ========================================================================
     Fase 3+4 — Eventi Tauri, Runtime llama-server, Modelli .gguf & Streaming
     ======================================================================== */
  var fallbackListeners = {};
  var fallbackRuntimeTimer = null;
  var fallbackDownloadTimers = {};
  var fallbackStreamState = {};

  function emitFallbackEvent(eventName, payload) {
    var list = fallbackListeners[eventName] || [];
    list.slice().forEach(function (fn) {
      try {
        fn(clone(payload), { event: eventName, payload: clone(payload) });
      } catch (_err) {
        // Ignora errori dei singoli listener nel fallback
      }
    });
  }

  async function onEvent(eventName, handler) {
    if (typeof handler !== "function") {
      return function () {};
    }
    if (
      isTauriRuntime() &&
      global.__TAURI__ &&
      global.__TAURI__.event &&
      typeof global.__TAURI__.event.listen === "function"
    ) {
      return global.__TAURI__.event.listen(eventName, function (ev) {
        var payload = ev && ev.payload !== undefined ? ev.payload : ev;
        handler(payload, ev);
      });
    }
    if (!fallbackListeners[eventName]) {
      fallbackListeners[eventName] = [];
    }
    fallbackListeners[eventName].push(handler);
    return function unlisten() {
      var arr = fallbackListeners[eventName];
      if (!arr) {
        return;
      }
      var idx = arr.indexOf(handler);
      if (idx >= 0) {
        arr.splice(idx, 1);
      }
    };
  }

  async function getRuntimeStatus() {
    if (isTauriRuntime()) {
      return invokeRequired("get_runtime_status", {});
    }
    return clone(mockStore.runtime);
  }

  async function installRuntime(includeCuda, includeCpu) {
    if (isTauriRuntime()) {
      return invokeRequired("install_runtime", {
        includeCuda: Boolean(includeCuda),
        includeCpu: Boolean(includeCpu)
      });
    }
    var jobId = nextId("rt");
    if (fallbackRuntimeTimer) {
      return {
        job_id: jobId,
        status: "running",
        message: "Installazione motore AI già in corso in background."
      };
    }
    mockStore.runtime.status = "running";
    mockStore.runtime.install_percent = 5;
    mockStore.runtime.step = "Preparazione pacchetto locale llama.cpp…";
    var totalRuntimeMb = 280;
    var rtSpeedMbS = 35.0;
    emitFallbackEvent("runtime_install_progress", {
      job_id: jobId,
      status: "running",
      percent: 5,
      downloaded_mb: 14,
      total_mb: totalRuntimeMb,
      speed_mb_s: rtSpeedMbS,
      eta_seconds: Math.round((totalRuntimeMb - 14) / rtSpeedMbS),
      message: mockStore.runtime.step,
      release_tag: "preview-local",
      cuda_ready: false,
      cpu_ready: false
    });

    var steps = [
      { pct: 28, text: "Scaricamento librerie CUDA per AI Attore (GPU)…", dl: 78, speed: 34.5, eta: 95 },
      { pct: 62, text: "Scaricamento motore CPU + RAM per AI Regista…", dl: 174, speed: 38.2, eta: 45 },
      { pct: 90, text: "Verifica integrità binari in runtime/…", dl: 252, speed: 41.0, eta: 8 },
      { pct: 100, text: "Motore llama-server pronto in runtime/.", dl: totalRuntimeMb, speed: 42.0, eta: 0 }
    ];
    var stepIdx = 0;

    fallbackRuntimeTimer = setInterval(function () {
      var current = steps[stepIdx];
      stepIdx += 1;
      mockStore.runtime.install_percent = current.pct;
      mockStore.runtime.step = current.text;
      if (current.pct >= 100) {
        clearInterval(fallbackRuntimeTimer);
        fallbackRuntimeTimer = null;
        mockStore.runtime.status = "ready";
        mockStore.runtime.cuda_ready = Boolean(includeCuda !== false);
        mockStore.runtime.cpu_ready = Boolean(includeCpu !== false);
        mockStore.runtime.cuda_path = "./runtime/cuda/llama-server.exe";
        mockStore.runtime.cpu_path = "./runtime/cpu/llama-server.exe";
        mockStore.runtime.message = "Motore locale llama-server CUDA + CPU pronto in runtime/.";
        emitFallbackEvent("runtime_install_progress", {
          job_id: jobId,
          status: "completed",
          percent: 100,
          downloaded_mb: current.dl,
          total_mb: totalRuntimeMb,
          speed_mb_s: current.speed,
          eta_seconds: 0,
          message: current.text,
          release_tag: "preview-local",
          cuda_ready: mockStore.runtime.cuda_ready,
          cpu_ready: mockStore.runtime.cpu_ready
        });
      } else {
        emitFallbackEvent("runtime_install_progress", {
          job_id: jobId,
          status: "running",
          percent: current.pct,
          downloaded_mb: current.dl,
          total_mb: totalRuntimeMb,
          speed_mb_s: current.speed,
          eta_seconds: current.eta,
          message: current.text,
          release_tag: "preview-local",
          cuda_ready: false,
          cpu_ready: false
        });
      }
    }, 420);

    return {
      job_id: jobId,
      status: "running",
      message: "Installazione motore AI avviata in background."
    };
  }

  async function uninstallRuntime() {
    if (isTauriRuntime()) {
      return invokeRequired("uninstall_runtime", {});
    }
    if (fallbackRuntimeTimer) {
      clearInterval(fallbackRuntimeTimer);
      fallbackRuntimeTimer = null;
    }
    mockStore.runtime = {
      status: "missing",
      cuda_ready: false,
      cpu_ready: false,
      cuda_path: null,
      cpu_path: null,
      install_percent: 0,
      step: "Motore llama-server non ancora installato in runtime/.",
      message: "Motore llama-server disinstallato completamente senza tracce residue."
    };
    mockStore.dual_ai.actor_status = "missing_runtime";
    mockStore.dual_ai.director_status = mockStore.director_enabled ? "missing_runtime" : "disabled";
    return {
      uninstalled: true,
      status: "missing",
      cuda_ready: false,
      cpu_ready: false,
      message: "Motore llama-server disinstallato completamente senza tracce residue.",
      dual_ai: getFallbackAppInfo().dual_ai
    };
  }

  function syncFallbackModelStatuses() {
    mockStore.models.forEach(function (m) {
      var roles = [];
      if (mockStore.dual_ai.actor_model_id === m.id) {
        roles.push("actor");
      }
      if (mockStore.dual_ai.director_model_id === m.id) {
        roles.push("director");
      }
      m.active_roles = roles;
      if (roles.length > 0) {
        m.status = "active";
      } else if (m.status === "active") {
        m.status = "installed";
      }
    });
  }

  async function listModelsCatalog() {
    if (isTauriRuntime()) {
      return invokeRequired("list_models_catalog", {});
    }
    syncFallbackModelStatuses();
    return clone(mockStore.models);
  }

  async function downloadModel(modelId) {
    if (isTauriRuntime()) {
      return invokeRequired("download_model", { modelId: modelId });
    }
    var model = mockStore.models.find(function (m) { return m.id === modelId; });
    if (!model) {
      throw new Error("Modello non trovato nel catalogo.");
    }
    if (model.status === "installed" || model.status === "active") {
      return clone(model);
    }
    if (fallbackDownloadTimers[modelId]) {
      return { job_id: model.job_id, model_id: modelId };
    }

    var jobId = nextId("dl");
    var totalMb = Math.round(Number(model.size_gb || 2) * 1024);
    var initDlMb = Math.round(totalMb * 0.02);
    var initSpeed = 42.4;
    model.status = "downloading";
    model.download_progress = 2;
    model.job_id = jobId;

    emitFallbackEvent("model_download_progress", {
      job_id: jobId,
      model_id: model.id,
      status: "downloading",
      percent: 2,
      downloaded_mb: initDlMb,
      total_mb: totalMb,
      speed_mb_s: initSpeed,
      eta_seconds: Math.max(1, Math.round((totalMb - initDlMb) / initSpeed))
    });

    var pct = 2;
    fallbackDownloadTimers[modelId] = setInterval(function () {
      pct = Math.min(100, pct + 18);
      model.download_progress = pct;
      var dlMb = Math.round(totalMb * (pct / 100));
      if (pct >= 100) {
        clearInterval(fallbackDownloadTimers[modelId]);
        delete fallbackDownloadTimers[modelId];
        model.status = "installed";
        model.download_progress = 100;
        model.job_id = null;
        emitFallbackEvent("model_download_progress", {
          job_id: jobId,
          model_id: model.id,
          status: "completed",
          percent: 100,
          downloaded_mb: totalMb,
          total_mb: totalMb,
          speed_mb_s: 46.8,
          eta_seconds: 0
        });
      } else {
        var curSpeed = 44.2;
        emitFallbackEvent("model_download_progress", {
          job_id: jobId,
          model_id: model.id,
          status: "downloading",
          percent: pct,
          downloaded_mb: dlMb,
          total_mb: totalMb,
          speed_mb_s: curSpeed,
          eta_seconds: Math.max(1, Math.round((totalMb - dlMb) / curSpeed))
        });
      }
    }, 380);

    return { job_id: jobId, model_id: model.id };
  }

  async function cancelModelDownload(jobId) {
    if (isTauriRuntime()) {
      return invokeRequired("cancel_model_download", { jobId: jobId });
    }
    var target = mockStore.models.find(function (m) { return m.job_id === jobId; });
    if (target && fallbackDownloadTimers[target.id]) {
      clearInterval(fallbackDownloadTimers[target.id]);
      delete fallbackDownloadTimers[target.id];
      target.status = "not_downloaded";
      target.download_progress = 0;
      target.job_id = null;
      emitFallbackEvent("model_download_progress", {
        job_id: jobId,
        model_id: target.id,
        status: "cancelled",
        percent: 0,
        downloaded_mb: 0,
        total_mb: Math.round(Number(target.size_gb || 2) * 1024),
        speed_mb_s: 0
      });
    }
    return { cancelled: true, job_id: jobId };
  }

  async function browseGgufFile() {
    if (isTauriRuntime()) {
      return invokeRequired("browse_gguf_file", {});
    }
    return { cancelled: true, file_path: null };
  }

  async function importLocalModel(filePath, role, displayName, mmprojPath) {
    if (isTauriRuntime()) {
      return invokeRequired("import_local_model", {
        filePath: filePath,
        role: role,
        displayName: displayName || null,
        mmprojPath: mmprojPath || null
      });
    }
    var cleanPath = String(filePath || "").trim();
    if (!cleanPath || !/\.gguf$/i.test(cleanPath)) {
      throw new Error("Indica un file valido con estensione .gguf.");
    }
    var safeRole = role === "director" ? "director" : (role === "vision" ? "vision" : "actor");
    var baseName = cleanPath.split(/[\\/]/).pop() || "modello-locale.gguf";
    var cleanName = String(displayName || "").trim() || baseName.replace(/\.gguf$/i, "");
    var created = {
      id: nextId("custom"),
      name: cleanName,
      role: safeRole,
      recommended: false,
      badge: "Importato dal PC",
      size_gb: 4.5,
      mem_estimated_mb: safeRole === "director" ? 3400 : 6200,
      description: "Modello locale importato da: " + baseName,
      status: "installed",
      active_roles: [],
      is_custom: true,
      filename: baseName,
      mmproj_path: safeRole === "vision" ? (mmprojPath || "mmproj-locale.gguf") : null,
      needs_mmproj: safeRole === "vision",
      download_progress: 100,
      job_id: null
    };
    mockStore.models.push(created);
    return clone(created);
  }

  async function activateModel(modelId, role) {
    if (isTauriRuntime()) {
      return invokeRequired("activate_model", { modelId: modelId, role: role });
    }
    var model = mockStore.models.find(function (m) { return m.id === modelId; });
    if (!model) {
      throw new Error("Modello non trovato.");
    }
    if (model.status !== "installed" && model.status !== "active") {
      throw new Error("Scarica o importa prima questo modello.");
    }
    var targetRole = role === "director" ? "director" : (role === "vision" ? "vision" : "actor");
    if (targetRole === "vision") {
      mockStore.models.forEach(function (m) {
        if (m.role === "vision") {
          m.status = m.id === model.id ? "active" : (m.status === "active" ? "installed" : m.status);
        }
      });
      return {
        model: clone(model),
        instance_status: "ready",
        status_message: "Modello Vision selezionato (si avvia in VRAM solo quando analizzi immagini)."
      };
    }
    if (targetRole === "actor") {
      mockStore.dual_ai.actor_model_id = model.id;
      mockStore.dual_ai.actor_model_name = model.name;
      mockStore.dual_ai.actor_vram_estimated_mb = model.mem_estimated_mb;
      if (mockStore.runtime.cuda_ready) {
        mockStore.dual_ai.actor_status = "ready";
      }
    } else {
      mockStore.dual_ai.director_model_id = model.id;
      mockStore.dual_ai.director_model_name = model.name;
      mockStore.dual_ai.director_ram_estimated_mb = model.mem_estimated_mb;
      if (mockStore.director_enabled && mockStore.runtime.cpu_ready) {
        mockStore.dual_ai.director_status = "ready";
      }
    }
    syncFallbackModelStatuses();
    return clone(model);
  }

  async function extractAppearanceFromImages(targetKind, targetName, images) {
    if (isTauriRuntime()) {
      return invokeRequired("extract_appearance_from_images", {
        targetKind: targetKind,
        targetName: targetName || "",
        images: images || []
      });
    }
    emitFallbackEvent("vision_extraction_progress", {
      stage: "analyzing",
      message: "Simulazione analisi visiva delle immagini…"
    });
    await new Promise(function (resolve) { setTimeout(resolve, 450); });
    return {
      appearance: "Corporatura slanciata, carnagione chiara, occhi espressivi e capelli curati; abbigliamento coerente con le immagini caricate (anteprima simulata)."
    };
  }

  async function cancelVisionExtraction() {
    if (isTauriRuntime()) {
      return invokeRequired("cancel_vision_extraction", {});
    }
    return { stopped: true };
  }

  async function deleteModel(modelId) {
    if (isTauriRuntime()) {
      return invokeRequired("delete_model", { modelId: modelId });
    }
    var idx = mockStore.models.findIndex(function (m) { return m.id === modelId; });
    if (idx < 0) {
      throw new Error("Modello non trovato.");
    }
    var model = mockStore.models[idx];
    if (mockStore.dual_ai.actor_model_id === model.id) {
      mockStore.dual_ai.actor_model_id = null;
      mockStore.dual_ai.actor_model_name = null;
      mockStore.dual_ai.actor_status = "standby";
    }
    if (mockStore.dual_ai.director_model_id === model.id) {
      mockStore.dual_ai.director_model_id = null;
      mockStore.dual_ai.director_model_name = null;
      mockStore.dual_ai.director_status = "standby";
    }
    if (model.is_custom) {
      mockStore.models.splice(idx, 1);
    } else {
      model.status = "not_downloaded";
      model.active_roles = [];
      model.download_progress = 0;
    }
    syncFallbackModelStatuses();
    return { deleted: true, id: modelId };
  }

  async function startAiRole(role) {
    if (isTauriRuntime()) {
      return invokeRequired("start_ai_role", { role: role });
    }
    var targetRole = role === "director" ? "director" : "actor";
    if (targetRole === "actor") {
      if (!mockStore.runtime.cuda_ready) {
        throw new Error("Installa prima il motore locale llama-server in Gestore Modelli AI.");
      }
      if (!mockStore.dual_ai.actor_model_id) {
        throw new Error("Seleziona e attiva un modello per l'AI Attore prima di avviarla.");
      }
      mockStore.dual_ai.actor_status = "ready";
    } else {
      if (!mockStore.director_enabled) {
        throw new Error("Attiva prima l'interruttore AI Regista.");
      }
      if (!mockStore.runtime.cpu_ready) {
        throw new Error("Installa prima il motore locale llama-server in Gestore Modelli AI.");
      }
      if (!mockStore.dual_ai.director_model_id) {
        throw new Error("Seleziona e attiva un modello per l'AI Regista prima di avviarla.");
      }
      mockStore.dual_ai.director_status = "ready";
    }
    return getFallbackAppInfo().dual_ai;
  }

  async function stopAiRole(role) {
    if (isTauriRuntime()) {
      return invokeRequired("stop_ai_role", { role: role });
    }
    var targetRole = role === "director" ? "director" : "actor";
    if (targetRole === "actor") {
      mockStore.dual_ai.actor_status = "standby";
    } else {
      mockStore.dual_ai.director_status = mockStore.director_enabled ? "standby" : "disabled";
    }
    return getFallbackAppInfo().dual_ai;
  }

  function runFallbackStreamingReply(story, msgObj, fullText, isRegen, userSnippet) {
    var tokens = fullText.match(/\S+\s*/g) || [fullText];
    var cursor = 0;
    var assembled = "";

    if (fallbackStreamState[story.id] && fallbackStreamState[story.id].timer) {
      clearInterval(fallbackStreamState[story.id].timer);
    }

    emitFallbackEvent("chat_stream_event", {
      type: "message_start",
      story_id: story.id,
      message: clone(msgObj),
      is_regeneration: Boolean(isRegen)
    });

    var timer = setInterval(function () {
      var chunk = "";
      for (var i = 0; i < 3 && cursor < tokens.length; i += 1) {
        chunk += tokens[cursor];
        cursor += 1;
      }
      assembled += chunk;
      msgObj.variants[msgObj.active_variant] = assembled;

      if (chunk) {
        emitFallbackEvent("chat_stream_event", {
          type: "token",
          story_id: story.id,
          message_id: msgObj.id,
          token: chunk
        });
      }

      if (cursor >= tokens.length) {
        clearInterval(timer);
        delete fallbackStreamState[story.id];
        story.updated_at = nowIso();
        emitFallbackEvent("chat_stream_event", {
          type: "message_done",
          story_id: story.id,
          message: clone(msgObj),
          stopped: false,
          is_regeneration: Boolean(isRegen)
        });

        if (mockStore.director_enabled && story.settings.director_enabled && !story.memory.locked_by_user) {
          emitFallbackEvent("chat_stream_event", {
            type: "director_status",
            story_id: story.id,
            status: "updating",
            memory_updated: false
          });
          setTimeout(function () {
            var clean = String(userSnippet || "").replace(/\*[^*]*\*/g, "").trim();
            if (clean) {
              var snippet = clean.slice(0, 90);
              if (story.memory.summary.indexOf(snippet) === -1) {
                story.memory.summary = (story.memory.summary.trim() + " Ultimo sviluppo: «" + snippet + (clean.length > 90 ? "…" : "") + "».").trim();
                story.memory.updated_at = nowIso();
              }
            }
            emitFallbackEvent("chat_stream_event", {
              type: "director_status",
              story_id: story.id,
              status: "ready",
              memory_updated: true,
              memory: clone(story.memory)
            });
          }, 550);
        }
      }
    }, 45);

    fallbackStreamState[story.id] = {
      timer: timer,
      story: story,
      message: msgObj,
      isRegen: Boolean(isRegen)
    };
  }

  async function startStoryWithAi(storyId, targetCharacterId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("start_story_with_ai", {
        storyId: storyId,
        targetCharacterId: targetCharacterId || null,
        useSimulation: Boolean(useSimulation)
      });
    }
    var useSim = Boolean(useSimulation);
    if (!useSim && mockStore.dual_ai.actor_status !== "ready") {
      var errMsg = "L'AI Attore non è ancora pronta. Scarica e avvia un modello in «Modelli AI», oppure attiva «Prova simulata».";
      emitFallbackEvent("chat_stream_event", {
        type: "error",
        story_id: storyId,
        code: "ACTOR_NOT_READY",
        message: errMsg
      });
      var notReadyErr = new Error(errMsg);
      notReadyErr.code = "ACTOR_NOT_READY";
      throw notReadyErr;
    }

    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    if (Array.isArray(story.messages) && story.messages.length > 0) {
      throw new Error("La storia contiene già dei messaggi: l'AI può aprire solo su una scena vuota.");
    }

    var targetChar = targetCharacterId
      ? mockStore.characters.find(function (c) { return c.id === targetCharacterId; })
      : null;
    var speaker = targetChar;
    if (!speaker) {
      var activeChars = story.active_character_ids
        .map(function (id) { return mockStore.characters.find(function (c) { return c.id === id; }); })
        .filter(Boolean);
      if (activeChars.length === 0 && mockStore.characters.length > 0) {
        activeChars = [mockStore.characters[0]];
      }
      if (activeChars.length === 0) {
        throw new Error("Nessun personaggio AI disponibile.");
      }
      speaker = activeChars[0];
    }

    var aiMsg = {
      id: nextId("msg_a"),
      role: "assistant",
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      avatar_initials: speaker.avatar_initials,
      avatar_accent: speaker.avatar_accent,
      active_variant: 0,
      variants: [""],
      timestamp: nowHm()
    };
    story.messages.push(aiMsg);

    var openingText = (speaker.opening_message && String(speaker.opening_message).trim())
      ? String(speaker.opening_message).trim()
      : buildSimulatedOpening(story, speaker.name);

    runFallbackStreamingReply(story, aiMsg, openingText, false, "");
    return {
      story_id: story.id,
      message_id: aiMsg.id,
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      variant_index: 0,
      variants_total: 1,
      simulated: true,
      story: clone(story),
      message: clone(aiMsg)
    };
  }

  async function triggerLoreEvent(storyId, targetCharacterId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("trigger_lore_event", {
        storyId: storyId,
        targetCharacterId: targetCharacterId || null,
        useSimulation: Boolean(useSimulation)
      });
    }
    var useSim = Boolean(useSimulation);
    if (!useSim && mockStore.dual_ai.actor_status !== "ready") {
      var errMsg = "L'AI Attore non è ancora pronta. Scarica e avvia un modello in «Modelli AI», oppure attiva «Prova simulata».";
      emitFallbackEvent("chat_stream_event", {
        type: "error",
        story_id: storyId,
        code: "ACTOR_NOT_READY",
        message: errMsg
      });
      var notReadyErr = new Error(errMsg);
      notReadyErr.code = "ACTOR_NOT_READY";
      throw notReadyErr;
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var enabledLore = (story.lorebook || []).filter(function (e) {
      return e && e.enabled && (String(e.title || "").trim() || String(e.content || "").trim());
    });
    if (enabledLore.length === 0) {
      throw new Error("Aggiungi o attiva almeno una voce nel Lorebook di questa storia prima di lanciare un evento.");
    }
    var chosen = enabledLore[(story.messages || []).length % enabledLore.length];
    var speaker = targetCharacterId
      ? mockStore.characters.find(function (c) { return c.id === targetCharacterId; })
      : null;
    if (!speaker) {
      var activeChars = (story.active_character_ids || [])
        .map(function (id) { return mockStore.characters.find(function (c) { return c.id === id; }); })
        .filter(Boolean);
      speaker = activeChars[0] || mockStore.characters[0];
    }
    if (!speaker) {
      throw new Error("Nessun personaggio AI disponibile.");
    }
    var aiMsg = {
      id: nextId("msg_a"),
      role: "assistant",
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      avatar_initials: speaker.avatar_initials,
      avatar_accent: speaker.avatar_accent,
      active_variant: 0,
      variants: [""],
      timestamp: nowHm()
    };
    aiMsg.event_title = chosen.title || "Voce Lorebook";
    story.messages.push(aiMsg);
    emitFallbackEvent("chat_stream_event", {
      event: "director_status",
      story_id: story.id,
      status: "event_triggered",
      lore_event_title: chosen.title || "Voce Lorebook",
      lore_event_cliche: "La pistola di Čechov",
      lore_event_summary: "Riaffiora in scena «" + (chosen.title || "Voce Lorebook") + "»."
    });
    var replyText = "*Un imprevisto legato a «" + (chosen.title || "Voce Lorebook") + "» spezzò l'equilibrio della scena, attirando subito l'attenzione di " + speaker.name + ".* «Aspetta… guarda lì. " + String(chosen.content || "").slice(0, 110) + "» *Attese in silenzio la tua prossima mossa.*";
    runFallbackStreamingReply(story, aiMsg, replyText, false, "");
    return {
      story_id: story.id,
      message_id: aiMsg.id,
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      variant_index: 0,
      variants_total: 1,
      simulated: true,
      story: clone(story),
      message: clone(aiMsg)
    };
  }

  async function sendChatMessage(storyId, input) {
    if (isTauriRuntime()) {
      return invokeRequired("send_chat_message", { storyId: storyId, input: input || {} });
    }
    var inp = input || {};
    var useSim = Boolean(inp.use_simulation);
    if (!useSim && mockStore.dual_ai.actor_status !== "ready") {
      var errMsg = "L'AI Attore non è ancora pronta. Scarica e avvia un modello in «Modelli AI», oppure attiva «Prova simulata».";
      emitFallbackEvent("chat_stream_event", {
        type: "error",
        story_id: storyId,
        code: "ACTOR_NOT_READY",
        message: errMsg
      });
      var notReadyErr = new Error(errMsg);
      notReadyErr.code = "ACTOR_NOT_READY";
      throw notReadyErr;
    }

    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var content = String(inp.content || "").trim();
    if (!content) {
      throw new Error("Scrivi un'azione o una battuta prima di inviare.");
    }

    var targetChar = inp.target_character_id
      ? mockStore.characters.find(function (c) { return c.id === inp.target_character_id; })
      : null;
    var speaker = targetChar;
    if (!speaker) {
      var activeChars = story.active_character_ids
        .map(function (id) { return mockStore.characters.find(function (c) { return c.id === id; }); })
        .filter(Boolean);
      if (activeChars.length === 0 && mockStore.characters.length > 0) {
        activeChars = [mockStore.characters[0]];
      }
      if (activeChars.length === 0) {
        throw new Error("Nessun personaggio AI disponibile.");
      }
      if (activeChars.length === 1) {
        speaker = activeChars[0];
      } else {
        var lastAi = story.messages.slice().reverse().find(function (m) { return m.role === "assistant"; });
        speaker = (lastAi && activeChars.find(function (c) { return c.id !== lastAi.speaker_id; })) || activeChars[0];
      }
    }

    var persona = mockStore.personas.find(function (p) {
      return p.id === (inp.user_persona_id || story.user_persona_id);
    }) || mockStore.personas[0];

    var timeLabel = nowHm();
    story.messages.push({
      id: nextId("msg_u"),
      role: "user",
      speaker_id: persona ? persona.id : "persona_user",
      speaker_name: persona ? persona.name : "Utente",
      avatar_initials: persona ? persona.avatar_initials : "TU",
      avatar_accent: persona ? persona.avatar_accent : "#8E8578",
      active_variant: 0,
      variants: [content],
      timestamp: timeLabel
    });

    var aiMsg = {
      id: nextId("msg_a"),
      role: "assistant",
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      avatar_initials: speaker.avatar_initials,
      avatar_accent: speaker.avatar_accent,
      active_variant: 0,
      variants: [""],
      timestamp: timeLabel
    };
    story.messages.push(aiMsg);

    var fullReply = buildSimulatedReply(story, speaker.name, content, story.messages.length);
    runFallbackStreamingReply(story, aiMsg, fullReply, false, content);
    return {
      story_id: story.id,
      message_id: aiMsg.id,
      speaker_id: speaker.id,
      speaker_name: speaker.name,
      variant_index: 0,
      variants_total: 1,
      simulated: useSim,
      story: clone(story),
      message: null
    };
  }

  async function regenerateChatVariant(storyId, messageId, useSimulation) {
    if (isTauriRuntime()) {
      return invokeRequired("regenerate_chat_variant", {
        storyId: storyId,
        messageId: messageId,
        useSimulation: Boolean(useSimulation)
      });
    }
    if (!useSimulation && mockStore.dual_ai.actor_status !== "ready") {
      var errMsg = "L'AI Attore non è ancora pronta. Avvia un modello in «Modelli AI» oppure attiva «Prova simulata».";
      emitFallbackEvent("chat_stream_event", {
        type: "error",
        story_id: storyId,
        code: "ACTOR_NOT_READY",
        message: errMsg
      });
      throw new Error(errMsg);
    }
    var story = mockStore.stories.find(function (s) { return s.id === storyId; });
    if (!story) {
      throw new Error("Storia non trovata.");
    }
    var idx = story.messages.findIndex(function (m) { return m.id === messageId; });
    if (idx < 0) {
      throw new Error("Messaggio non trovato.");
    }
    var msg = story.messages[idx];
    var prevUser = story.messages.slice(0, idx).reverse().find(function (m) { return m.role === "user"; });
    var userText = prevUser && prevUser.variants ? prevUser.variants[prevUser.active_variant] : "";
    var speaker = mockStore.characters.find(function (c) { return c.id === msg.speaker_id; }) || mockStore.characters[0];
    var speakerName = speaker ? speaker.name : (msg.speaker_name || "Personaggio AI");
    var variantText = buildSimulatedReply(story, speakerName, userText, msg.variants.length);
    msg.variants.push("");
    msg.active_variant = msg.variants.length - 1;
    runFallbackStreamingReply(story, msg, variantText, true, userText);
    return {
      story_id: story.id,
      message_id: msg.id,
      speaker_id: msg.speaker_id,
      speaker_name: msg.speaker_name,
      variant_index: msg.active_variant,
      variants_total: msg.variants.length,
      simulated: Boolean(useSimulation),
      story: null,
      message: clone(msg)
    };
  }

  async function stopGeneration(storyId) {
    if (isTauriRuntime()) {
      return invokeRequired("stop_generation", { storyId: storyId });
    }
    var entry = fallbackStreamState[storyId];
    if (entry) {
      clearInterval(entry.timer);
      delete fallbackStreamState[storyId];
      entry.message.interrupted = true;
      emitFallbackEvent("chat_stream_event", {
        type: "message_done",
        story_id: storyId,
        message: clone(entry.message),
        stopped: true,
        is_regeneration: entry.isRegen
      });
    }
    return { stopped: true, story_id: storyId };
  }

  /* ========================================================================
     Fase 4b — Aggiornamenti Online (GitHub) & Offline (.zip)
     ======================================================================== */
  var fallbackUpdateJobTimer = null;
  var fallbackUpdateJobs = {};

  function parseAlphaSemver(raw) {
    var clean = String(raw || "").trim().replace(/^v/i, "");
    var m = clean.match(/^(\d+)\.(\d+)\.(\d+)(?:-([a-zA-Z]+)\.?(\d+)?)?/);
    if (!m) {
      return null;
    }
    var preTag = (m[4] || "").toLowerCase();
    var preRank = 4;
    if (preTag === "dev") { preRank = 0; }
    else if (preTag === "alpha") { preRank = 1; }
    else if (preTag === "beta") { preRank = 2; }
    else if (preTag === "rc") { preRank = 3; }
    else if (preTag) { preRank = 1; }
    return [
      Number(m[1]),
      Number(m[2]),
      Number(m[3]),
      preRank,
      m[5] ? Number(m[5]) : 0
    ];
  }

  function compareFallbackVersions(a, b) {
    var pa = parseAlphaSemver(a);
    var pb = parseAlphaSemver(b);
    if (!pa || !pb) {
      return null;
    }
    for (var i = 0; i < pa.length; i += 1) {
      if (pa[i] > pb[i]) { return 1; }
      if (pa[i] < pb[i]) { return -1; }
    }
    return 0;
  }

  async function getUpdatesStatus() {
    if (isTauriRuntime()) {
      return invokeRequired("get_updates_status", {});
    }
    return clone(mockStore.updates);
  }

  async function setUpdateIncludePrereleases(include) {
    if (isTauriRuntime()) {
      return invokeRequired("set_update_include_prereleases", { include: Boolean(include) });
    }
    mockStore.updates.include_prereleases = Boolean(include);
    mockStore.updates.message = Boolean(include)
      ? "Build pre-release (alpha / rc) consentite: premi «Controlla su GitHub» per verificare."
      : "Build pre-release (alpha / rc) disattivate: verranno mostrate e scaricate solo le release stabili.";
    return clone(mockStore.updates);
  }

  async function checkGithubUpdates() {
    if (isTauriRuntime()) {
      return invokeRequired("check_github_updates", {});
    }
    mockStore.updates.checked_at = nowIso();
    mockStore.updates.status = "up_to_date";
    mockStore.updates.update_available = false;
    mockStore.updates.latest_version = mockStore.updates.current_version;
    mockStore.updates.message = "Anteprima browser offline: sei già alla versione v" + mockStore.updates.current_version + ". Avvia AI-Chara-Play.exe per interrogare GitHub Releases o carica un pacchetto .zip.";
    return clone(mockStore.updates);
  }

  async function browseUpdateZip() {
    if (isTauriRuntime()) {
      return invokeRequired("browse_update_zip", {});
    }
    return { cancelled: true, file_path: null };
  }

  async function inspectLocalUpdateZip(filePath) {
    if (isTauriRuntime()) {
      return invokeRequired("inspect_local_update_zip", { filePath: filePath });
    }
    var cleanPath = String(filePath || "").trim();
    if (!cleanPath || !/\.zip$/i.test(cleanPath)) {
      throw new Error("Indica un percorso valido di un pacchetto con estensione .zip.");
    }
    var baseName = cleanPath.split(/[\\/]/).pop() || "AI-Chara-Play-update.zip";
    var verMatch = baseName.match(/v?(\d+\.\d+\.\d+(?:-[a-zA-Z]+\.?\d*)?)/);
    var detectedVer = verMatch ? verMatch[1] : mockStore.updates.current_version;
    var cmp = compareFallbackVersions(detectedVer, mockStore.updates.current_version);
    var comparison = cmp === 1 ? "newer" : (cmp === 0 ? "same" : (cmp === -1 ? "older" : "unknown"));
    var warning = "";
    if (comparison === "same") {
      warning = "Questo pacchetto contiene la stessa versione già installata (v" + detectedVer + ").";
    } else if (comparison === "older") {
      warning = "Attenzione: questo pacchetto (v" + detectedVer + ") è precedente alla versione attuale (v" + mockStore.updates.current_version + ").";
    }
    return {
      file_path: cleanPath,
      file_name: baseName,
      version: detectedVer,
      current_version: mockStore.updates.current_version,
      comparison: comparison,
      warning: warning,
      size_mb: 14.6,
      sha256: "8f4b2e19c0a3d7f6e5b1c2d3a4f5e60718293a4b5c6d7e8f9a0b1c2d3e4f5a6b",
      file_count: 2,
      will_update: ["AI-Chara-Play.exe", "WebView2Loader.dll"],
      protected_dirs: ["data", "models", "runtime"],
      valid: true
    };
  }

  async function applyLocalUpdateZip(filePath, relaunch) {
    if (isTauriRuntime()) {
      return invokeRequired("apply_local_update_zip", {
        filePath: filePath,
        relaunch: relaunch !== false
      });
    }
    var cleanPath = String(filePath || "").trim();
    if (!cleanPath || !/\.zip$/i.test(cleanPath)) {
      throw new Error("Percorso pacchetto .zip non valido.");
    }
    var baseName = cleanPath.split(/[\\/]/).pop() || "";
    var verMatch = baseName.match(/v?(\d+\.\d+\.\d+(?:-[a-zA-Z]+\.?\d*)?)/);
    var targetVer = verMatch ? verMatch[1] : mockStore.updates.current_version;
    return {
      applying: true,
      version: targetVer,
      message: "Anteprima browser: installazione da pacchetto .zip simulata (in AI-Chara-Play.exe verrà eseguito l'aggiornamento con protezione di data/, models/ e runtime/)."
    };
  }

  async function downloadGithubUpdate(tag) {
    if (isTauriRuntime()) {
      return invokeRequired("download_github_update", { tag: tag || null });
    }
    if (fallbackUpdateJobTimer) {
      clearInterval(fallbackUpdateJobTimer);
      fallbackUpdateJobTimer = null;
    }
    var jobId = nextId("upd");
    var targetVer = String(tag || mockStore.updates.latest_version || mockStore.updates.current_version).replace(/^v/i, "");
    var totalMb = 15;
    fallbackUpdateJobs[jobId] = {
      job_id: jobId,
      tag: tag || ("v" + targetVer),
      version: targetVer,
      status: "downloading",
      cancelled: false
    };
    emitFallbackEvent("update_download_progress", {
      job_id: jobId,
      tag: tag || ("v" + targetVer),
      version: targetVer,
      status: "downloading",
      percent: 10,
      downloaded_mb: 1.5,
      total_mb: totalMb,
      speed_mb_s: 12.5,
      eta_seconds: 65,
      message: "Scaricamento pacchetto da GitHub Releases…"
    });

    var pct = 10;
    fallbackUpdateJobTimer = setInterval(function () {
      var job = fallbackUpdateJobs[jobId];
      if (!job || job.cancelled) {
        clearInterval(fallbackUpdateJobTimer);
        fallbackUpdateJobTimer = null;
        return;
      }
      pct = Math.min(100, pct + 30);
      var dlMb = Number((totalMb * (pct / 100)).toFixed(1));
      if (pct >= 100) {
        clearInterval(fallbackUpdateJobTimer);
        fallbackUpdateJobTimer = null;
        emitFallbackEvent("update_download_progress", {
          job_id: jobId,
          tag: job.tag,
          version: targetVer,
          status: "ready",
          percent: 100,
          downloaded_mb: totalMb,
          total_mb: totalMb,
          speed_mb_s: 14.2,
          eta_seconds: 0,
          sha256_verified: true,
          sha256: "8f4b2e19c0a3d7f6e5b1c2d3a4f5e60718293a4b5c6d7e8f9a0b1c2d3e4f5a6b",
          message: "Pacchetto verificato (SHA-256) e pronto per l'installazione."
        });
      } else {
        emitFallbackEvent("update_download_progress", {
          job_id: jobId,
          tag: job.tag,
          version: targetVer,
          status: "downloading",
          percent: pct,
          downloaded_mb: dlMb,
          total_mb: totalMb,
          speed_mb_s: 13.8,
          eta_seconds: Math.max(1, Math.round((totalMb - dlMb) / 13.8)),
          message: "Scaricamento pacchetto da GitHub Releases…"
        });
      }
    }, 360);

    return {
      job_id: jobId,
      tag: tag || ("v" + targetVer),
      version: targetVer,
      status: "downloading",
      message: "Scaricamento avviato…"
    };
  }

  async function cancelGithubUpdate(jobId) {
    if (isTauriRuntime()) {
      return invokeRequired("cancel_github_update", { jobId: jobId });
    }
    if (fallbackUpdateJobTimer) {
      clearInterval(fallbackUpdateJobTimer);
      fallbackUpdateJobTimer = null;
    }
    if (jobId && fallbackUpdateJobs[jobId]) {
      fallbackUpdateJobs[jobId].cancelled = true;
    }
    emitFallbackEvent("update_download_progress", {
      job_id: jobId,
      status: "cancelled",
      percent: 0,
      message: "Scaricamento annullato."
    });
    return { cancelled: true, job_id: jobId };
  }

  async function applyGithubUpdate(jobId, relaunch) {
    if (isTauriRuntime()) {
      return invokeRequired("apply_github_update", {
        jobId: jobId,
        relaunch: relaunch !== false
      });
    }
    var job = jobId && fallbackUpdateJobs[jobId];
    var targetVer = (job && job.version) || mockStore.updates.latest_version || mockStore.updates.current_version;
    return {
      applying: true,
      version: targetVer,
      message: "Anteprima browser: installazione da GitHub simulata (in AI-Chara-Play.exe verrà sostituito l'eseguibile con riavvio automatico)."
    };
  }

  var fallbackLanState = {
    enabled: false,
    running: false,
    auto_start: false,
    port_mode: "auto",
    manual_port: 8780,
    active_port: 8780,
    selected_interface_ip: "192.168.1.42",
    interfaces: [
      { name: "Wi-Fi", ip: "192.168.1.42", kind: "wifi", is_preferred: true }
    ],
    lan_url: "https://192.168.1.42:8780",
    security_code: "3F9A 11C7 E02B 84D5 6A10",
    qr_payload: "aicp://pair?host=192.168.1.42&port=8780&v=3&k=" + "3f9a11c7e02b84d56a10".padEnd(64, "0"),
    qr_svg: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 21 21' width='184' height='184'><rect width='21' height='21' fill='#ffffff'/><rect x='2' y='2' width='5' height='5' fill='#121114'/><rect x='14' y='2' width='5' height='5' fill='#121114'/><rect x='2' y='14' width='5' height='5' fill='#121114'/><rect x='9' y='9' width='3' height='3' fill='#121114'/></svg>",
    pin_display: "482-915",
    pin_mode: "temporary",
    active_devices: [],
    active_sessions: 0,
    last_error: null
  };

  async function getLanStatus() {
    if (isTauriRuntime()) {
      return invokeRequired("get_lan_status");
    }
    return clone(fallbackLanState);
  }

  async function setLanEnabled(enabled) {
    if (isTauriRuntime()) {
      return invokeRequired("set_lan_enabled", { enabled: Boolean(enabled) });
    }
    fallbackLanState.enabled = Boolean(enabled);
    fallbackLanState.running = Boolean(enabled);
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function setLanAutoStart(enabled) {
    if (isTauriRuntime()) {
      return invokeRequired("set_lan_auto_start", { enabled: Boolean(enabled) });
    }
    fallbackLanState.auto_start = Boolean(enabled);
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function setLanPortConfig(portMode, manualPort) {
    if (isTauriRuntime()) {
      return invokeRequired("set_lan_port_config", {
        portMode: portMode,
        manualPort: manualPort != null ? Number(manualPort) : null
      });
    }
    fallbackLanState.port_mode = portMode === "manual" ? "manual" : "auto";
    if (manualPort != null) {
      fallbackLanState.manual_port = Number(manualPort);
    }
    fallbackLanState.active_port = fallbackLanState.port_mode === "manual"
      ? fallbackLanState.manual_port
      : 8780;
    fallbackLanState.lan_url = "https://" + fallbackLanState.selected_interface_ip + ":" + fallbackLanState.active_port;
    fallbackLanState.qr_payload = "aicp://pair?host=" + fallbackLanState.selected_interface_ip + "&port=" + fallbackLanState.active_port + "&v=3&k=" + "3f9a11c7e02b84d56a10".padEnd(64, "0");
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function setLanInterface(ip) {
    if (isTauriRuntime()) {
      return invokeRequired("set_lan_interface", { ip: ip });
    }
    fallbackLanState.selected_interface_ip = String(ip || "192.168.1.42");
    fallbackLanState.lan_url = "https://" + fallbackLanState.selected_interface_ip + ":" + fallbackLanState.active_port;
    fallbackLanState.qr_payload = "aicp://pair?host=" + fallbackLanState.selected_interface_ip + "&port=" + fallbackLanState.active_port + "&v=3&k=" + "3f9a11c7e02b84d56a10".padEnd(64, "0");
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function regenerateLanPin(customPin) {
    if (isTauriRuntime()) {
      return invokeRequired("regenerate_lan_pin", { customPin: customPin || null });
    }
    var digits = customPin ? String(customPin).replace(/\D/g, "") : "";
    if (digits.length === 6) {
      fallbackLanState.pin_display = digits.slice(0, 3) + "-" + digits.slice(3);
      fallbackLanState.pin_mode = "custom";
    } else {
      var rnd = String(Math.floor(100000 + Math.random() * 900000));
      fallbackLanState.pin_display = rnd.slice(0, 3) + "-" + rnd.slice(3);
      fallbackLanState.pin_mode = "temporary";
    }
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function disconnectLanDevice(deviceId) {
    if (isTauriRuntime()) {
      return invokeRequired("disconnect_lan_device", { deviceId: deviceId });
    }
    fallbackLanState.active_devices = fallbackLanState.active_devices.filter(function (d) { return d.id !== deviceId; });
    fallbackLanState.active_sessions = fallbackLanState.active_devices.length;
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  async function disconnectAllLanDevices() {
    if (isTauriRuntime()) {
      return invokeRequired("disconnect_all_lan_devices");
    }
    fallbackLanState.active_devices = [];
    fallbackLanState.active_sessions = 0;
    emitFallbackEvent("lan_state_changed", clone(fallbackLanState));
    return clone(fallbackLanState);
  }

  global.CharaTauri = {
    isTauriRuntime: isTauriRuntime,
    getAppInfo: getAppInfo,
    windowMinimize: windowMinimize,
    windowToggleMaximize: windowToggleMaximize,
    windowIsMaximized: windowIsMaximized,
    windowClose: windowClose,
    openPortableFolder: openPortableFolder,
    openModelPage: openModelPage,
    onWindowResized: onWindowResized,
    onEvent: onEvent,

    getMigrationStatus: getMigrationStatus,
    getPreferences: getPreferences,
    updatePreferences: updatePreferences,
    getDirectorEnabled: getDirectorEnabled,
    setDirectorEnabled: setDirectorEnabled,

    getRuntimeStatus: getRuntimeStatus,
    installRuntime: installRuntime,
    uninstallRuntime: uninstallRuntime,
    listModelsCatalog: listModelsCatalog,
    downloadModel: downloadModel,
    cancelModelDownload: cancelModelDownload,
    browseGgufFile: browseGgufFile,
    importLocalModel: importLocalModel,
    activateModel: activateModel,
    deleteModel: deleteModel,
    extractAppearanceFromImages: extractAppearanceFromImages,
    cancelVisionExtraction: cancelVisionExtraction,
    startAiRole: startAiRole,
    stopAiRole: stopAiRole,

    listPersonas: listPersonas,
    createPersona: createPersona,
    updatePersona: updatePersona,
    setDefaultPersona: setDefaultPersona,
    deletePersona: deletePersona,

    listCharacters: listCharacters,
    createCharacter: createCharacter,
    updateCharacter: updateCharacter,
    deleteCharacter: deleteCharacter,

    listScenarios: listScenarios,
    createScenario: createScenario,
    updateScenario: updateScenario,
    deleteScenario: deleteScenario,

    listStories: listStories,
    getStory: getStory,
    createStory: createStory,
    updateStorySettings: updateStorySettings,
    deleteStory: deleteStory,

    sendSimulatedMessage: sendSimulatedMessage,
    regenerateSimulatedVariant: regenerateSimulatedVariant,
    startStoryWithAi: startStoryWithAi,
    triggerLoreEvent: triggerLoreEvent,
    sendChatMessage: sendChatMessage,
    regenerateChatVariant: regenerateChatVariant,
    stopGeneration: stopGeneration,
    editMessage: editMessage,
    setMessageVariant: setMessageVariant,
    rewindStory: rewindStory,
    undoRewind: undoRewind,
    continueStory: continueStory,
    listBackups: listBackups,
    createBackup: createBackup,
    restoreBackup: restoreBackup,

    updateMemory: updateMemory,
    regenerateDirectorMemory: regenerateDirectorMemory,
    listLorebook: listLorebook,
    createLorebookEntry: createLorebookEntry,
    extractLorebookFromMessage: extractLorebookFromMessage,
    updateLorebookEntry: updateLorebookEntry,
    deleteLorebookEntry: deleteLorebookEntry,

    exportStory: exportStory,
    browseChatImportFile: browseChatImportFile,
    listExportFiles: listExportFiles,
    inspectChatImportFile: inspectChatImportFile,
    importChatFromFile: importChatFromFile,

    getUpdatesStatus: getUpdatesStatus,
    setUpdateIncludePrereleases: setUpdateIncludePrereleases,
    checkGithubUpdates: checkGithubUpdates,
    browseUpdateZip: browseUpdateZip,
    inspectLocalUpdateZip: inspectLocalUpdateZip,
    applyLocalUpdateZip: applyLocalUpdateZip,
    downloadGithubUpdate: downloadGithubUpdate,
    cancelGithubUpdate: cancelGithubUpdate,
    applyGithubUpdate: applyGithubUpdate,

    getLanStatus: getLanStatus,
    setLanEnabled: setLanEnabled,
    setLanAutoStart: setLanAutoStart,
    setLanPortConfig: setLanPortConfig,
    setLanInterface: setLanInterface,
    regenerateLanPin: regenerateLanPin,
    disconnectLanDevice: disconnectLanDevice,
    disconnectAllLanDevices: disconnectAllLanDevices
  };
})(window);
