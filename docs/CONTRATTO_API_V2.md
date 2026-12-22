# AI Chara-Play v2.0 — Contratto API & Architettura Nativa

**Versione contratto:** `2.4.0-alpha.3` (collegamento cifrato `aicp-lan-v3`, copie di sicurezza, «Torna qui» annullabile, «Fai continuare»; vedi §12. Base `2.3.0`: Scudo Lingua Italiana, Auto-Lorebook, Rigenera Memoria, blocco invio con AI spente + avvio remoto Wi-Fi LAN `/api/v2/lan/ai/start`, ottimizzazione RAM `llama-server`, Gemma 4 26B-A4B & fix `--jinja`/`--reasoning off`, updater diretto GitHub su Android, filtro pre-release, logo ufficiale Windows su Android)  
**Responsabile Backend:** Dario (`dario-motore-ai_locale`)  
**Destinatari:** Viola (`desktop/ui/`), Divisione Android (`android/`), Pietro (QA), Maria Grazia (Sicurezza)

Questo documento definisce il contratto ufficiale tra il backend locale in **Rust + Tauri v2** (`desktop/src-tauri/`), l'interfaccia desktop "Salotto Letterario" (`desktop/ui/`) e la futura app companion **Android `.apk`** (`android/`).

---

## 1. Architettura Generale v2.0

AI Chara-Play v2.0 è un'applicazione **100% portatile per Windows** (eseguibile unico `AI-Chara-Play.exe`, zero installazione, zero file `.bat`, zero Python) affiancata da una companion app nativa Android (`.apk` in Kotlin + Jetpack Compose) operativa esclusivamente sulla stessa rete Wi-Fi domestica.

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  AI-Chara-Play.exe (Rust + Tauri v2, portatile Windows)                 │
│                                                                         │
│  ┌──────────────────────────────┐     IPC Tauri v2 (in-process)         │
│  │ desktop/ui/ (WebView2 nativo)│ ◄──────────────────────────────────►  │
│  │ Salotto Letterario           │                                       │
│  └──────────────────────────────┘   ┌─────────────────────────────────┐ │
│                                     │ Backend Rust (src-tauri)        │ │
│  ┌──────────────────────────────┐   │ - Gestore cartelle portatili    │ │
│  │ Android .apk (solo Wi-Fi LAN)│◄─►│ - SQLite locale (rusqlite)      │ │
│  │ QR Code + PIN (Fase 5)       │   │ - Orchestratore Doppia AI       │ │
│  └──────────────────────────────┘   │ - Server HTTP/SSE axum (Fase 5) │ │
│     HTTPS/SSE solo RFC 1918 / ULA   └───────┬────────────────┬────────┘ │
└─────────────────────────────────────────────┼────────────────┼──────────┘
                                              │                │
                         http://127.0.0.1:8771│                │http://127.0.0.1:8772
                                              ▼                ▼
                              ┌───────────────────┐  ┌────────────────────┐
                              │ llama-server      │  │ llama-server       │
                              │ AI Attore         │  │ AI Regista         │
                              │ 100% GPU CUDA     │  │ 100% RAM / CPU     │
                              │ 16 GB VRAM target │  │ 32 GB RAM target   │
                              └───────────────────┘  └────────────────────┘
```

### 1.1 Canale Desktop (IPC Tauri v2)
- L'interfaccia desktop (`desktop/ui/`) comunica con il backend Rust tramite **IPC Tauri v2** (`window.__TAURI__.core.invoke(...)`), con `app.withGlobalTauri: true` e **CSP restrittiva** (nessuna risorsa esterna, nessun `eval`, nessun permesso shell/filesystem generico).
- La finestra principale `"main"` è creata dal backend Rust con `decorations(false)`, `resizable(true)`, `shadow(true)` e barra del titolo personalizzata coerente col design **Salotto Letterario** (`#121114`).
- Tutti i dati di WebView2 vengono confinati in `data/webview2/` dentro la cartella portatile tramite `.data_directory(...)`, senza sporcare `%AppData%`.

### 1.2 Canale Companion Android `.apk` (HTTPS/SSE Locale `axum` — Fase 5)
- Per collegare lo smartphone Android (`.apk` nativo) o un browser mobile di fallback, il backend esporrà su richiesta un server **HTTPS/SSE locale (`axum`, TLS)** legato **esclusivamente** alla rete Wi-Fi privata:
  - Reti autorizzate: **RFC 1918** (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), **IPv6 ULA** (`fc00::/7`) e loopback (`127.0.0.1` / `::1`).
  - Ogni richiesta proveniente da indirizzi non privati viene rifiutata con `403 Forbidden`.
  - Abbinamento obbligatorio tramite **QR Code + PIN temporaneo** e scambio di **token di sessione** a scadenza.
  - Mai esposto su Internet pubblico, zero relay cloud, zero telemetria.

---

## 2. Separazione Hardware Doppia AI (`llama-server`)

Il motore narrativo orchestra due processi distinti `llama-server` (da `runtime/`) confinati rigorosamente su `127.0.0.1`:

| Ruolo | Endpoint locale | Hardware dedicato | Compito principale | Stato Fase 1 |
|---|---|---|---|---|
| **AI Attore** | `http://127.0.0.1:8771` | **GPU CUDA (16 GB VRAM target — RTX 5070 Ti)** (`--n-gpu-layers 999 --flash-attn auto --ctx-size 8192`) | Generazione narrativa fluida in italiano (streaming SSE), interpretazione personaggi e stile letterario | **Attivo (Fase 3+4)** |
| **AI Regista** | `http://127.0.0.1:8772` | **CPU + RAM (32 GB RAM target — Ryzen 5800X)** (`--n-gpu-layers 0 --threads <N> --ctx-size 4096`) | Regia asincrona tra i turni: memoria lunga, attivazione Lorebook, coerenza e paletti (disattivabile ON/OFF) | **Attivo (Fase 3+4)** |

**Regola di robustezza Windows:** ogni processo `llama-server` avviato dal backend sarà legato al ciclo di vita di `AI-Chara-Play.exe` (Job Object Win32 + shutdown ordinato) così da non lasciare mai processi orfani in VRAM o RAM alla chiusura.

