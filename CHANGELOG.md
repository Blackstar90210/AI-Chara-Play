# Changelog — AI Chara-Play (v2.0 Nativa)

Tutte le modifiche rilevanti della nuova edizione nativa di **AI Chara-Play** (`.exe` portatile Windows + `.apk` Android) sono documentate qui in ordine cronologico inverso.

## [2.0.0] - 13.12.2026
### Rilascio Stabile Desktop (`AI-Chara-Play.exe` Portatile Windows)
- **Prima release stabile della V2 nativa in Rust + Tauri v2:** programma portatile a singolo eseguibile (`AI-Chara-Play.exe` + `WebView2Loader.dll`), senza installazione, senza file `.bat` e senza Python, con finestra Windows nativa e interfaccia "Salotto Letterario" in italiano 100% offline.
- **Pulizia UI prima del rilascio:** rimosso il pulsante duplicato `Importa Chat` accanto a `+ Nuova Storia` nell'archivio laterale, mantenendo l'accesso centralizzato dal tasto e finestra unificata **Importa / Esporta** sopra la chat.
- **Tutte le funzioni integrate e verificate nella v2.0.0 Desktop:**
  - **Doppia AI locale separata (VRAM / RAM):** AI Attore su GPU CUDA (`llama-server`, target 16 GB VRAM) + AI Regista su CPU/RAM (target 32 GB RAM, disattivabile) con streaming in tempo reale.
  - **Gestore Modelli `.gguf` & Motore AI integrato:** installazione guidata del motore `llama-server`, catalogo 5 modelli pronti o importazione `.gguf` dal PC, monitoraggio download in ore e minuti, eliminazione modelli 1-click e disinstallazione completa motore 1-click senza tracce residue in `runtime/`.
  - **Salotto Letterario & Regia Narrativa:** 7 stili letterari + stile personalizzato, interruttore Esplicito ON/OFF, nuova storia vuota con scelta esplicita della prima mossa (scrivi tu o *Cedi la prima mossa all'AI*), protezione rafforzata anti-impersonazione con *stop token* automatici sui nomi utente, multi-personaggio, Memoria Lunga, Lorebook dinamico e rigenerazione/varianti/rewind dei messaggi.
  - **Database SQLite statico & Migrazione automatica V1:** migrazione non distruttiva con backup preventivo dai database della V1 e compatibilità portatile nelle cartelle `data/`, `models/` e `runtime/`.
  - **Importa / Esporta Chat:** esportazione in `.json` (completa lossless), `.md`, `.txt`, `.html` e importazione guidata da `.json`, `.jsonl` (SillyTavern), `.md`, `.txt` e `.html` anche direttamente dai file in `data/exports/`.
  - **Aggiornamenti integrati:** supporto completo sia offline tramite `.zip` locale sia online da GitHub Releases con verifica obbligatoria `SHA-256` e tutela automatica di `data/`, `models/` e `runtime/`.
- **Prossima milestone:** Fase 5 — Server Wi-Fi LAN (`axum` QR + PIN) e app companion Android nativa (`.apk`).

## [2.0.0-alpha.9] - 13.12.2026
### Risolto e Migliorato
- **Protezione rafforzata anti-impersonazione utente (`prompt_builder.rs`, `llama_orchestrator.rs`, `simulator.rs`):**
  - Quando l'utente cede la prima mossa all'AI per aprire una nuova storia (`start_story_with_ai`), la descrizione attiva del personaggio utente viene tenuta fuori scena così l'AI non lo muove né lo fa parlare o entrare senza consenso, descrivendo esclusivamente l'ambiente e l'azione/battuta iniziale del proprio personaggio AI.
  - Rafforzata la regola anti-impersonazione all'inizio e alla fine del prompt (con esempi chiari di cosa è vietato), includendo tutti i nomi completi e i nomi propri brevi dei profili utente.
  - Aggiunte sequenze di arresto (`stop`) automatiche inviate al motore `llama-server` sui nomi dei profili utente (es. `\n[Nome]:` / `\nNome:` / `\n[Utente]:`), così da bloccare sul nascere qualsiasi tentativo di far parlare l'utente.
  - Ripuliti i testi di apertura della modalità *Prova simulata* affinché non presuppongano movimenti dell'utente non ancora avvenuti.
- **Pre-release portatile locale:** pacchetto `releases/AI-Chara-Play-v2.0.0-alpha.9-win64-portable.zip` + checksum `.sha256` verificato con test automatici Rust e gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

## [2.0.0-alpha.8] - 13.12.2026
### Modificato
- **Pulsante e finestra unificata "Importa / Esporta" (`#btnOpenExport` + `#modalExport`):**
  - Aggiornato il pulsante in alto sopra la storia da **Esporta** a **Importa / Esporta** con icona bidirezionale (frecce su/giù), così da rendere subito evidente che gestisce entrambe le operazioni.
  - Riorganizzata la finestra **Importa / Esporta Chat** mettendo in primo piano fin da subito sia la sezione **Importa una chat** (`#btnOpenImportFromExport` verso `.json`, `.jsonl`, `.md`, `.txt`, `.html` dal PC o da `data/exports/`) sia la sezione **Esporta la storia attiva** (`.json`, `.md`, `.txt`, `.html`), mantenendo l'importazione sempre utilizzabile anche quando non è selezionata una storia.
- **Pre-release portatile locale:** pacchetto `releases/AI-Chara-Play-v2.0.0-alpha.8-win64-portable.zip` + checksum `.sha256` verificato con test automatici Rust e gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

## [2.0.0-alpha.7] - 13.12.2026
### Aggiunto
- **Importazione completa delle Chat (`importers.rs` + modale `#modalImportChat`):**
  - **Pulsante dedicato "Importa Chat"** nell'Archivio Storie, nella schermata iniziale e dentro la finestra **Esporta**.
  - **Formati supportati:** importazione diretta da `.json` (schema completo AI Chara-Play, JSON generico o SillyTavern), `.jsonl` (SillyTavern), `.md` (Markdown esportato da AI Chara-Play o standard), `.txt` (trascrizioni `[Nome — ora]` o `[Nome]`) e `.html` (pagine editoriali esportate da AI Chara-Play).
  - **Accesso rapido alle esportazioni locali:** finestra di scelta file nativa Windows (`browse_chat_import_file`) ed elenco immediato dei file già salvati in `data/exports/`.
  - **Anteprima e associazione parlanti:** prima di confermare puoi modificare il titolo della storia, scegliere profilo utente e personaggi AI associati, includere/escludere memoria lunga e Lorebook e correggere con un clic chi parla come **Utente** e chi come **AI**.
- **Esportazione JSON completa (`.json`):** aggiunta in **Esporta Storia** l'opzione per salvare una copia fedele al 100% della storia (`ai_chara_play_chat_v1` con stile, memoria lunga, voci Lorebook e tutte le varianti dei messaggi).
- **Pre-release portatile locale:** pacchetto `releases/AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip` + checksum `.sha256` verificato con test automatici Rust e gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- Controlli anti-symlink/junction (`fs::symlink_metadata`), limite di sicurezza file `16 MiB` e tetti `10.000` messaggi / `500` voci Lorebook, parser HTML puramente testuale senza DOM né script, transazione atomica SQLite con generazione di nuovi ID univoci e nessun rischio di sovrascrivere storie esistenti.

## [2.0.0-alpha.6] - 13.12.2026
### Aggiunto
- **Sistema completo di Aggiornamenti Online e Offline (`updater.rs` + modale `#modalUpdates`):**
  - **Aggiornamento Offline da pacchetto `.zip`:** pulsante **Aggiornamenti** nella barra superiore, selettore nativo Windows per scegliere lo `.zip`, ispezione automatica (versione, confronto SemVer, checksum SHA-256, elenco file), estrazione sicura dei soli file del programma proteggendo sempre `data/`, `models/` e `runtime/`, sostituzione pulita con backup automatico e riavvio dell'app.
  - **Aggiornamento Online da GitHub Releases (`Blackstar90210/AI-Chara-Play`):** controllo su richiesta delle release, gestione chiara se la repository è privata o offline, scaricamento con tempo stimato in ore e minuti (`eta_seconds`), **verifica obbligatoria dell'integrità SHA-256** tramite il file `.sha256` ufficiale e installazione guidata con riavvio.
  - **Cronologia Versioni integrata:** consultabile direttamente nella finestra Aggiornamenti anche in modalità portatile offline.
- **Pre-release portatile locale:** pacchetto `releases/AI-Chara-Play-v2.0.0-alpha.6-win64-portable.zip` + checksum `.sha256` verificato con test automatici Rust e gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- Allowlist stretta dei soli file radice aggiornabili (`AI-Chara-Play.exe`, `WebView2Loader.dll`, documentazione), protezione anti zip-slip e blocco symlink/traversal, redirect GitHub confinati su HTTPS e CDN ufficiali, esecuzione dell'helper di aggiornamento tramite percorso assoluto di sistema `<SystemRoot>\System32\WindowsPowerShell\v1.0\powershell.exe`.

## [2.0.0-alpha.5] - 13.12.2026
### Modificato e Aggiunto
- **Nuova storia completamente vuota (`create_story`):** alla creazione di una nuova storia (anche partendo da uno scenario) non viene più inserito alcun primo messaggio automatico dell'AI.
- **Scelta esplicita di chi inizia (`start_story_with_ai` + `#btnAiFirstMove`):** sulla scena vuota appare la guida *"La scena è pronta — scegli chi inizia"*; l'utente può scrivere subito la propria azione/battuta in autonomia oppure premere **Cedi la prima mossa all'AI** per far aprire la scena al personaggio selezionato (supportato sia con i modelli reali `llama-server` sia in modalità *Prova simulata*).
- **Pre-release portatile locale:** generato `releases/AI-Chara-Play-v2.0.0-alpha.5-win64-portable.zip` + checksum `.sha256` dopo 63/63 test Rust e `PASS` ai gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

## [2.0.0-alpha.4] - 13.12.2026
### Aggiunto
- **Disinstallazione motore `llama-server` con 1 singolo click (`uninstall_runtime`):** nuovo pulsante diretto **Disinstalla motore** in *Modelli AI* che ferma eventuali istanze attive (Attore e Regista) e ripulisce completamente ogni file e sottocartella dentro `runtime/` senza lasciare tracce residue.
- **Monitoraggio completamento download in ore e minuti:** stima del tempo rimanente (`Tempo stimato: X ore YY minuti`) visibile sia durante lo scaricamento dei modelli `.gguf` sia durante l'installazione del motore `llama.cpp`, con badge compatto anche sul pulsante **Modelli AI** in alto quando scarichi in background.
- **Eliminazione modelli scaricati con 1 singolo click:** il pulsante **Elimina** rimuove immediatamente il modello selezionato (compresi eventuali file temporanei `.part` residui) senza finestre di conferma intermedie.
- **Pre-release portatile locale:** generato `releases/AI-Chara-Play-v2.0.0-alpha.4-win64-portable.zip` + checksum `.sha256` dopo 60/60 test Rust e `PASS` ai gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- Rimozione ricorsiva di `runtime/` con blocco su installazioni attive, confinamento canonico e neutralizzazione di symlink e NTFS junction (`FILE_ATTRIBUTE_REPARSE_POINT`) senza mai seguire collegamenti esterni.

## [2.0.0-alpha.3] - 13.12.2026
### Aggiunto
- **Gestore Modelli `.gguf` & Motore Locale (`model_manager.rs`, `runtime_manager.rs`, modale `#modalModels`):**
  - Pulsante **Modelli AI** sempre accessibile in alto e nel Pannello Regia con stato live hardware (GPU NVIDIA + VRAM e RAM di sistema).
  - Installazione guidata con 1 clic del motore ufficiale **`llama-server` (`ggml-org/llama.cpp`)** separato tra **GPU CUDA (Attore)** e **CPU/RAM (Regista)** in `runtime/`, con barra di avanzamento dal vivo.
  - Catalogo consigliato di 5 modelli italiani/uncensored con download reale (barra progresso %, MB/s, annullamento e controllo spazio libero su disco), oltre a pulsante **Scegli file `.gguf` dal PC…** (dialog nativa Windows), importazione locale, attivazione rapida ed eliminazione sicura.
- **Orchestratore Doppia AI reale & Motore di Regia in Italiano (`llama_orchestrator.rs`, `prompt_builder.rs`):**
  - Separazione rigorosa **AI Attore su GPU CUDA** (`127.0.0.1:8771`, tutti gli strati in VRAM) + **AI Regista su CPU + RAM** (`127.0.0.1:8772`, zero strati GPU, accendibile/spegnibile e asincrona dopo ogni turno per aggiornare memoria e appunti di regia).
  - Streaming in tempo reale dei token nella chat con pulsante **Interrompi**, rigenerazione varianti e modalità opzionale **Prova simulata** per testare l'interfaccia anche prima di scaricare i modelli.
  - Motore di regia deterministico in italiano: regola anti-impersonazione dell'utente, Modalità Esplicita ON/OFF, 7 Stili Letterari, Multi-personaggio, attivazione Lorebook e budget token.
- **Pre-release portatile locale:** generato `releases/AI-Chara-Play-v2.0.0-alpha.3-win64-portable.zip` + checksum `.sha256` dopo 56/56 test Rust e pieno `PASS` ai gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- Isolamento dei processi `llama-server` tramite **Win32 Job Object (`KILL_ON_JOB_CLOSE`)** + `CREATE_NO_WINDOW`, garantendo zero processi orfani in VRAM/RAM anche in chiusura forzata.
- Download esclusivamente HTTPS (`rustls-tls`, blocco downgrade su redirect), validazione canonica degli URL `github.com/ggml-org/llama.cpp/`, verifica magic header `GGUF`, estrazione ZIP anti zip-slip con tetto 4 GiB, rilevamento GPU `nvidia-smi` ristretto a percorsi assoluti di sistema (zero CWE-427).

## [2.0.0-alpha.2] - 13.12.2026
### Aggiunto
- **Database locale SQLite integrato in Rust (`rusqlite bundled`):** persistenza 100% portatile in `data/ai_chara_play.db` senza Python né librerie esterne (`sqlite3.dll` compilata staticamente nell'eseguibile), con checkpoint WAL automatico alla chiusura così tutti i dati restano nel singolo file `.db`.
- **Migrazione automatica sicura dalla V1 ed esempi iniziali (`migration.rs`):** rileva `data/ai_chara_play.db` (inclusi schemi parziali) o `data/project_master.db`, crea prima una copia di sicurezza automatica in `data/backups/` (inclusi eventuali `-wal`/`-shm`) e migra senza perdite storie, messaggi, personaggi, profili utente, scenari e Lorebook; su cartella nuova carica automaticamente gli esempi iniziali pronti all'uso.
- **Gestione completa dal Salotto Letterario (`desktop/ui/` + 40 comandi IPC Tauri):** CRUD persistente per Archivio Storie, Personaggi AI, Profili Utente (*personas*), Scenari e Multi-personaggio; chat simulata con varianti (`Rigenera`), `Modifica`, `Torna a questo punto` (*rewind*), Memoria lunga, Lorebook, 7 Stili Letterari (incluso personalizzato), interruttore Esplicito ON/OFF e preferenze salvate su SQLite.
- **Esportazione storie (`exporters.rs`):** esportazione locale in `data/exports/` nei formati **Markdown (`.md`)**, **Testo semplice (`.txt`)** e **HTML (`.html`)** con pulsante rapido per aprire la cartella esportazioni.
- **Pre-release portatile locale:** generato `releases/AI-Chara-Play-v2.0.0-alpha.2-win64-portable.zip` + checksum `.sha256` dopo 30/30 test automatici Rust e superamento dei gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- Rendering WebView 100% XSS-safe (zero `innerHTML`/`eval`/script inline/CDN, solo `textContent` e validazione esadecimale `#RRGGBB` su backend e frontend).
- Query SQLite 100% parametrizzate, backup atomico prima della migrazione e blocco su DB corrotti senza sovrascrivere i file originali.
- Esportazione protetta con escape HTML preventivo prima della conversione `*corsivo*`, header meta CSP nell'HTML esportato, blocco symlink pre-scrittura, troncamento lunghezza slug e neutralizzazione dei nomi riservati DOS Windows (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).

## [2.0.0-alpha.1] - 09.12.2026
### Aggiunto
- **Scheletro nativo Windows portatile (`desktop/src-tauri/`):** applicazione **Rust + Tauri v2** (`AI-Chara-Play.exe`, 3,47 MB + `WebView2Loader.dll`) senza Python, senza `.bat` e senza apertura di browser esterni.
- **Modalità 100% portatile e istanza singola:** creazione automatica di `data/`, `data/webview2/`, `models/` e `runtime/` accanto all'eseguibile, rilevamento non invasivo di eventuali database V1 (`ai_chara_play.db` / `project_master.db`) e Mutex Win32 che impedisce doppie aperture riportando in primo piano la finestra esistente.
- **Interfaccia "Salotto Letterario" (`desktop/ui/`):** UI 100% offline in italiano (zero CDN, zero script o stili inline) con barra finestra nativa Windows, layout a 3 zone richiudibili, tema Scuro/Chiaro, Serif/Sans-serif, selettore dimensione testo, interruttore Esplicito ON/OFF, stili letterari di anteprima e pannello diagnostica collegato al backend Rust.
- **Contratto API condiviso v2 (`docs/CONTRATTO_API_V2.md`):** specifiche dei 6 comandi IPC Tauri di Fase 1 e architettura per le Fasi 2–5 (SQLite, Doppia AI, server LAN `axum` e companion Android `.apk`).
- **Pre-release portatile locale:** generato `releases/AI-Chara-Play-v2.0.0-alpha.1-win64-portable.zip` + checksum `.sha256` dopo superamento dei gate indipendenti QA (Pietro) e Sicurezza (Maria Grazia).

### Sicurezza e Hardening
- CSP rigorosa senza `'unsafe-inline'` né origini esterne, capabilities Tauri minime, anti path-traversal via enum whitelisted + canonicalizzazione, avvio sicuro di Esplora File tramite percorso assoluto `<SystemRoot>\explorer.exe` (protezione CWE-427).

## [2.0.0-dev] - 09.12.2026
### Aggiunto
- Inizializzazione nuova cartella progetto `AI_Chara_Play/` per la migrazione all'architettura nativa **Opzione A** (**Rust + Tauri v2** `.exe` portatile Windows + **Kotlin + Jetpack Compose** `.apk` Android companion).
- Archiviazione della prima generazione Python (`v1.0.0` – `v1.1.0-rc.3`) in `Project-Master_Legacy/`.
