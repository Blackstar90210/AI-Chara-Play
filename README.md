# AI Chara-Play v2.4.0 — Edizione Nativa Portatile

**Italiano** · [English](README.en.md)

<img src="promo/2.4/copertina.png" width="100%" alt="AI Chara-Play: la libreria sul PC e una scena sul telefono">

Applicazione desktop **100% portatile e gratuita per Windows** (zero installazione, zero file `.bat`, zero Python) per roleplay narrativo in italiano con **Doppia AI locale** (**Attore in VRAM GPU** + **Regista in RAM/CPU** via `llama.cpp`), database locale privato, interfaccia letteraria curata (**Salotto Letterario**) e **App Companion Android 15+ (`.apk`)** sulla sola rete Wi-Fi di casa.

> **Release Stabile Ufficiale (`v2.4.0`):**
> - **Desktop Windows (`AI-Chara-Play.exe`):** nuova interfaccia in tre luoghi (**Libreria**, **Scena**, **Quinte**), penna con **Parlo**, **Agisco** e **Penso**, **copie automatiche delle storie**, **«Torna qui»** con Annulla, Doppia AI locale, Lorebook e **Scudo Lingua Italiana**.
> - **Companion Android (`android/`):** `.apk` nativo per Android 15+ con la stessa interfaccia, collegamento **cifrato** con il PC sulla sola rete Wi-Fi di casa e aggiornamento da GitHub Releases con verifica `SHA-256`.
>
> **Chi arriva dalla `v2.3.0`:** aggiorna insieme PC e telefono, poi ricollega il telefono una volta sola. Dettagli in `CHANGELOG.md`.

---

## Perché AI Chara-Play v2.4.0

- **Vero eseguibile portatile:** estrai la cartella dello `.zip` dove preferisci e fai doppio clic su `AI-Chara-Play.exe`. Tutti i tuoi dati restano dentro la stessa cartella (`data/`, `models/`, `runtime/`).
- **Privacy totale, zero cloud, zero telemetria:** storie, personaggi, memorie e impostazioni non lasciano mai il tuo PC.
- **Finestra Windows 100% nativa:** realizzata in **Rust + Tauri v2** (WebView2 integrato), senza aprire browser esterni.

---

## Avvio rapido su Windows (3 passi)

1. Scarica l'ultimo pacchetto portatile dalla pagina **Releases** (`AI-Chara-Play-v2.4.0-win64-portable.zip`) e verifica, se vuoi, l'impronta nel file `.sha256`.
2. Estrai tutto in una cartella a tua scelta (es. `D:\AI-Chara-Play\`), assicurandoti di lasciare `WebView2Loader.dll` accanto a `AI-Chara-Play.exe`.
3. Avvia **`AI-Chara-Play.exe`**, vai in **Quinte**, premi **Scarica il motore** e scarica (o importa) un modello `.gguf` per l'Attore e uno per il Regista. Poi crea una storia: puoi scrivere tu la prima azione oppure lasciare che apra il personaggio.

> *Nota hardware:* configurazione pensata per PC Windows con GPU NVIDIA dedicata per l'Attore (es. **16 GB VRAM** CUDA) e **RAM/CPU** di sistema per il Regista, che serve sempre. Senza modelli scaricati c'è la **Prova senza AI** (risposte finte) per conoscere il programma.

---

## Anteprima

<img src="promo/2.4/penna.png" width="100%" alt="La scena sul PC con i tre modi della penna: Parlo, Agisco, Penso">
<img src="promo/2.4/libreria.png" width="100%" alt="La libreria delle storie su PC e telefono">
<img src="promo/2.4/sicuro.png" width="100%" alt="Le Quinte: telefono, lettura e copie di sicurezza">

---

## Funzionalità principali della v2.4.0

### Motore Doppia AI & Gestore Modelli integrato
- **Separazione VRAM / RAM:** l'**Attore** su GPU NVIDIA CUDA (`127.0.0.1:8771`) scrive le risposte in diretta; il **Regista** su CPU/RAM (`127.0.0.1:8772`) tiene riassunto e appunti di scena e controlla la coerenza.
- **Installazione guidata del motore (`llama-server`):** scarica automaticamente la build CUDA/CPU ufficiale da `llama.cpp` dentro `runtime/` e consente la **disinstallazione completa con 1 clic** senza lasciare tracce.
- **Gestore Modelli `.gguf`:** catalogo con 6 modelli (Cydonia 24B v4.3, Gemma 4 12B Heretic e Gemma 4 26B-A4B Heretic MoE come AI Attore, Qwen 3.5 9B e 4B come AI Regista, Qwen 3 VL 8B per le immagini), importazione diretta di file `.gguf` già presenti sul tuo PC, **stima dei download in ore e minuti** ed **eliminazione modelli con 1 clic**.

### Salotto Letterario & Regia Narrativa
- **Chi comincia lo scegli tu:** ogni nuova storia nasce senza messaggi automatici; scrivi la prima azione oppure lascia che apra il personaggio.
- **Anti-impersonazione utente rafforzata:** regole esplicite all'inizio e alla fine del contesto, esclusione della scheda attiva dell'utente al turno di apertura e *stop token* automatici sui nomi dei profili utente per impedire all'AI di parlare o agire al tuo posto.
- **Stili, Esplicito e Controllo Totale:** 8 stili letterari (Classico, Gotico, Noir, Fantasy Epico, Intimista, Contemporaneo, Erotico + stile personalizzato), interruttore **Esplicito**, scene con più personaggi, varianti con riscrittura, modifica dei messaggi, **Torna qui** con Annulla, ricordi bloccabili e **Lorebook** a parole chiave.

### Archivio SQLite, Importa / Esporta e Migrazione V1
- **Database locale statico (`rusqlite`):** se provieni dalla precedente V1 (`project_master.db` o vecchio `ai_chara_play.db`), il programma migra automaticamente i tuoi dati creando prima una copia di sicurezza in `data/backups/`.
- **Importa ed esporta** (dalla Libreria):
  - **Esporta** una storia in **JSON completo (`.json`)** (conserva stile, ricordi, Lorebook e tutte le varianti), **Markdown (`.md`)**, **testo semplice (`.txt`)** o **HTML stampabile (`.html`)** dentro `data/exports/`.
  - **Importa una chat** salvata in `.json`, `.jsonl` (SillyTavern), `.md`, `.txt` o `.html`: diventa una storia nuova, quelle che hai già non cambiano.

### Collegamento Smartphone Android (Wi-Fi Locale QR + PIN)
- **Spento di default e solo rete di casa:** accendilo da **Quinte → Telefono** quando vuoi collegare il telefono (solo Android 15+). Tutto il traffico è cifrato (TLS 1.3).
- **QR Code + PIN separati:** inquadra il QR dal telefono e inserisci il PIN mostrato sul PC; la porta è automatica o si sceglie a mano nelle impostazioni di rete.
- **Stessa storia su PC e telefono:** vedi i messaggi in tempo reale, accendi i motori del PC dal telefono e scollega un dispositivo quando vuoi.

### Aggiornamenti integrati (Offline `.zip` & Online GitHub)
- Da **Quinte → Programma** puoi:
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
│   └── ui/               Interfaccia offline (WebView2, zero CDN)
├── android/              App companion Android (Kotlin + Jetpack Compose)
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
