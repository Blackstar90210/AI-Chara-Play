# AI Chara-Play v2.0 — Contratto API & Architettura Nativa

**Versione contratto:** `2.0.0-alpha.1` (Fase 1 — Scheletro Nativo Portatile)  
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
│     HTTP/SSE solo RFC 1918 / ULA    └───────┬────────────────┬────────┘ │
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

### 1.2 Canale Companion Android `.apk` (HTTP/SSE Locale `axum` — Fase 5)
- Per collegare lo smartphone Android (`.apk` nativo) o un browser mobile di fallback, il backend esporrà su richiesta un server **HTTP/SSE locale (`axum`)** legato **esclusivamente** alla rete Wi-Fi privata:
  - Reti autorizzate: **RFC 1918** (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), **IPv6 ULA** (`fc00::/7`) e loopback (`127.0.0.1` / `::1`).
  - Ogni richiesta proveniente da indirizzi non privati viene rifiutata con `403 Forbidden`.
  - Abbinamento obbligatorio tramite **QR Code + PIN temporaneo** e scambio di **token di sessione** a scadenza.
  - Mai esposto su Internet pubblico, zero relay cloud, zero telemetria.

---

## 2. Separazione Hardware Doppia AI (`llama-server`)

Il motore narrativo orchestra due processi distinti `llama-server` (da `runtime/`) confinati rigorosamente su `127.0.0.1`:

| Ruolo | Endpoint locale | Hardware dedicato | Compito principale | Stato Fase 1 |
|---|---|---|---|---|
| **AI Attore** | `http://127.0.0.1:8771` | **GPU CUDA (16 GB VRAM target — RTX 5070 Ti)** (`-ngl 99`) | Generazione narrativa fluida in italiano (streaming), interpretazione personaggi e stile letterario | `standby` (integrazione Fase 3) |
| **AI Regista** | `http://127.0.0.1:8772` | **CPU + RAM (32 GB RAM target — Ryzen 5800X)** (`-ngl 0`) | Regia asincrona tra i turni: memoria lunga, attivazione Lorebook, coerenza e paletti (disattivabile ON/OFF) | `standby` (integrazione Fase 3) |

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
- Il backend rileva automaticamente la presenza di un database V1 in `data/ai_chara_play.db` (prioritario) oppure nel nome storico `data/project_master.db`.
- **In Fase 1:** il rilevamento è **strettamente non invasivo** (verifica sola esistenza del file, senza aprirlo né leggerne o loggarne i contenuti).
- **In Fase 2:** verrà attivata la migrazione automatica sicura (con copia di backup preventiva prima di qualsiasi `ALTER TABLE`) mantenendo il 100% di retrocompatibilità con personaggi, storie, scenari e Lorebook creati nella V1.

---

## 4. Sicurezza e Privacy (Vincoli Non Negoziabili)

- **Zero telemetria, zero cloud:** nessuna richiesta di rete verso l'esterno all'avvio o durante il roleplay (l'unico accesso esterno futuro sarà il download esplicito di un modello `.gguf` o verifica aggiornamento su richiesta diretta dell'utente).
- **Nessun segreto nei log:** PIN, token di sessione, percorsi sensibili non necessari e trascrizioni reali delle chat non vengono mai scritti nei log né esposti in chiaro.
- **Anti path-traversal:** il comando `open_portable_folder` accetta esclusivamente una enum whitelisted di 4 chiavi (`"root"`, `"data"`, `"models"`, `"runtime"`), verifica che il percorso canonico resti confinato nella radice portatile e avvia `explorer.exe` direttamente senza shell intermedia.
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
    "os": "Windows x86_64"
  },
  "dual_ai": {
    "actor_status": "standby",
    "actor_device": "GPU CUDA (16 GB VRAM target)",
    "director_enabled": true,
    "director_status": "standby",
    "director_device": "CPU + RAM (32 GB RAM target)"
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
| `hardware.os` | `string` | Sistema operativo e architettura (es. `"Windows x86_64"`) |
| `dual_ai.actor_status` | `string` | Stato AI Attore (`"standby"`, in fasi successive `"starting"`, `"ready"`, `"error"`) |
| `dual_ai.actor_device` | `string` | Target hardware AI Attore |
| `dual_ai.director_enabled` | `boolean` | Indica se l'AI Regista è abilitata |
| `dual_ai.director_status` | `string` | Stato AI Regista (`"standby"`, `"disabled"`, `"starting"`, `"ready"`, `"error"`) |
| `dual_ai.director_device` | `string` | Target hardware AI Regista |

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

Apre in **Esplora File di Windows** (`explorer.exe`) una delle 4 cartelle portatili consentite.

- **Invocazione:** `invoke("open_portable_folder", { kind })`
- **Parametri:**
  - `kind`: `"root" | "data" | "models" | "runtime"` (obbligatorio, case-sensitive minuscolo). Qualsiasi altro valore viene rifiutato in deserializzazione prima ancora di eseguire logica di sistema.
- **Risposta:** `null` (`()`)
- **Errori possibili:** parametro `kind` non valido, impossibile verificare/creare la cartella portatile, errore di avvio di `explorer.exe`.

---

## 6. Evoluzione Contrattuale Prevista (Fasi 2–5)

Le interfacce delle fasi successive estenderanno questo documento senza rompere i comandi di Fase 1:

- **Fase 2 — Persistenza SQLite & Migrazione V1:** comandi IPC per personaggi AI/Utente, storie multi-personaggio, scenari, Lorebook, paletti (Esplicito ON/OFF, stili letterari) e importazione automatica da `ai_chara_play.db` / `project_master.db`.
- **Fase 3 — Orchestratore Doppia AI (`llama-server`):** avvio/arresto supervisionato Attore (`127.0.0.1:8771`) e Regista (`127.0.0.1:8772`), streaming token verso UI (eventi Tauri / SSE), memoria asincrona e foglio di regia.
- **Fase 4 — Gestore Modelli `.gguf` & Aggiornamenti:** catalogo guidato, download con progresso e SHA-256, stima VRAM/RAM, aggiornamento portatile da GitHub Releases o `.zip` locale.
- **Fase 5 — Server LAN `axum` + Companion Android `.apk`:** endpoint REST/SSE autenticati via QR + PIN sulla sola rete Wi-Fi privata, sincronizzazione in tempo reale con il desktop.
