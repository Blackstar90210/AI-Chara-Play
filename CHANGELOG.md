# Changelog — AI Chara-Play

Tutte le modifiche rilevanti di **AI Chara-Play** sono documentate in questo file in ordine cronologico inverso.

## [1.0.0] - 08.12.2026
### Aggiunto
- **Nome ufficiale `AI Chara-Play` e prima release stabile `v1.0.0`:**
  - Rinomina completa di interfaccia Desktop/PWA, motore locale, esportazioni, lanciatori Windows (`Avvia_AI_Chara-Play.bat`, `Configura_Firewall_WiFi.bat`), Guida Rapida e pacchetto portatile `AI-Chara-Play-v1.0.0.zip`.
  - Migrazione trasparente del database locale verso `data/ai_chara_play.db` (mantenendo retrocompatibilità automatica se esiste un precedente `project_master.db`).
- **Rilevamento nuove versioni e cronologia aggiornamenti (`engine/updater.py` + modale Aggiornamenti in `ui/`):**
  - Endpoint `GET /api/v1/updates/status` (zero traffico di rete, legge stato salvato e `CHANGELOG.md` locale) e `POST /api/v1/updates/check` (solo `localhost`, verifica su GitHub Releases di `Blackstar90210/AI-Chara-Play` con confronto SemVer e validazione rigorosa degli URL GitHub).
  - Pulsante versione nella barra superiore con indicatore automatico in caso di nuova release disponibile, scheda download sicuro dello ZIP e cronologia leggibile degli aggiornamenti direttamente dentro l'app.
- **Automazione GitHub CI & Releases (`.github/workflows/ci.yml`, `.github/workflows/release.yml`):**
  - Test automatici `pytest` su ogni push/PR e build automatica della GitHub Release Windows con pacchetto portatile `.zip` + checksum `SHA-256` a ogni tag `v*.*.*`.
- **`README.md` completo** in italiano con scopo del programma, architettura Doppia AI, funzionalità, requisiti, installazione, privacy e guida agli aggiornamenti.

## [1.0.0-rc.1] - 08.12.2026
### Aggiunto
- **Runtime Guidato, Smartphone Wi-Fi/PWA, Sicurezza e QA:**
  - `engine/runtime_manager.py`: verifica stato e installazione guidata dalle release ufficiali `ggml-org/llama.cpp` (Windows CUDA + CPU) con progresso SSE e protezione anti zip-slip.
  - `engine/server.py`: selettore file nativo Windows `POST /api/v1/models/browse`, endpoint `/api/v1/runtime/*`, blocco completo anche su `/` per client LAN quando l'accesso Smartphone è spento, protezione anti-CSRF (`Origin`), header di sicurezza (`CSP`, `X-Frame-Options`, `X-Content-Type-Options`, `Referrer-Policy`) e validazione esadecimale rigorosa di `avatar_accent`.
  - `engine/lan_auth.py`: confinamento stretto sulle sole reti private RFC 1918 (`10/8`, `172.16/12`, `192.168/16`) e IPv6 ULA (`fc00::/7`).
  - `ui/sw.js`, `ui/index.html`, `ui/js/api-client.js`, `ui/js/app.js`: supporto PWA completo (Service Worker locale + meta iOS), pulsante **"Prepara motore AI"**, selezione nativa `.gguf` e pulsante **"Disconnetti"** su smartphone.
  - `Configura_Firewall_WiFi.bat`: script guidato Windows (ASCII CRLF) per aprire/chiudere la porta locale `8765` solo sul profilo di rete Privata/Casa.
- **Pacchetto Windows Portatile e Guida Rapida:**
  - Creati `LEGGIMI_GUIDA_RAPIDA.md` e `LEGGIMI_GUIDA_RAPIDA.html` in italiano semplice per l'utente finale.
  - Creato `scripts/build_release_zip.ps1` per generare il pacchetto portatile con Python 3.12 Embedded senza dati privati.
- **Gestione Modelli Scaricati:**
  - Aggiunto endpoint `DELETE /api/v1/models/{model_id}` (solo localhost): ferma preventivamente `llama-server` se il modello è attivo ed elimina il file `.gguf` dal disco solo se dentro `models/`.
  - Aggiunti in `ui/` il riepilogo **"Modelli Scaricati e Pronti sul PC"** con spazio occupato + pulsanti **Seleziona** / **Elimina** e due selettori rapidi nel **Pannello Regia** per cambiare al volo Attore e Regista.

## [0.3.0-alpha] - 08.12.2026
### Modificato
- **Catalogo Modelli Consigliati Uncensored:** sostituiti tutti i modelli consigliati con varianti *uncensored* / *abliterated* verificate su Hugging Face per roleplay narrativo in italiano (Attore VRAM: `NemoMix Unleashed 12B Q5_K_M`, `Cydonia 24B v4.1 Q4_K_S`, `Gemma 3 12B Abliterated Q5_K_M`; Regista RAM: `Qwen 2.5 3B Abliterated Q4_K_M`, `Dolphin 3.0 Llama 3.2 3B Q4_K_M`).

### Aggiunto
- **Collegamento Live UI ↔ Motore:**
  - Endpoint `GET /api/v1/bootstrap` per caricamento iniziale immediato (con isolamento `remote` riservato al solo PC locale).
  - Generazione di **QR Code SVG reale scansionabile offline** tramite `segno` (contenente solo `lan_url`, mai il PIN).
  - Collegamento live completo a SQLite, streaming SSE reale, Gestore Modelli reale, Regia, Memoria & Lorebook, sblocco PIN reale su Smartphone LAN e fallback dimostrativo su `file://`.
  - Lanciatore Windows doppio clic con avvio automatico del motore locale e apertura in finestra pulita.

## [0.2.0-alpha] - 08.12.2026
### Aggiunto
- **Motore Locale (`engine/`):**
  - `engine/database.py`: persistenza SQLite locale per storie, messaggi/varianti, personaggi AI, personaggi utente multipli, scenari, memoria, Lorebook e registro modelli `.gguf`.
  - `engine/llama_orchestrator.py`: orchestrazione di due processi `llama-server` distinti (`--n-gpu-layers 999` 100% VRAM per l'AI Attore su porta `8771` e `--n-gpu-layers 0` 100% RAM/CPU per l'AI Regista su porta `8772`), streaming SSE e chiusura pulita garantita.
  - `engine/model_manager.py`: catalogo modelli italiani consigliati, scansione automatica `models/`, importazione file `.gguf` locali con verifica intestazione e download reale con barra avanzamento SSE.
  - `engine/prompt_builder.py`: composizione deterministica dei paletti in italiano (anti-impersonazione, Esplicito ON/OFF, stili letterari, Lorebook per parole chiave e budget token) + prompt del Regista.
  - `engine/lan_auth.py` & `engine/exporters.py`: protezione rete locale RFC 1918, PIN 6 cifre anti-forza bruta, cookie `HttpOnly` ed esportazione XSS-safe in `.md`, `.txt` e `.html`.

## [0.1.0-alpha] - 08.12.2026
### Aggiunto
- Definizione contratto API locale (`engine/CONTRATTO_API.md`) e prototipo completo dell'interfaccia "Salotto Letterario" 100% offline per PC (3 colonne richiudibili) e Smartphone PWA con supporto multi-personaggio AI e multi-personaggio Utente.
