# AI Chara-Play (v2.0 — Edizione Nativa)

Applicazione **portatile Windows `.exe`** (zero installazione, zero `.bat`, zero Python) per roleplay narrativo in italiano con **Doppia AI locale** (**Attore in VRAM** + **Regista in RAM** via `llama.cpp`), affiancata da una piccola app **Android nativa (`.apk`)** ottimizzata per l'uso a una mano sulla rete Wi-Fi di casa tramite **QR Code + PIN**.

## Struttura
- `desktop/` — Applicazione desktop portatile Windows in **Rust + Tauri v2** (`AI-Chara-Play.exe`).
- `android/` — App companion Android nativa in **Kotlin + Jetpack Compose** (`AI-Chara-Play-Companion.apk`).
- `docs/` — Contratto API condiviso e guide rapide utente.

> Stato attuale: **Fase 1 completata (`v2.0.0-alpha.1`)** — pacchetto portatile locale pronto in `releases/AI-Chara-Play-v2.0.0-alpha.1-win64-portable.zip`. Vedi `PROGETTO.md` per il piano operativo.