---

## 3. Portabilità e Compatibilità SQLite con V1

### 3.1 Struttura cartelle portatili
In esecuzione distribuita, tutte le sottocartelle vengono create automaticamente accanto a `AI-Chara-Play.exe`:

```text
<portable_root>/
├── AI-Chara-Play.exe
├── data/
│   ├── ai_chara_play.db    (database SQLite storie, personaggi, Lorebook, impostazioni)
│   └── webview2/           (profilo isolato WebView2 portatile)
├── models/                 (modelli locali .gguf per Attore e Regista)
└── runtime/                (binari llama-server CUDA/CPU e librerie native)
```

In modalità sviluppo (`cargo run` / `cargo test` dentro `desktop/src-tauri/target/...`), la radice portatile viene indirizzata automaticamente su `desktop/portable_dev/` per non sporcare la cartella di build `target/`.

### 3.2 Compatibilità con il database V1 (`Project-Master_Legacy`)
- Il backend rileva e apre automaticamente un database V1 in `data/ai_chara_play.db` (prioritario) oppure nel nome storico `data/project_master.db` (anche in presenza di un segnaposto vuoto da 0 byte).
- **In Fase 2 (attivo):** prima di qualsiasi aggiornamento di schema (`ALTER TABLE` per eventuali colonne mancanti e normalizzazione record) viene sempre salvata una copia di sicurezza automatica in `data/backups/` (inclusi eventuali sidecar `-wal`/`-shm`), preservando il 100% di storie, messaggi, personaggi, personas, scenari e Lorebook della V1. Se `data/` non contiene alcun archivio precedente, viene creato `data/ai_chara_play.db` popolato con gli esempi iniziali pronti all'uso.

---

## 4. Sicurezza e Privacy (Vincoli Non Negoziabili)

- **Zero telemetria, zero cloud:** nessuna richiesta di rete verso l'esterno all'avvio o durante il roleplay (l'unico accesso esterno futuro sarà il download esplicito di un modello `.gguf` o verifica aggiornamento su richiesta diretta dell'utente).
- **Nessun segreto nei log:** PIN, token di sessione, percorsi sensibili non necessari e trascrizioni reali delle chat non vengono mai scritti nei log né esposti in chiaro.
- **Anti path-traversal:** il comando `open_portable_folder` accetta esclusivamente una enum whitelisted di 5 chiavi (`"root"`, `"data"`, `"models"`, `"runtime"`, `"exports"`), verifica che il percorso canonico resti confinato nella radice portatile e avvia `<SystemRoot>\explorer.exe` direttamente senza shell intermedia.
- **Istanza singola Windows:** un Mutex Win32 locale (`Local\AI_Chara_Play_V2_SingleInstance_Mutex`) impedisce l'avvio di doppie istanze e riporta in primo piano la finestra esistente.

---

## 5. Contratto Comandi Tauri — Fase 1 (`v2.0.0-alpha.1`)

Tutti i comandi sono invocabili dal frontend desktop tramite:
```js
const { invoke } = window.__TAURI__.core;
```

In caso di errore, ogni comando restituisce una `Promise` rifiutata con un messaggio leggibile in italiano (`String`).

---

### 5.1 `get_app_info`

Restituisce stato applicazione, percorsi portatili reali, esito del rilevamento non invasivo del database V1, riepilogo hardware locale e stato della Doppia AI.

- **Invocazione:** `invoke("get_app_info")`
- **Parametri:** nessuno
- **Risposta (`AppInfo` JSON):**

```json
{
  "app_name": "AI Chara-Play",
  "version": "2.0.0-alpha.1",
  "phase": "Fase 1 — Scheletro Nativo Portatile",
  "runtime_mode": "tauri-native-portable",
  "portable_root": "C:\\Percorso\\AI-Chara-Play",
  "paths": {
    "data_dir": "C:\\Percorso\\AI-Chara-Play\\data",
    "models_dir": "C:\\Percorso\\AI-Chara-Play\\models",
    "runtime_dir": "C:\\Percorso\\AI-Chara-Play\\runtime",
    "webview_data_dir": "C:\\Percorso\\AI-Chara-Play\\data\\webview2"
  },
  "legacy_db_detected": false,
  "legacy_db_name": null,
  "hardware": {
    "cpu_threads": 16,
    "ram_total_mb": 32768,
    "ram_used_mb": 11420,
    "gpu_name": "NVIDIA GeForce RTX 5070 Ti",
    "vram_total_mb": 16303,
    "vram_used_mb": 1024,
    "os": "Windows x86_64"
  },
  "dual_ai": {
    "actor_status": "stopped",
    "actor_device": "GPU CUDA (16 GB VRAM)",
    "actor_model_id": "cydonia-24b-v43-iq4xs",
    "actor_model_name": "Cydonia 24B v4.3 — Prosa Letteraria Uncensored (IQ4_XS)",
    "actor_vram_estimated_mb": 9938,
    "actor_status_message": "Modello pronto per l'avvio.",
    "director_enabled": true,
    "director_status": "stopped",
    "director_device": "CPU + RAM (32 GB RAM)",
    "director_model_id": "qwen35-4b-abliterated-regista-q4km",
    "director_model_name": "Qwen 3.5 4B Abliterated — Regista Leggero (Q4_K_M)",
    "director_ram_estimated_mb": 2537,
    "director_status_message": "Modello pronto per l'avvio.",
    "director_last_update_ms": 0
  }
}
```

#### Specifiche dei campi

