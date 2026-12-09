# Changelog — AI Chara-Play (v2.0 Nativa)

Tutte le modifiche rilevanti della nuova edizione nativa di **AI Chara-Play** (`.exe` portatile Windows + `.apk` Android) sono documentate qui in ordine cronologico inverso.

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
