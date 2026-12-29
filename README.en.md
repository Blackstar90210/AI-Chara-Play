# AI Chara-Play v2.4.0 — Native Portable Edition

[Italiano](README.md) · **English**

<img src="promo/2.4/en/copertina.png" width="100%" alt="AI Chara-Play: the library on the PC and a scene on the phone">

A **100% portable, free Windows desktop app** (no installation, no `.bat` files, no Python) for narrative roleplay in Italian with a **local dual AI** (the **Actor** in **GPU VRAM** and the **Director** in **RAM/CPU**, via `llama.cpp`), a private local database, a carefully designed literary interface and an **Android 15+ companion app (`.apk`)** that works on your home Wi-Fi network only.

> **Please note:** the app interface, its documentation in `CHANGELOG.md` and the AI roleplay are **in Italian**. There is no English interface yet. Button names below are given as you see them on screen, with a translation.

> **Official stable release (`v2.4.0`):**
> - **Windows desktop (`AI-Chara-Play.exe`):** a new interface built around three places (**Libreria** / Library, **Scena** / Scene, **Quinte** / Backstage), a pen with **Parlo** (speak), **Agisco** (act) and **Penso** (think), **automatic story backups**, **«Torna qui»** (return here) with undo, local dual AI, Lorebook and an **Italian language guard**.
> - **Android companion (`android/`):** a native `.apk` for Android 15+ with the same interface, an **encrypted** link to the PC on your home Wi-Fi only, and updates from GitHub Releases with `SHA-256` verification.
>
> **Upgrading from `v2.3.0`:** update the PC and the phone together, then pair the phone again once. See `CHANGELOG.md` (Italian).

---

## Why AI Chara-Play

- **Truly portable:** extract the `.zip` wherever you like and double-click `AI-Chara-Play.exe`. All your data stays inside the same folder (`data/`, `models/`, `runtime/`).
- **Privacy, no cloud, no telemetry:** stories, characters, memories and settings never leave your devices.
- **Native Windows window:** built with **Rust + Tauri v2** (embedded WebView2), with no external browser.

---

## Quick start on Windows (3 steps)