| Campo | Tipo JSON | Descrizione |
|---|---|---|
| `app_name` | `string` | Nome prodotto (`"AI Chara-Play"`) |
| `version` | `string` | Versione semantica corrente (`"2.0.0-alpha.1"`) |
| `phase` | `string` | Descrizione breve della milestone attiva |
| `runtime_mode` | `string` | Valore fisso `"tauri-native-portable"` |
| `portable_root` | `string` | Percorso assoluto pulito della radice portatile |
| `paths.data_dir` | `string` | Percorso assoluto di `data/` |
| `paths.models_dir` | `string` | Percorso assoluto di `models/` |
| `paths.runtime_dir` | `string` | Percorso assoluto di `runtime/` |
| `paths.webview_data_dir` | `string` | Percorso assoluto di `data/webview2/` |
| `legacy_db_detected` | `boolean` | `true` se esiste `data/ai_chara_play.db` o `data/project_master.db` |
| `legacy_db_name` | `string \| null` | Nome del file DB rilevato (`"ai_chara_play.db"` o `"project_master.db"`), oppure `null` |
| `hardware.cpu_threads` | `number` | Numero di thread logici CPU disponibili |
| `hardware.ram_total_mb` | `number` | RAM fisica totale di sistema in MiB (`GlobalMemoryStatusEx`) |
| `hardware.ram_used_mb` | `number` | RAM fisica attualmente in uso in MiB (`GlobalMemoryStatusEx`) |
| `hardware.gpu_name` | `string \| null` | Nome GPU NVIDIA rilevato via `nvidia-smi` (oppure `null`) |
| `hardware.vram_total_mb` | `number \| null` | VRAM totale GPU NVIDIA in MiB (oppure `null`) |
| `hardware.vram_used_mb` | `number \| null` | VRAM usata GPU NVIDIA in MiB (oppure `null`) |
| `hardware.os` | `string` | Sistema operativo e architettura (es. `"Windows x86_64"`) |
| `dual_ai.actor_status` | `string` | Stato AI Attore (`"stopped"`, `"starting"`, `"ready"`, `"missing_runtime"`, `"missing_model"`, `"error"`, `"standby"`) |
| `dual_ai.actor_device` | `string` | Target hardware AI Attore |
| `dual_ai.actor_model_id` | `string \| null` | ID del modello attivo per l'Attore |
| `dual_ai.actor_model_name` | `string` | Nome leggibile del modello attivo per l'Attore |
| `dual_ai.actor_vram_estimated_mb` | `number` | Stima occupazione VRAM dell'Attore in MiB |
| `dual_ai.actor_status_message` | `string` | Messaggio di stato leggibile in italiano per l'Attore |
| `dual_ai.director_enabled` | `boolean` | Indica se l'AI Regista è abilitata |
| `dual_ai.director_status` | `string` | Stato AI Regista (`"stopped"`, `"disabled"`, `"starting"`, `"ready"`, `"updating"`, `"missing_runtime"`, `"missing_model"`, `"error"`, `"standby"`) |
| `dual_ai.director_device` | `string` | Target hardware AI Regista |
| `dual_ai.director_model_id` | `string \| null` | ID del modello attivo per la Regista |
| `dual_ai.director_model_name` | `string` | Nome leggibile del modello attivo per la Regista |
| `dual_ai.director_ram_estimated_mb` | `number` | Stima occupazione RAM della Regista in MiB |
| `dual_ai.director_status_message` | `string` | Messaggio di stato leggibile in italiano per la Regista |
| `dual_ai.director_last_update_ms` | `number` | Durata in millisecondi dell'ultimo aggiornamento memoria della Regista |

---

### 5.2 `window_minimize`

Riduce a icona la finestra principale nativa.

- **Invocazione:** `invoke("window_minimize")`
- **Parametri:** nessuno
- **Risposta:** `null` (`()`)

---

### 5.3 `window_toggle_maximize`

Alterna tra stato ingrandito (rispettoso della barra delle applicazioni di Windows) e stato ripristinato.

- **Invocazione:** `invoke("window_toggle_maximize")`
- **Parametri:** nessuno
- **Risposta:** `boolean` — nuovo stato della finestra (`true` se ora è ingrandita, `false` se ripristinata).

---

### 5.4 `window_is_maximized`

