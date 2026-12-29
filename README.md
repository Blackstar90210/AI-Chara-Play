# AI Chara-Play v2.3.0 — Edizione Nativa Portatile

Applicazione desktop **100% portatile e gratuita per Windows** (zero installazione, zero file `.bat`, zero Python) per roleplay narrativo in italiano con **Doppia AI locale** (**Attore in VRAM GPU** + **Regista in RAM/CPU** via `llama.cpp`), database locale privato, interfaccia letteraria curata (**Salotto Letterario**) e **App Companion Android 15+ (`.apk`)** sulla sola rete Wi-Fi di casa.

> **Release Stabile Ufficiale (`v2.3.0`):**
> - **Desktop Windows (`AI-Chara-Play.exe`):** versione stabile **`v2.3.0`** con **Scudo Lingua Italiana anti-inglesismi**, **Auto-Lorebook frequente** e **«↻ Rigenera Memoria»**, **ottimizzazione RAM `llama-server`** (`--load-mode none`), **Gemma 4 26B-A4B Heretic** e fix risposte vuote (`--jinja`, `--reasoning off`), **blocco invio con AI spente e avvio rapido 1-clic**, **filtro build pre-release**, **compilazione Aspetto da immagini (Vision locale)**, **eventi dal Lorebook**, **«Salva nel Lorebook»**, stile **Erotico**, server Wi-Fi LAN QR+PIN, **Regia Pre-Turno «Coerenza Massima»** e **Pensieri Privati `((...))`**.
> - **Companion Android (`android/`):** versione stabile **`v2.3.0`** (`.apk` nativo Kotlin + Jetpack Compose per Android 15+ / API 35+) con **logo ufficiale Windows**, **aggiornamento diretto da GitHub Releases** con verifica `SHA-256`, **avvio remoto AI sul PC via Wi-Fi locale**, abbinamento persistente, riconnessione automatica, eventi dal Lorebook, «Salva nel Lorebook» e stile Erotico.

> **Anteprima in prova (`v2.4.0-alpha.5`, pre-release):** nuova interfaccia su PC e telefono, copie automatiche delle storie, «Torna qui» con Annulla e collegamento con il telefono cifrato. PC e telefono vanno aggiornati insieme. Dettagli in `CHANGELOG.md`.

---

## Perché AI Chara-Play v2.3.0

- **Vero eseguibile portatile:** estrai la cartella dello `.zip` dove preferisci e fai doppio clic su `AI-Chara-Play.exe`. Tutti i tuoi dati restano dentro la stessa cartella (`data/`, `models/`, `runtime/`).
- **Privacy totale, zero cloud, zero telemetria:** storie, personaggi, memorie e impostazioni non lasciano mai il tuo PC.
- **Finestra Windows 100% nativa:** realizzata in **Rust + Tauri v2** (WebView2 integrato), senza aprire browser esterni.

---

## Avvio rapido su Windows (3 passi)