1. Download the latest portable package from the **Releases** page (`AI-Chara-Play-v2.4.0-win64-portable.zip`) and, if you like, check it against the `.sha256` file.
2. Extract everything to a folder of your choice (for example `D:\AI-Chara-Play\`), keeping `WebView2Loader.dll` next to `AI-Chara-Play.exe`.
3. Run **`AI-Chara-Play.exe`**, open **Quinte** (Backstage), press **Scarica il motore** (download the engine) and download or import one `.gguf` model for the Actor and one for the Director. Then create a story: write the first action yourself, or let the character open the scene.

> *Hardware note:* designed for a Windows PC with a dedicated NVIDIA GPU for the Actor (for example **16 GB VRAM**, CUDA) and system **RAM/CPU** for the Director, which is always required. Without any model you can use **Prova senza AI** (try without AI, with placeholder replies) to get to know the app.

---

## Preview

<img src="promo/2.4/en/penna.png" width="100%" alt="A scene on the PC with the three pen modes: speak, act, think">
<img src="promo/2.4/en/libreria.png" width="100%" alt="The story library on PC and phone">
<img src="promo/2.4/en/sicuro.png" width="100%" alt="Backstage: phone link, reading settings and backups">

---

## Main features of v2.4.0

### Dual AI engine and model manager
- **VRAM / RAM split:** the **Actor** runs on an NVIDIA CUDA GPU (`127.0.0.1:8771`) and streams the replies; the **Director** runs on CPU/RAM (`127.0.0.1:8772`), keeps the summary and scene notes, and checks consistency.
- **Guided engine setup (`llama-server`):** downloads the official CUDA/CPU build of `llama.cpp` into `runtime/` and can remove it completely with one click.
- **`.gguf` model manager:** a catalogue of 6 models (Cydonia 24B v4.3, Gemma 4 12B Heretic and Gemma 4 26B-A4B Heretic MoE as Actor, Qwen 3.5 9B and 4B as Director, Qwen 3 VL 8B for images), import of `.gguf` files you already have, download time estimates and one-click model removal.

### Story direction
- **You choose who starts:** a new story has no automatic messages; write the first action or let the character open.
- **The AI does not speak for you:** explicit rules and automatic stop tokens keep it from writing your character's words or actions.
- **Styles and control:** 8 literary styles (Classic, Gothic, Noir, Epic Fantasy, Intimate, Contemporary, Erotic, plus a custom one), an **Esplicito** (explicit content) switch, scenes with several characters, rewrites with variants, message editing, **Torna qui** (return here) with undo, lockable memories and a keyword **Lorebook**.

### Database, import / export and V1 migration
- **Local database (`rusqlite`):** data from the earlier V1 is migrated automatically, after a safety copy in `data/backups/`.
- **Import and export** (from the Library):
  - **Export** a story as full **JSON (`.json`)** (style, memories, Lorebook and all variants), **Markdown (`.md`)**, **plain text (`.txt`)** or **printable HTML (`.html`)** into `data/exports/`.
  - **Import a chat** saved as `.json`, `.jsonl` (SillyTavern), `.md`, `.txt` or `.html`: it becomes a new story and your existing ones are left untouched.

### Android phone link (home Wi-Fi, QR + PIN)
- **Off by default, home network only:** turn it on from **Quinte → Telefono** (Phone) when you want to connect your phone (Android 15+ only). All traffic is encrypted (TLS 1.3).
- **QR code and separate PIN:** scan the QR code with the phone and type the PIN shown on the PC; the port is automatic, or you can set it in the network settings.
- **The same story on PC and phone:** messages appear in real time, you can start the PC engines from the phone and disconnect a device at any time.

### Built-in updates (GitHub or a local `.zip`)
- From **Quinte → Programma** (App) you can:
  - **Check for and download new releases from GitHub** (pre-releases are optional), with mandatory **SHA-256** verification.
  - On Android, updates come straight from GitHub and are kept separate from the chat link.
  - **Update offline from a local `.zip`**, seeing the version and files first.
  - The **`data/`**, **`models/`** and **`runtime/`** folders are never overwritten; a backup is made first and restored if something fails.

---

## Folder and repository layout

```text
AI-Chara-Play/
├── desktop/
│   ├── src-tauri/        Native Rust + Tauri v2 backend (SQLite, dual AI, updater, import/export)
│   └── ui/               Offline interface (WebView2, no CDN)
├── android/              Android companion app (Kotlin + Jetpack Compose)
├── docs/                 Shared API contract v2 (`CONTRATTO_API_V2.md`, Italian)
├── CHANGELOG.md          Version history (Italian)
└── README.md             Italian guide
```

When you run the portable package, only these local folders are created next to `AI-Chara-Play.exe` (they are excluded from Git to protect your private data):
- `data/` — the SQLite database `ai_chara_play.db`, automatic backups, WebView2 cache and exported chats.
- `models/` — your downloaded or imported `.gguf` files.
- `runtime/` — the local `llama-server` binaries managed by the app.

---

## Building from source (Windows developers)

Requirements: **Rust** (`stable-x86_64-pc-windows-gnu` with the MinGW UCRT toolchain, or MSVC) and **Node.js** for optional JS syntax checks.

```powershell
# Run the full test suite
Push-Location desktop/src-tauri
rustup run stable-x86_64-pc-windows-gnu cargo test

# Build the portable release executable (AI-Chara-Play.exe)
rustup run stable-x86_64-pc-windows-gnu cargo build --release --bin AI-Chara-Play
Pop-Location
```

The executable is created in `desktop/src-tauri/target/release/AI-Chara-Play.exe`, together with `WebView2Loader.dll`.

---

## Support the project

AI Chara-Play is free. If you like it, you can buy me a coffee. Donating is optional and doesn't unlock any extra features.

<a href="https://paypal.me/LucaMaiolini"><img src="https://img.shields.io/badge/Donate_with-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Donate with PayPal" height="36"></a> <a href="https://ko-fi.com/blackstar90210"><img src="https://img.shields.io/badge/Support_me_on-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Support me on Ko-fi" height="36"></a>