Restituisce lo stato attuale di ingrandimento della finestra principale (utile per sincronizzare l'icona del pulsante massimizza/ripristina al ridimensionamento o al doppio clic sulla titlebar).

- **Invocazione:** `invoke("window_is_maximized")`
- **Parametri:** nessuno
- **Risposta:** `boolean` (`true` se ingrandita, `false` altrimenti).

---

### 5.5 `window_close`

Chiude in modo pulito la finestra principale e termina l'applicazione.

- **Invocazione:** `invoke("window_close")`
- **Parametri:** nessuno
- **Risposta:** `null` (`()`)

---

### 5.6 `open_portable_folder`

Apre in **Esplora File di Windows** (`<SystemRoot>\explorer.exe`) una delle 5 cartelle portatili consentite.

- **Invocazione:** `invoke("open_portable_folder", { kind })`
- **Parametri:**
  - `kind`: `"root" | "data" | "models" | "runtime" | "exports"` (obbligatorio, case-sensitive minuscolo). Qualsiasi altro valore viene rifiutato in deserializzazione prima ancora di eseguire logica di sistema.
- **Risposta:** `null` (`()`)
- **Errori possibili:** parametro `kind` non valido, impossibile verificare/creare la cartella portatile, errore di avvio di `<SystemRoot>\explorer.exe`.

---

## 6. Comandi Tauri — Fase 2 (`v2.0.0-alpha.2`)

Estensione retrocompatibile per persistenza SQLite locale (`rusqlite`), migrazione V1, chat simulata, Lorebook, memoria ed esportazione:

| Gruppo | Comandi registrati (`invoke(...)`) |
|---|---|
| **Migrazione & Preferenze** | `get_migration_status`, `get_preferences`, `update_preferences`, `get_director_enabled`, `set_director_enabled` |
| **Profili Utente (Personas)** | `list_personas`, `create_persona`, `update_persona`, `set_default_persona`, `delete_persona` |
| **Personaggi AI** | `list_characters`, `create_character`, `update_character`, `delete_character` |
| **Scenari** | `list_scenarios`, `create_scenario`, `update_scenario`, `delete_scenario` |
| **Storie & Chat simulata** | `list_stories`, `get_story`, `create_story` (restituisce sempre `messages: []`, senza alcun primo messaggio automatico), `update_story_settings`, `delete_story`, `send_simulated_message`, `regenerate_simulated_variant`, `edit_message`, `set_message_variant`, `rewind_story` |
| **Memoria & Lorebook** | `update_memory`, `list_lorebook`, `create_lorebook_entry`, `update_lorebook_entry`, `delete_lorebook_entry` |
| **Esportazione** | `export_story(story_id, format: "md" \| "txt" \| "html" \| "json")` — salva in `data/exports/` neutralizzando nomi riservati Windows e facendo escape HTML preventivo anti-XSS; il formato `"json"` esporta lo schema lossless `ai_chara_play_chat_v1` completo di impostazioni, memoria, Lorebook, varianti messaggi e snapshot dei partecipanti |

---

## 7. Comandi & Eventi Tauri — Fase 3+4 (`v2.0.0-alpha.3` → `v2.0.0-alpha.5`)

Tutti i 40 comandi delle Fasi 1–2 restano invariati e retrocompatibili (inclusi `send_simulated_message` e `regenerate_simulated_variant`). `create_story` crea sempre una storia vuota (`messages: []`) così l'utente può scegliere se scrivere il primo turno o cedere la prima mossa all'AI tramite `start_story_with_ai`. `SendMessageInput` aggiunge il campo opzionale `use_simulation?: boolean` (default `false`).

### 7.1 Gestore Runtime binario `llama-server`

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `get_runtime_status` | nessuno | `{ status: "ready" \| "partial" \| "missing" \| "installing", message, cuda_ready, cpu_ready, cuda_path, cpu_path, active_job_id, install_percent, eta_seconds }` (`eta_seconds: number \| null`) |
| `install_runtime` | `{ includeCuda: bool, includeCpu: bool }` | `{ job_id, status, message }` — scarica via HTTPS-only da `ggml-org/llama.cpp`, estrae in sicurezza (anti zip-slip/symlink) in `runtime/cuda` e `runtime/cpu`, pulisce `_tmp_download/` |
| `uninstall_runtime` | nessuno | `RuntimeUninstallResult`: `{ uninstalled: bool, removed_entries: number, message: string, runtime_status: RuntimeStatus }` — ferma prima Attore e Regista, rifiuta se un'installazione è `"running"`, elimina ogni file/sottocartella (`cuda/`, `cpu/`, `_tmp_download/`) e unlinka eventuali symlink/junction senza seguirli all'esterno, mantenendo `runtime/` vuota e aggiornando i metadati (`missing_runtime`) |

- **Evento Tauri `"runtime_install_progress"`:** `{ job_id, status, percent, downloaded_mb, total_mb, speed_mb_s, eta_seconds, message, release_tag }` (`eta_seconds: number | null`, `Some(0)` al completamento)

### 7.2 Gestore Modelli `.gguf`

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `list_models_catalog` | nessuno | Lista di `CatalogModelView`: `{ id, role, name, badge, size_gb, mem_estimated_mb, description, status, file_path, source, in_models_dir, download_progress, job_id }` (`status`: `"not_installed" \| "downloading" \| "installed" \| "active"`) |
| `download_model` | `{ modelId: string }` | `{ job_id, model_id, total_bytes }` — verifica spazio libero via `GetDiskFreeSpaceExW` (+512 MiB margine), streaming HTTPS su `.part`, check magic `GGUF`, rename atomico |
| `cancel_model_download` | `{ jobId: string }` | `{ cancelled: bool, job_id }` |
| `browse_gguf_file` | nessuno | `{ cancelled: bool, file_path: string \| null }` — finestra nativa Win32 `GetOpenFileNameW` senza console |
| `import_local_model` | `{ filePath: string, role: "actor" \| "director", displayName?: string }` | `InstalledModel` validato (`estensione .gguf` + header `GGUF`) |
| `activate_model` | `{ modelId: string, role: "actor" \| "director" }` | `{ model, instance_status, status_message }` — attiva in transazione e avvia/riavvia `llama-server` |
| `delete_model` | `{ modelId: string }` | `{ deleted, id, role, file_deleted, message }` — arresta prima eventuale `llama-server` attivo; cancella da disco `.gguf` ed eventuale residuo `<filename>.part` solo se non symlink e dentro `models/`; aggiorna subito lo stato Doppia AI |

- **Evento Tauri `"model_download_progress"`:** `{ job_id, model_id, percent, downloaded_mb, total_mb, speed_mb_s, eta_seconds, status, message }` (`eta_seconds: number | null`, `Some(0)` al completamento)

### 7.3 Orchestratore Doppia AI, Chat Streaming & Regia

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `start_ai_role` | `{ role: "actor" \| "director" }` | `RoleInstanceSnapshot`: `{ role, status, status_message, model_id, model_name, mem_estimated_mb, last_update_ms }` |
| `stop_ai_role` | `{ role: "actor" \| "director" }` | `RoleInstanceSnapshot` |
| `start_story_with_ai` | `{ storyId: string, targetCharacterId?: string \| null, useSimulation?: bool \| null }` | `ChatStartResult`: `{ story_id, message_id, speaker_id, speaker_name, variant_index, variants_total, simulated, story, message }` — utilizzabile solo quando `story.messages` è vuoto (altrimenti errore `"La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."`). Se `useSimulation: true` inserisce la sola apertura `assistant` simulata ed emette `message_start`/`token`/`message_done`; altrimenti richiede Attore `ready` (errore `ACTOR_NOT_READY: ...` se assente), usa `build_actor_prompt` con turno sintetico non salvato in DB e avvia streaming SSE reale + regia asincrona |
| `trigger_lore_event` | `{ storyId: string, targetCharacterId?: string \| null, useSimulation?: bool \| null }` | `ChatStartResult` — chiede subito all'AI Regista di ideare un evento sfruttando una voce abilitata del Lorebook e i classici cliché calibrati sullo stile (richiede almeno 1 voce Lorebook abilitata; in modalità reale richiede Attore + Regista pronti, in *Prova simulata* genera un evento simulato). Emette `director_status` (`event_planning` → `event_triggered`) + streaming risposta dell'AI Attore |
| `extract_lorebook_event_from_message` | `{ storyId: string, messageId: string, useSimulation?: bool \| null }` | `LorebookEntry` — l'AI Regista (CPU/RAM) trasforma il fumetto indicato (utente o AI) in una nuova voce Lorebook abilitata (`title`, 2–6 `keywords`, `content` ≤ 480 caratteri, `always_active`), escludendo sempre i pensieri privati `((...))` e rifiutando messaggi vuoti o di soli pensieri privati. In modalità reale richiede la Regista attiva e pronta (altrimenti errore `DIRECTOR_NOT_READY: …`); in *Prova simulata* crea una voce di prova senza AI. Se il JSON del Regista è troncato o non valido salva comunque una voce di ripiego pulita. Emette `director_status` (`lore_extracting` → `ready`) e `stories_changed` (`reason: "lorebook_updated"`) |
| `regenerate_director_memory` | `{ storyId: string, useSimulation?: bool \| null }` | `StoryMemory` — ricostruisce da zero Riassunto e Stato Fisico di Scena in lingua italiana pulita a partire dagli ultimi 14 scambi visibili (esclusi i `((...))`), dallo Scenario e dai punti fermi del Lorebook, scartando i vecchi appunti potenzialmente sporcati e preservando lo stato di `locked_by_user`. In modalità reale richiede la Regista attiva e pronta (`DIRECTOR_NOT_READY: …`); emette `director_status` (`updating` → `ready`, `memory_updated: true`) e `stories_changed` (`reason: "director_memory_updated"`) |
| `send_chat_message` | `{ storyId: string, input: { content, user_persona_id?, target_character_id?, use_simulation? } }` | `ChatStartResult`: `{ story_id, message_id, speaker_id, speaker_name, variant_index, variants_total, simulated, story, message }` — se `use_simulation: true` usa simulatore; altrimenti richiede Attore `ready`, salva turno utente + placeholder AI, avvia streaming reale + regia asincrona |
| `regenerate_chat_variant` | `{ storyId: string, messageId: string, useSimulation?: bool }` | `ChatStartResult` — genera una nuova variante in streaming (o simulata) usando il contesto precedente al messaggio |
| `stop_generation` | `{ storyId: string }` | `{ stopped: bool }` — interrompe immediatamente lo streaming SSE dell'Attore |

- **Evento Tauri `"chat_stream_event"`:**
  - `event: "message_start"`: `{ story_id, event, message_id, speaker_id, speaker_name, variant_index, variants_total, is_regeneration }`
  - `event: "token"`: `{ story_id, event, message_id, delta?, full_text? }` (quando `full_text` è valorizzato — es. `""` sul retry automatico Scudo Lingua — sostituisce il contenuto corrente del fumetto live)
  - `event: "message_done"`: `{ story_id, event, message_id, full_text, variant_index, tokens_generated, tokens_per_sec, is_regeneration }`
  - `event: "director_status"`: `{ story_id, event, status: "checking" \| "event_planning" \| "event_triggered" \| "lore_extracting" \| "lore_auto_saved" \| "language_retry" \| "updating" \| "ready", memory_updated?, activated_lore_ids?, lore_event_title?, lore_event_cliche?, lore_event_summary? }`
  - `event: "error"`: `{ story_id, event, message_id?, code, message }`

---

## 8. Comandi & Eventi Tauri — Fase 4b (`v2.0.0-alpha.6`, Aggiornamenti)

Gestione aggiornamenti portatili in-place su Windows tramite **pacchetto `.zip` locale (offline)** o **GitHub Releases (`Blackstar90210/AI-Chara-Play`)** con verifica obbligatoria `SHA-256`, protezione assoluta di `data/`, `models/`, `runtime/` (allowlist stretta ai soli file radice del programma: `AI-Chara-Play.exe`, `WebView2Loader.dll`, `README.md`, `CHANGELOG.md`, `version.txt`, `LEGGIMI_*.txt`/`.md`) e helper PowerShell separato con backup/ripristino automatico.

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `get_updates_status` | nessuno | `UpdatesStatus`: `{ app_name, current_version, github_repo, releases_url, status, checked_at, message, update_available, latest_version, latest_release, remote_releases, local_history, protected_dirs, supports_in_app_update }` — legge stato salvato in SQLite (`preferences.key = 'update_state'`) + `CHANGELOG.md` locale (fallback incorporato), zero traffico di rete |
| `check_github_updates` | nessuno | `UpdatesStatus` — interroga `https://api.github.com/repos/Blackstar90210/AI-Chara-Play/releases?per_page=15` (`redirect::Policy::none()`, `https_only`), gestisce 401/403/404 come `"private_or_unavailable"`, salva in SQLite |
| `browse_update_zip` | nessuno | `BrowseFileResult`: `{ cancelled: bool, file_path: string \| null }` — finestra nativa Win32 `GetOpenFileNameW` filtrata su `*.zip` |
| `inspect_local_update_zip` | `{ filePath: string }` | `UpdateZipInspection`: `{ valid, file_path, file_name, version, current_version, comparison, size_mb, file_count, will_update, protected_dirs, sha256, warning }` — valida estensione, limiti (`<= 250 MiB`, `<= 600 MiB` decompressi, `<= 5000` voci), anti zip-slip/symlink, allowlist radice e calcola SHA-256 reale |
| `apply_local_update_zip` | `{ filePath: string, relaunch?: bool }` | `ApplyUpdateResult`: `{ applying: true, version, message }` — estrae in staging `%TEMP%\aicp_upd_local_*`, ferma `llama-server`, esegue `checkpoint_wal()`, lancia `<SystemRoot>\System32\WindowsPowerShell\v1.0\powershell.exe` con `apply_update.ps1` + `update_manifest.json` ed esce dopo `350 ms` |
| `download_github_update` | `{ tag?: string \| null }` | `UpdateDownloadStartResult`: `{ job_id, tag, version, status, message }` — scarica `.zip` + asset `.sha256` ufficiale (redirect limitati a CDN ufficiali GitHub, max 5 hop), verifica obbligatoria `actual_sha == expected_sha`, estrae in `%TEMP%\aicp_upd_gh_*` |
| `cancel_github_update` | `{ jobId: string }` | `CancelDownloadResult`: `{ cancelled: bool, job_id }` — annulla download o staging pronto e ripulisce la cartella temporanea |
| `apply_github_update` | `{ jobId: string, relaunch?: bool }` | `ApplyUpdateResult`: `{ applying: true, version, message }` — applica il pacchetto GitHub già verificato (`status == "ready"`), ferma `llama-server`, esegue `checkpoint_wal()`, lancia l'helper PowerShell ed esce dopo `350 ms` |

- **Evento Tauri `"update_download_progress"`:** `{ job_id, tag, version, status, percent, downloaded_mb, total_mb, speed_mb_s, eta_seconds, message, sha256_verified, inspection }` (`status`: `"queued" | "downloading" | "verifying" | "ready" | "error" | "cancelled"`, `inspection: UpdateZipInspection | null` valorizzato quando `status == "ready"`).

---

## 9. Comandi & Schema — Fase 4c (`v2.0.0-alpha.7`, Importazione Chat & Esportazione JSON Lossless)

Supporto completo per l'esportazione JSON lossless (`ai_chara_play_chat_v1`) e l'importazione sicura di chat esistenti nei 5 formati `.json`, `.jsonl` (SillyTavern), `.md`, `.txt` e `.html`.

### 9.1 Esportazione JSON Lossless (`export_story` con `format: "json"`)

Salva in `data/exports/<slug>.json` (`media_type`: `"application/json; charset=utf-8"`) con il seguente payload re-importabile senza perdita di dati:

```json
{
  "schema": "ai_chara_play_chat_v1",
  "exported_at": "2026-12-13T11:30:00Z",
  "app_version": "2.0.0-alpha.7",
  "story": { "...": "oggetto Story completo di settings, memory, lorebook e messages/variants" },
  "participants": {
    "user_persona": { "id": "...", "name": "...", "bio": "...", "avatar_initials": "...", "avatar_accent": "..." },
    "characters": [
      { "id": "...", "name": "...", "tagline": "...", "avatar_initials": "...", "avatar_accent": "..." }
    ]
  }
}
```

### 9.2 Comandi di Importazione Chat

**Limiti di sicurezza lato backend (`importers.rs`):**
- Rifiuta collegamenti simbolici (`symlink`), junction/reparse point Windows, directory e file non regolari (`fs::symlink_metadata`).
- Estensioni ammesse (case-insensitive): `.json`, `.jsonl`, `.md`, `.txt`, `.html`.
- Dimensione massima file: `16 MiB` (`16 * 1024 * 1024` byte), verificata prima della lettura in memoria.
- Limiti strutturali: massimo `10.000` messaggi e `500` voci Lorebook.
- Parser `.html` puramente testuale senza esecuzione DOM/script.
- Persistenza transazionale in SQLite (`import_story`) con generazione di nuovi ID univoci (`story_*`, `msg_*`, `lore_*`) così da consentire importazioni multiple dello stesso file senza collisioni.

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `browse_chat_import_file` | nessuno | `BrowseFileResult`: `{ cancelled: bool, file_path: string \| null }` — finestra nativa Win32 `GetOpenFileNameW` filtrata su `.json; .jsonl; .md; .txt; .html` |
| `list_export_files` | nessuno | `ExportFileEntry[]`: `[{ filename, path, format, size_bytes, modified_at }]` — elenca fino a 50 file regolari non-symlink più recenti in `data/exports/` |
| `inspect_chat_import_file` | `{ path: string }` | `ChatImportPreview`: `{ path, filename, format, size_bytes, title, literary_style, explicit_mode, message_count, lorebook_count, has_memory, detected_speakers, preview_messages, suggested_persona_id, suggested_character_ids, warnings }` |
| `import_chat_from_file` | `{ path: string, options?: ChatImportOptions \| null }` | `Story` — crea una nuova storia completa in SQLite con i messaggi, le varianti, l'eventuale memoria e il Lorebook importati |

#### Tipi di supporto per l'importazione

- `DetectedSpeaker`: `{ name: string, count: number, guessed_role: "user" | "assistant" }`
- `ImportPreviewMessage`: `{ speaker_name: string, role: "user" | "assistant", excerpt: string }`
- `ChatImportOptions`:
  ```json
  {
    "title": "string | null",
    "user_persona_id": "string | null",
    "active_character_ids": ["string"],
    "speaker_roles": { "Nome Speaker": "user | assistant" },
    "import_memory": true,
    "import_lorebook": true
  }
  ```

---

## 10. Contratto Server LAN `axum` & Companion Android 15+ (Fase 5 — `v2.1.0-alpha.1` → `v2.1.0`)

Il server LAN integrato in `AI-Chara-Play.exe` (`axum`) serve **esclusivamente le API JSON/SSE per l'applicazione companion nativa Android (`.apk`, Android 15 / API 35+)** sulla rete Wi-Fi privata locale. Non espone alcuna interfaccia web HTML/PWA.

### 10.1 Sicurezza di Rete & Abbinamento Persistente QR + PIN
- **Spento di default (con auto-avvio opzionale):** alla prima installazione il server LAN è spento; l'utente può attivarlo manualmente oppure abilitare l'interruttore *«Avvia collegamento Wi-Fi all'apertura del PC»* (`auto_start`, salvato in `preferences.lan_config`), sempre confinato alla rete Wi-Fi privata.
- **Filtro IP privato obbligatorio:** sono consentite solo connessioni da reti private RFC 1918 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), IPv6 ULA (`fc00::/7`) e loopback (`127.0.0.1` / `::1`, usata anche dal ponte emulatore `10.0.2.2`). Qualsiasi altro indirizzo riceve `403 Forbidden` (`LAN_FORBIDDEN_ORIGIN`).
- **Autenticazione obbligatoria su tutti gli endpoint protetti (incluso loopback):** ogni chiamata alle API dati/chat richiede `Authorization: Bearer <session_token>` ottenuto via `/api/v2/lan/pair`.
- **Persistenza sicura dei dispositivi abbinati (`lan_paired_devices`):** gli smartphone abbinati sono salvati in SQLite memorizzando **esclusivamente salt casuale e impronta crittografica SHA-256** del token (mai token in chiaro né su disco né in RAM; verifica `subtle::ConstantTimeEq`, massimo 32 dispositivi). Nessuna scadenza automatica (`expires_in_seconds: 0`): restano abbinati tra i riavvii del PC, lo spegnimento del Wi-Fi e la rigenerazione del PIN finché non vengono revocati esplicitamente via **Disconnetti** dal PC o **Scollega** da Android.
- **PIN a 6 cifre + Anti brute-force:** il QR Code contiene **solo** `aicp://pair?host=<LAN_IP>&port=<PORT>&v=3&k=<impronta SHA-256 del certificato>` (mai il PIN). Dopo **5 tentativi errati** dallo stesso IP, l'accesso viene bloccato per **60 secondi** (`429 PIN_RATE_LIMITED`). Dopo **20 errori totali** sullo stesso PIN, da qualunque indirizzo, gli abbinamenti si fermano (`429 PIN_SUSPENDED`, `LanStatus.pin_locked = true`) finché dal PC non si cambia PIN o si riavvia; i telefoni già abbinati continuano a funzionare.
- **Limiti di connessione:** solo HTTP/1.1 su TLS 1.3, al massimo 16 collegamenti per indirizzo e 128 in tutto; chi resta muto per 30 secondi viene chiuso, il corpo di una richiesta deve arrivare entro 20 secondi (`408`) e non superare 1 MiB (`413`).
- **Copie di sicurezza:** non contengono mai la chiave del collegamento né i telefoni abbinati; il ripristino conserva quelli attuali.
- **Gestione porta:** modalità selezionabile **Porta Automatica** (preferisce `8780` con fallback su porta libera `8780..8799` o OS ephemeral) oppure **Porta Manuale** (`1024..65535`).
- **Zero segreti nei log:** PIN, hash, salt, token Bearer e trascrizioni reali non vengono mai stampati nei log.