1. Scarica l'ultimo pacchetto portatile dalla pagina **Releases** (`AI-Chara-Play-v2.3.0-win64-portable.zip`) e verifica, se vuoi, l'impronta nel file `.sha256`.
2. Estrai tutto in una cartella a tua scelta (es. `D:\AI-Chara-Play\`), assicurandoti di lasciare `WebView2Loader.dll` accanto a `AI-Chara-Play.exe`.
3. Avvia **`AI-Chara-Play.exe`**, apri **Modelli AI** in alto a destra per scaricare il motore locale `llama-server` e scegliere o importare un modello `.gguf`, poi crea una storia o premi **Cedi la prima mossa all'AI**.

> *Nota hardware:* configurazione pensata per PC Windows con GPU NVIDIA dedicata per l'AI Attore (es. **16 GB VRAM** CUDA) e **RAM/CPU** di sistema per l'AI Regista (disattivabile). In assenza di modelli scaricati è comunque disponibile la **Prova simulata** per esplorare subito tutte le funzioni.

---

## Funzionalità principali della v2.3.0

### Motore Doppia AI & Gestore Modelli integrato
- **Separazione VRAM / RAM:** `AI Attore` su GPU NVIDIA CUDA (`127.0.0.1:8771`) per risposte narrative fluide in streaming; `AI Regista` opzionale su CPU/RAM (`127.0.0.1:8772`) che aggiorna in background riassunto e appunti di regia.
- **Installazione guidata del motore (`llama-server`):** scarica automaticamente la build CUDA/CPU ufficiale da `llama.cpp` dentro `runtime/` e consente la **disinstallazione completa con 1 clic** senza lasciare tracce.
- **Gestore Modelli `.gguf`:** catalogo con 6 modelli (Cydonia 24B v4.3, Gemma 4 12B Heretic e Gemma 4 26B-A4B Heretic MoE come AI Attore, Qwen 3.5 9B e 4B come AI Regista, Qwen 3 VL 8B per le immagini), importazione diretta di file `.gguf` già presenti sul tuo PC, **stima dei download in ore e minuti** ed **eliminazione modelli con 1 clic**.

### Salotto Letterario & Regia Narrativa
- **Scelta esplicita della prima mossa:** ogni nuova storia nasce pulita senza messaggi automatici; puoi scrivere subito il tuo turno oppure premere **Cedi la prima mossa all'AI**.
- **Anti-impersonazione utente rafforzata:** regole esplicite all'inizio e alla fine del contesto, esclusione della scheda attiva dell'utente al turno di apertura e *stop token* automatici sui nomi dei profili utente per impedire all'AI di parlare o agire al tuo posto.
- **Stili, Esplicito e Controllo Totale:** 8 stili letterari (Classico, Gotico, Noir, Fantasy Epico, Intimista, Contemporaneo, Erotico + stile personalizzato), interruttore rapido **Esplicito ON/OFF**, chat multi-personaggio, varianti con rigenerazione, modifica dei messaggi, riavvolgimento (*rewind*), **Memoria Lunga** bloccabile dall'utente e **Lorebook** dinamico a parole chiave.

### Archivio SQLite, Importa / Esporta e Migrazione V1
- **Database locale statico (`rusqlite`):** se provieni dalla precedente V1 (`project_master.db` o vecchio `ai_chara_play.db`), il programma migra automaticamente i tuoi dati creando prima una copia di sicurezza in `data/backups/`.
- **Pulsante unificato `Importa / Esporta`:**
  - **Esporta** la storia attiva in **JSON completo (`.json`)** (conserva stile, memoria lunga, Lorebook e tutte le varianti), **Markdown (`.md`)**, **Testo semplice (`.txt`)** o **HTML stampabile (`.html`)** dentro `data/exports/`.
  - **Importa** chat salvate in `.json`, `.jsonl` (SillyTavern), `.md`, `.txt` o `.html` (scegliendole dal PC o con un clic da `data/exports/`) con anteprima turni, scelta titolo e mappatura parlanti Utente/AI.

### Collegamento Smartphone Android (Wi-Fi Locale QR + PIN)
- **Spento di default e solo rete privata:** attiva l'interruttore dalla finestra **Smartphone** in alto solo quando vuoi collegare il telefono (solo Android 15+); il traffico resta confinato sulla tua rete Wi-Fi privata.
- **QR Code + PIN separati e Porta Automatica / Manuale:** inquadra il QR dal telefono (che contiene solo l'indirizzo locale), inserisci il PIN a 6 cifre mostrato sul PC e scegli con un clic tra **Porta Automatica** e **Porta Manuale**.
- **Controllo e sincronizzazione live:** vedi in tempo reale i messaggi su PC e smartphone, avvia i motori AI sul PC quando sono spenti, cambia Modalità Esplicita/Stile/Lorebook dal cassetto mobile e scollega qualsiasi dispositivo con un clic.

### Aggiornamenti integrati (Offline `.zip` & Online GitHub)
- Dalla finestra **Aggiornamenti** nella barra superiore puoi:
  - **Controllare e scaricare nuove release da GitHub** (con interruttore opzionale per le build pre-release `alpha` / `rc`), verifica obbligatoria del checksum **SHA-256** e monitoraggio tempo rimanente in ore e minuti.
  - Su **Companion Android** gli aggiornamenti diretti da GitHub sono integrati e separati dal canale Wi-Fi locale delle chat.
  - **Aggiornare offline da pacchetto `.zip` locale** vedendo in anticipo versione e file coinvolti.
  - Durante ogni aggiornamento le cartelle **`data/`**, **`models/`** e **`runtime/`** vengono sempre protette e mai sovrascritte, con backup preventivo e ripristino automatico in caso di errore.

---

## Struttura portatile e Repository

```text
AI-Chara-Play/
├── desktop/
│   ├── src-tauri/        Backend nativo Rust + Tauri v2 (SQLite, Doppia AI, Updater, Import/Export)
│   └── ui/               Interfaccia offline "Salotto Letterario" (WebView2, zero CDN)
├── android/              Predisposizione app companion Android (Fase 5 — Kotlin + Jetpack Compose)
├── docs/                 Contratto API condiviso v2 (`CONTRATTO_API_V2.md`)
├── CHANGELOG.md          Cronologia delle versioni
└── README.md             Questa guida
```

Quando avvii il pacchetto portatile su Windows, accanto a `AI-Chara-Play.exe` vengono create e gestite solo queste cartelle locali (escluse da Git per proteggere i tuoi dati privati):
- `data/` — database SQLite `ai_chara_play.db`, backup automatici, cache WebView2 ed esportazioni chat.
- `models/` — i tuoi file `.gguf` scaricati o importati.
- `runtime/` — binari locali `llama-server` gestiti dal programma.

---

## Compilazione da sorgente (Sviluppatori Windows)

Requisiti: **Rust** (`stable-x86_64-pc-windows-gnu` con toolchain MinGW UCRT oppure MSVC) e **Node.js** per eventuali verifiche sintassi JS.

```powershell
# Verifica suite test completa
Push-Location desktop/src-tauri
rustup run stable-x86_64-pc-windows-gnu cargo test

# Compila l'eseguibile portatile release (AI-Chara-Play.exe)
rustup run stable-x86_64-pc-windows-gnu cargo build --release --bin AI-Chara-Play
Pop-Location
```

L'eseguibile compilato viene generato in `desktop/src-tauri/target/release/AI-Chara-Play.exe` insieme a `WebView2Loader.dll`.

---

## Sostieni il progetto

AI Chara-Play è gratuita. Se ti piace, puoi offrirmi un caffè. La donazione è facoltativa e non sblocca funzioni in più.

<a href="https://paypal.me/LucaMaiolini"><img src="https://img.shields.io/badge/Dona_con-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Dona con PayPal" height="36"></a> <a href="https://ko-fi.com/blackstar90210"><img src="https://img.shields.io/badge/Sostienimi_su-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Sostienimi su Ko-fi" height="36"></a>