### 10.2 Comandi & Eventi Tauri per la UI Desktop ("Collega Smartphone")

| Comando (`invoke(...)`) | Parametri | Risposta |
|---|---|---|
| `get_lan_status` | nessuno | `LanStatus`: stato server (`enabled`, `running`, `auto_start`), porta (`port_mode`, `manual_port`, `active_port`), interfacce di rete (`interfaces`, `selected_interface_ip`), `lan_url`, `qr_payload`, `qr_svg`, `pin_display`, `pin_mode`, `active_devices`, `active_sessions`, `last_error` |
| `set_lan_enabled` | `{ enabled: bool }` | `LanStatus` — avvia o mette in pausa in tempo reale il listener `axum`; alla disattivazione invia `server_paused` preservando gli smartphone abbinati |
| `set_lan_auto_start` | `{ enabled: bool }` | `LanStatus` — salva in SQLite (`lan_config.auto_start`) l'avvio automatico del server Wi-Fi all'apertura del PC |
| `set_lan_port_config` | `{ portMode: "auto" \| "manual", manualPort?: number }` | `LanStatus` — salva preferenza porta su SQLite e riavvia il server LAN se acceso |
| `set_lan_interface` | `{ ip: string }` | `LanStatus` — seleziona l'indirizzo IP LAN esposto nel QR Code (utile con più schede/VPN) |
| `regenerate_lan_pin` | `{ customPin?: string \| null }` | `LanStatus` — rigenera PIN casuale o imposta PIN a 6 cifre personalizzato per nuovi abbinamenti mantenendo collegati gli smartphone già abbinati |
| `disconnect_lan_device` | `{ deviceId: string }` | `LanStatus` — revoca immediatamente il token del singolo dispositivo (RAM + SQLite) ed emette `session_revoked` |
| `disconnect_all_lan_devices` | nessuno | `LanStatus` — revoca tutti i dispositivi abbinati (RAM + SQLite) ed emette `session_revoked` |

- **Evento Tauri `"lan_state_changed"`:** emesso ad ogni cambio stato server, pairing, disconnessione o aggiornamento sessioni (`LanStatus`).
- **Evento Tauri `"stories_changed"`:** `{ story_id?: string, reason: string }` — notifica la UI desktop quando una storia/messaggio/impostazione viene creata o modificata dall'app Android (e alimenta anche il canale SSE verso Android quando le modifiche arrivano dal Desktop).

### 10.3 Endpoint HTTPS & SSE LAN (`/api/v2/lan/...`)

#### Endpoint di abbinamento (senza Bearer token, solo IP privato + server acceso)
- `GET /` → `404 Not Found` JSON `{"error":"ANDROID_COMPANION_ONLY","message":"..."}` (nessuna UI web).
- `GET /api/v2/lan/ping` → `{ app_name, version, protocol: "aicp-lan-v3", min_android_sdk: 35, requires_pin: true, pin_mode }`.
- `POST /api/v2/lan/pair` (`{ pin, device_name?, android_sdk? }`) → `200 OK` `{ session_token, device_id, expires_in_seconds: 0, server_version, app_name }` | `401 PIN_REQUIRED` | `429 PIN_RATE_LIMITED`.

#### Endpoint protetti (`Authorization: Bearer <session_token>`)
- `POST /api/v2/lan/logout` → revoca la sessione corrente.
- `GET /api/v2/lan/bootstrap` → `{ server_version, dual_ai, director_enabled, personas, characters, scenarios, stories, active_story_id }`.
- `GET /api/v2/lan/ai/status` → `{ dual_ai, director_enabled }`.
- `POST /api/v2/lan/ai/director` (`{ enabled: bool }`) → `{ director_enabled, dual_ai }`.
- `GET /api/v2/lan/stories` → `StorySummary[]`.
- `POST /api/v2/lan/stories` (`StoryCreateInput`) → `Story` (vuota, `messages: []`).
- `GET /api/v2/lan/stories/{id}` → `Story`.
- `PATCH /api/v2/lan/stories/{id}/settings` (`StorySettingsPatch`) → `Story`.
- `DELETE /api/v2/lan/stories/{id}` → `DeleteResult`.
- `POST /api/v2/lan/stories/{id}/start` (`{ target_character_id?, use_simulation? }`) → `ChatStartResult`.
- `POST /api/v2/lan/stories/{id}/lore-event` (`{ target_character_id?, use_simulation? }`) → `ChatStartResult` (forza un evento dal Lorebook con l'AI Regista o simulatore).
- `POST /api/v2/lan/stories/{id}/messages` (`SendMessageInput`) → `ChatStartResult`.
- `POST /api/v2/lan/stories/{id}/messages/{msg_id}/regenerate` (`{ use_simulation? }`) → `ChatStartResult`.
- `POST /api/v2/lan/stories/{id}/messages/{msg_id}/lorebook` (`{ use_simulation? }`) → `LorebookEntry` (salva il fumetto come nuova voce Lorebook tramite l'AI Regista; `401` senza Bearer token, `409` se la Regista non è pronta, `404` se storia/messaggio non esistono, `400` per messaggi vuoti o di soli pensieri privati).
- `PATCH /api/v2/lan/stories/{id}/messages/{msg_id}` (`{ content }`) → `Message`.
- `POST /api/v2/lan/stories/{id}/messages/{msg_id}/variant` (`{ variant_index }`) → `Message`.
- `POST /api/v2/lan/stories/{id}/rewind` (`{ message_id }`) → `{ story, removed_messages, removed_memories, memory_restored }`.
- `POST /api/v2/lan/stories/{id}/rewind/undo` → `Story` (rimette turni, ricordi e appunti dell'ultimo «Torna qui»).
- `POST /api/v2/lan/stories/{id}/continue` (`{ target_character_id?, use_simulation? }`) → `ChatStartResult` (completa una risposta interrotta o risponde all'ultimo turno rimasto senza risposta).
- `POST /api/v2/lan/stories/{id}/stop` → `{ stopped: bool }`.
- `PUT /api/v2/lan/stories/{id}/memory` (`MemoryUpdateInput`) → `StoryMemory`.
- `POST /api/v2/lan/stories/{id}/memory/regenerate` (`{ use_simulation? }`) → `StoryMemory` (rigenera da zero la Memoria Regia in italiano pulito; `401` senza Bearer token, `409` se la Regista non è pronta, `404` se la storia non esiste).
- `GET /api/v2/lan/stories/{id}/lorebook` → `LorebookEntry[]`.
- `POST /api/v2/lan/stories/{id}/lorebook` (`LorebookInput`) → `LorebookEntry`.
- `PATCH /api/v2/lan/stories/{id}/lorebook/{entry_id}` (`LorebookInput`) → `LorebookEntry`.
- `DELETE /api/v2/lan/stories/{id}/lorebook/{entry_id}` → `DeleteResult`.
- `GET /api/v2/lan/events` → Stream SSE (`text/event-stream`) con eventi tipizzati:
  - `event: chat_stream` (`ChatStreamEvent`)
  - `event: story_updated` (`{ story_id, reason }`)
  - `event: stories_changed` (`{ reason }`)
  - `event: ai_status` (`DualAiInfo`)
  - `event: session_revoked` (`{ reason }`) — revoca esplicita del dispositivo (Android cancella il token salvato)
  - `event: server_paused` (`{ reason }`) — chiusura/pausa del collegamento PC (Android chiude lo stream SSE ma conserva il collegamento salvato)
  - `event: ping` (`{ ts }`, heartbeat periodico ogni 15s)

---

## 11. Analisi Immagini Locale in VRAM (`v2.2.0-alpha.1`)

- **Ruolo modello `"vision"` (`CatalogModelSpec` / `InstalledModel`):** affianca al file `.gguf` principale il modulo visivo `mmproj_path` (`--mmproj`), eseguito su richiesta via `llama-server.exe` CUDA (`127.0.0.1:8773`, `--n-gpu-layers 999 --flash-attn auto --jinja --ctx-size 8192`) e arrestato subito dopo l'analisi.
- **Passaggio sicuro VRAM:** se l'AI Attore (`8771`) è attiva in VRAM durante la richiesta, viene messa in pausa temporaneamente e riavviata automaticamente al termine dell'analisi (o su annullamento).
- **Comandi Tauri (`desktop/src-tauri/`):**
  - `extract_appearance_from_images({ targetKind: "character" | "persona", targetName: string, images: string[] })` → `{ appearance: string }` (accetta `1..=4` data URI `PNG`/`JPEG`/`WEBP` validati su header MIME, base64 rigoroso e magic bytes, max `4 MB` ciascuno / `12 MB` totali).
  - `cancel_vision_extraction()` → `{ stopped: bool }`.
  - `import_local_model({ filePath, role, displayName?, mmprojPath? })` → supporta anche `role: "vision"` con rilevamento automatico o selezione manuale del file `mmproj*.gguf`.
  - `activate_model({ modelId, role: "vision" })` → seleziona il modello Vision attivo per le analisi su richiesta senza lasciarlo residente in VRAM.
- **Evento Tauri `"vision_extraction_progress"`:** `{ stage, message }` (`pausing_actor`, `starting_vision`, `analyzing`, `restoring_actor`).

---

## 12. Novità `v2.4.0-alpha.1`

- **Cifratura LAN (`aicp-lan-v3`):** il server accetta solo TLS con un certificato autofirmato creato sul PC al primo avvio e conservato in `data/`. Il QR porta l'impronta (`k`); `LanStatus.security_code` ne mostra le prime 20 cifre in cinque quartine, da confrontare a mano quando non si usa la fotocamera. Chi arriva in chiaro riceve `426 UPDATE_REQUIRED`.
- **Elenchi leggeri:** `bootstrap`, `list_stories` e `GET /stories` portano per ogni storia **solo l'ultimo messaggio** più `message_count`; la storia intera si chiede con `get_story` / `GET /stories/{id}`.
- **Campi nuovi:** `Message.interrupted`, `Message.event_title`, `LorebookEntry.origin_message_id`.
- **Comandi Tauri nuovi:** `undo_rewind`, `continue_story`, `list_backups`, `create_backup`, `restore_backup`.
- **Stato `director_status: "updating"`:** il Regista è acceso e sta aggiornando gli appunti; l'invio di un nuovo turno resta permesso.
- **Avvio remoto fallito:** se `/ai/start` non riesce ad avviare un motore, l'evento `ai_status` lo segnala con `*_status: "error"` oppure `"missing_model"` / `"missing_runtime"` e il motivo in `*_status_message`.
