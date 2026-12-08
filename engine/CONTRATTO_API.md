# Project-Master — Contratto API Locale (`engine/` ↔ `ui/`)

**Versione contratto:** `1.0.0-phase1`  
**Data:** 08.12.2026  
**Autore:** Dario (`dario-motore-ai_locale`) — su incarico di Alberto (`alberto-lead-software`)  
**Destinatari:** Viola (`viola-ui-roleplay`), Pietro (`pietro-qa-narrativa`), Maria Grazia (`maria-grazia-auditor-security`)

---

## 1. Decisioni Architetturali Confermate (Fase 1)

Per rispettare il vincolo **Windows pronto all'uso**, **100% locale** e **separazione netta VRAM/RAM**, lo stack tecnico confermato per la V1 è:

| Componente | Tecnologia scelta | Motivazione operativa |
|---|---|---|
| **Backend locale (`engine/`)** | **Python 3.12+ / FastAPI + Uvicorn + SQLite** | Gestione affidabile di processi figli Windows (`llama-server`), streaming SSE nativo, SQLite integrato senza server esterni, facilmente distribuibile in modalità portatile Windows (Python embedded) in Fase 5. |
| **Motore AI Attore (GPU)** | `llama-server` (build CUDA) su porta interna `127.0.0.1:8771` | Tutti gli strati su GPU (`-ngl 999`), vincolato alla **RTX 5070 Ti (16 GB VRAM)**. Non esposto mai sulla LAN. |
| **Motore AI Regista (CPU)** | `llama-server` (build CPU) su porta interna `127.0.0.1:8772` | Zero strati su GPU (`-ngl 0`), vincolato a **RAM (32 GB) + CPU Ryzen 5800X** (`-t 8` configurabile). Disattivabile via interfaccia. Non esposto mai sulla LAN. |
| **Frontend (`ui/`)** | **HTML5 + CSS3 + JavaScript modulare (PWA) senza CDN** | Servito direttamente da FastAPI in locale, zero dipendenze da server esterni, zero font remoti, funzionante offline e installabile come PWA su Android/iPhone. |
| **Database locale (`data/`)** | **SQLite** (`data/project_master.db`) | Un solo file locale nella cartella utente, backup semplice, nessuna telemetria. |

---

## 2. Rete Locale (LAN), Porte e Sicurezza Accesso Smartphone

- **Porta principale applicazione:** `8765` (configurabile in `data/config.json`).
- **Modalità predefinita (solo PC):** il server ascolta su `127.0.0.1:8765`.
- **Modalità "Collega Smartphone" attiva:** il server ascolta anche sull'interfaccia LAN privata (es. `192.168.x.x:8765` o `10.x.x.x:8765`), bloccando qualsiasi origine non appartenente a sottoreti private RFC 1918 (`127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`).
- **Autenticazione differenziata:**
  - Richieste provenienti da `127.0.0.1` / `::1` (stesso PC): **accesso diretto senza PIN**.
  - Richieste provenienti da dispositivi LAN (smartphone/tablet): **bloccate finché non si completa lo sblocco PIN** (`POST /api/v1/remote/auth`), che rilascia un cookie di sessione `HttpOnly; SameSite=Strict` (o header `X-PM-Session` per client dedicati) valido per la sessione.
- **Regole di riservatezza obbligatorie:**
  - Il PIN **non compare mai** nell'URL del QR Code (il QR contiene solo `http://<IP-LAN>:8765/`).
  - PIN, token di sessione e testi reali delle chat **non vengono mai scritti nei log**.
  - Protezione anti-forza bruta sul PIN: massimo **5 tentativi errati**, poi blocco temporaneo di **60 secondi** (`HTTP 429`).

---

## 3. Convenzioni Generali API

- **Prefisso:** `/api/v1`
- **Formato dati:** `application/json; charset=utf-8`
- **Streaming testuale:** `text/event-stream` (Server-Sent Events — SSE) per generazione risposte AI e avanzamento download modelli `.gguf`.
- **Date:** formato ISO 8601 UTC (`2026-12-08T13:15:00Z`).
- **Formato errori standard (sempre leggibile in italiano semplice):**

```json
{
  "error": {
    "code": "ACTOR_NOT_READY",
    "message": "Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI.",
    "details": {}
  }
}
```

### Codici errore principali

| HTTP | `error.code` | Significato lato utente |
|---|---|---|
| `400` | `VALIDATION_ERROR` | Uno o più campi compilati non sono validi. |
| `401` | `PIN_REQUIRED` | Sessione smartphone non autenticata o scaduta. |
| `403` | `LAN_DISABLED` | L'accesso da smartphone è disattivato sul PC. |
| `404` | `NOT_FOUND` | Storia, personaggio, scenario o messaggio non trovato. |
| `409` | `GENERATION_IN_PROGRESS` | È già in corso una risposta per questa storia. |
| `429` | `PIN_RATE_LIMITED` | Troppi tentativi errati di PIN; attendere 60 secondi. |
| `503` | `ACTOR_NOT_READY` | Il motore Attore (GPU) non è avviato o sta caricando il modello. |
| `507` | `INSUFFICIENT_DISK_SPACE` | Spazio su disco insufficiente per scaricare il modello scelto. |

---

## 4. Elenco Completo degli Endpoint

### 4.1 Sistema, Bootstrap e Stato Doppia AI (VRAM + RAM)

#### `GET /api/v1/bootstrap`
Carica in una sola richiesta lo stato iniziale completo dell'app (`system`, `is_localhost`, `preferences`, `personas`, `characters`, `scenarios`, `stories`, `models`, più `remote` solo quando la richiesta arriva dal PC locale `127.0.0.1`).

#### `GET /api/v1/system/status`
Restituisce lo stato attuale del motore Doppia AI, l'occupazione stimata/rilevata di VRAM e RAM, e le preferenze globali.

```json
{
  "app_version": "0.1.0-alpha",
  "mode": "live",
  "hardware_profile": {
    "gpu_name": "NVIDIA GeForce RTX 5070 Ti",
    "vram_total_mb": 16384,
    "vram_used_mb": 9420,
    "ram_total_mb": 32768,
    "ram_used_mb": 3180,
    "cpu_name": "AMD Ryzen 7 5800X"
  },
  "actor": {
    "status": "ready",
    "model_id": "nemomix-unleashed-12b-q5km",
    "model_name": "NemoMix Unleashed 12B — Roleplay Uncensored (Q5_K_M)",
    "device": "GPU (CUDA / VRAM)",
    "vram_estimated_mb": 9938,
    "context_tokens": 8192
  },
  "director": {
    "enabled": true,
    "status": "idle",
    "model_id": "qwen25-3b-abliterated-regista-q4km",
    "model_name": "Qwen 2.5 3B Abliterated — Regista Uncensored (Q4_K_M)",
    "device": "CPU + RAM",
    "ram_estimated_mb": 2537,
    "last_update_ms": 1420
  },
  "remote_access": {
    "enabled": false,
    "lan_url": "http://192.168.1.42:8765",
    "active_devices": 0
  }
}
```

#### `PATCH /api/v1/system/director`
Attiva o disattiva globalmente l'AI Regista in RAM (senza toccare l'AI Attore in VRAM).
- **Body:** `{ "enabled": true }`
- **Risposta `200`:** blocco `director` aggiornato.

#### `GET /api/v1/system/preferences` / `PATCH /api/v1/system/preferences`
Salva e recupera le preferenze dell'interfaccia sincronizzate tra PC e Smartphone:
```json
{
  "theme": "dark",
  "font_family": "serif",
  "font_size_px": 17,
  "line_height": 1.75
}
```

---

### 4.2 Accesso Smartphone (QR Code + PIN in Rete Locale)

#### `GET /api/v1/remote/config` *(solo localhost PC)*
Restituisce configurazione accesso LAN, URL per generare il QR Code, il QR Code SVG reale offline (`qr_svg`, contenente solo `lan_url` e mai il PIN) e stato PIN corrente (mai esposto a client remoti).
```json
{
  "enabled": true,
  "lan_ip": "192.168.1.42",
  "port": 8765,
  "lan_url": "http://192.168.1.42:8765/",
  "pin_display": "482-915",
  "pin_mode": "temporary",
  "active_sessions": 1
}
```

#### `POST /api/v1/remote/toggle` *(solo localhost PC)*
Attiva o disattiva l'accesso dalla rete Wi-Fi locale. Disattivandolo, tutte le sessioni smartphone attive vengono revocate immediatamente.
- **Body:** `{ "enabled": true }`

#### `POST /api/v1/remote/pin/regenerate` *(solo localhost PC)*
Genera un nuovo PIN a 6 cifre (o imposta un PIN personalizzato scelto dall'utente, minimo 6 cifre) e revoca le sessioni precedenti se `revoke_existing: true`.
- **Body:** `{ "custom_pin": null, "revoke_existing": true }`

#### `POST /api/v1/remote/auth` *(da smartphone su LAN)*
Valida il PIN inserito sullo smartphone e apre la sessione locale.
- **Body:** `{ "pin": "482915", "device_label": "Smartphone Wi-Fi" }`
- **Risposta `200`:** `{ "authenticated": true, "expires_in_hours": 12 }` + cookie `HttpOnly`.

#### `POST /api/v1/remote/logout`
Disconnette la sessione smartphone corrente.

---

### 4.3 Gestore Modelli AI (`.gguf`)

#### `GET /api/v1/models/catalog`
Restituisce il catalogo consigliato (separato tra ruolo `actor` per GPU/VRAM e ruolo `director` per CPU/RAM) e lo stato locale (`not_installed`, `downloading`, `installed`, `active`).

**Catalogo modelli italiani consigliati (tutti in formato uncensored / abliterated per roleplay libero ed esplicito):**

| Ruolo | Modello consigliato | Peso file | Memoria stimata | Profilo d'uso |
|---|---|---|---|---|
| **Attore (VRAM)** | **NemoMix Unleashed 12B — Roleplay Uncensored (`Q5_K_M`)** | ~8,13 GiB | ~9,7 GB VRAM | **Consigliato bilanciato**: italiano naturale, ottimo ritmo dialogico, zero rifiuti in Modalità Esplicita e ampio margine di contesto nei 16 GB della RTX 5070 Ti. |
| **Attore (VRAM)** | **Cydonia 24B v4.1 — Prosa Letteraria Uncensored (`Q4_K_S`)** | ~12,62 GiB | ~14,6 GB VRAM | **Qualità letteraria alta**: prosa ricca su base Mistral Small 24B, sfumature psicologiche profonde e zero censure nei 16 GB VRAM. |
| **Attore (VRAM)** | **Gemma 3 12B Abliterated — Dialoghi Uncensored (`Q5_K_M`)** | ~7,87 GiB | ~9,4 GB VRAM | **Alternativa scorrevole**: molto forte sulla coerenza dei dialoghi in italiano e nelle scene intimiste o passionali, privato dei filtri di rifiuto. |
| **Regista (RAM)** | **Qwen 2.5 3B Abliterated — Regista Uncensored (`Q4_K_M`)** | ~1,80 GiB | ~2,5 GB RAM | **Consigliato Regista**: veloce su Ryzen 5800X, segue istruzioni strutturate per riassunti memoria e Lorebook anche con scene esplicite senza bloccarsi. |
| **Regista (RAM)** | **Dolphin 3.0 Llama 3.2 3B — Regista Uncensored (`Q4_K_M`)** | ~1,88 GiB | ~2,6 GB RAM | **Alternativa Regista**: leggero in RAM, buono per schede di continuità e appunti letterari senza censure. |

#### `POST /api/v1/models/download`
Avvia il download di un modello del catalogo nella cartella locale `models/`.
- **Body:** `{ "model_id": "nemomix-unleashed-12b-q5km" }`
- **Risposta `202`:** `{ "job_id": "dl_01", "model_id": "nemomix-unleashed-12b-q5km", "total_bytes": 8727630656 }`

#### `GET /api/v1/models/download/{job_id}/stream` *(SSE)*
Emette eventi `progress`, `completed`, `error` con percentuale, MB scaricati e velocità.

#### `POST /api/v1/models/import` *(solo localhost PC)*
Registra un file `.gguf` già presente sul PC dell'utente (verificando l'intestazione `GGUF`).
- **Body:** `{ "file_path": "C:\\...\\mio-modello.gguf", "role": "actor", "display_name": "Modello Personale" }`

#### `POST /api/v1/models/browse` *(solo localhost PC)*
Apre la finestra nativa di Windows per scegliere un file `.gguf` senza copiare percorsi a mano.

#### `GET /api/v1/runtime/status` / `POST /api/v1/runtime/install` / `GET /api/v1/runtime/install/{job_id}/stream` *(install solo localhost PC)*
Verifica se i binari `llama-server` (CUDA + CPU) sono presenti in `runtime/` e consente l'installazione guidata dalle release ufficiali di `ggml-org/llama.cpp` con barra di avanzamento SSE ed estrazione sicura anti zip-slip.

#### `POST /api/v1/models/activate`
Carica il modello scelto sul relativo processo (`actor` in VRAM oppure `director` in RAM).
- **Body:** `{ "model_id": "nemomix-unleashed-12b-q5km", "role": "actor" }`

#### `DELETE /api/v1/models/{model_id}` *(solo localhost PC)*
Elimina un modello scaricato o importato: se attivo ferma prima `llama-server`, cancella il file `.gguf` dal disco **solo se** si trova dentro la cartella locale `models/` (se era importato da un'altra cartella del PC lo rimuove solo dall'elenco senza cancellare il file originale) e riallinea lo stato dell'orchestratore.

---

### 4.4 Personaggi AI, Personaggi Utente e Scenari

#### Personaggi AI (`/api/v1/characters`)
- `GET /api/v1/characters` — elenco completo.
- `POST /api/v1/characters` — crea scheda personaggio.
- `PUT /api/v1/characters/{id}` — modifica scheda.
- `DELETE /api/v1/characters/{id}` — elimina scheda.

```json
{
  "id": "char_elena",
  "name": "Contessa Elena Valenti",
  "subtitle": "Antiquaria veneziana dal passato oscuro",
  "avatar_initials": "EV",
  "avatar_accent": "#C89D5C",
  "appearance": "Capelli corvini raccolti con un fermaglio d'argento, sguardo attento color ambra, abiti scuri di taglio impeccabile.",
  "personality": "Colta, misurata, ironica ma protettiva verso chi si guadagna la sua fiducia. Non si lascia mai intimorire facilmente.",
  "speech_style": "Italiano elegante e controllato, frasi ben ritmate, pause cariche di sottintesi.",
  "boundaries": "Mantiene coerenza psicologica; anche in modalità esplicita conserva eleganza espressiva e consenso esplicito.",
  "opening_message": "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia.* «Non mi aspettavo una visita a quest'ora. Accomodati pure, ma dimmi subito se porti notizie o soltanto altri segreti.»",
  "tags": ["Gotico", "Mistero", "Venezia"]
}
```

#### Personaggio Utente (`/api/v1/personas`) — Identità Multiple
L'utente può creare e mantenere più schede personaggio proprie (es. identità diverse per storie o generi differenti, oppure più personaggi giocanti nella stessa storia).
- `GET /api/v1/personas` — elenco completo dei personaggi utente.
- `POST /api/v1/personas` — crea un nuovo personaggio utente.
- `PUT /api/v1/personas/{id}` — modifica un personaggio utente esistente.
- `POST /api/v1/personas/{id}/default` — imposta un personaggio utente come predefinito per le nuove storie.
- `DELETE /api/v1/personas/{id}` — elimina un personaggio utente (bloccato se è l'unico rimasto, così l'utente ha sempre almeno un'identità attiva).
- **Campi:** `id`, `name`, `role_summary`, `appearance`, `notes`, `avatar_initials`, `avatar_accent`, `is_default`.
- **Regola di sistema vincolante:** il backend inietta automaticamente nel prompt la direttiva *anti-impersonazione* riferita al personaggio utente attivo (e alle sue eventuali altre identità presenti nella storia), affinché l'AI non scriva mai azioni, pensieri o battute al posto dell'utente.

#### Scenari (`/api/v1/scenarios`)
- `GET /api/v1/scenarios`, `POST /api/v1/scenarios`, `PUT /api/v1/scenarios/{id}`, `DELETE /api/v1/scenarios/{id}`.
- Campi: `id`, `title`, `setting`, `atmosphere`, `opening_premise`, `default_style`, `default_explicit`, `recommended_character_ids`.

---

### 4.5 Storie, Paletti di Regia e Multi-Personaggio

#### `GET /api/v1/stories` / `POST /api/v1/stories` / `GET /api/v1/stories/{id}` / `DELETE /api/v1/stories/{id}`
Una storia rappresenta una sessione completa di roleplay con cronologia, personaggi attivi, paletti di regia, memoria e Lorebook associato.

```json
{
  "id": "story_venezia_01",
  "title": "Notte sul Rio dei Mendicanti",
  "updated_at": "2026-12-08T13:05:00Z",
  "scenario_id": "scen_palazzo_venezia",
  "user_persona_id": "persona_luca",
  "active_character_ids": ["char_elena", "char_lorenzo"],
  "settings": {
    "explicit_mode": false,
    "literary_style": "gotico",
    "custom_style_prompt": "",
    "pov": "third_person",
    "response_length": "medium",
    "creativity": "balanced",
    "director_enabled": true
  }
}
```

#### `PATCH /api/v1/stories/{id}/settings`
Aggiorna in tempo reale qualsiasi parametro di regia: lo **switch `explicit_mode` ON/OFF**, lo **stile letterario**, il personaggio utente attivo nella storia (`user_persona_id`) o l'elenco **`active_character_ids`** per il multi-personaggio AI. Effetto immediato dal turno successivo.

**Valori ammessi per `literary_style`:**
`classico`, `gotico`, `noir`, `fantasy_epico`, `intimista`, `contemporaneo`, `personalizzato`.

**Valori ammessi per `response_length`:** `short` (breve), `medium` (equilibrata), `long` (estesa/letteraria).  
**Valori ammessi per `creativity`:** `precise` (coerente), `balanced` (equilibrata), `vivid` (creativa).

---

### 4.6 Chat Narrativa, Streaming, Varianti, Modifica e Rewind

#### `POST /api/v1/stories/{id}/messages/stream` *(SSE)*
Invia il messaggio dell'utente e riceve la risposta dell'AI Attore in streaming.

- **Body:**
```json
{
  "content": "*Mi tolgo il cappotto bagnato e lo appoggio sulla sedia.* «Ho trovato il diario nella biblioteca chiusa. Ma manca l'ultima pagina.»",
  "user_persona_id": "persona_viaggiatore",
  "target_character_id": null
}
```
*(Se `user_persona_id` è omesso, viene usato il personaggio utente principale impostato nella storia; specificarlo consente all'utente di muovere più personaggi propri nella stessa sessione. Se `target_character_id` è nullo in modalità multi-personaggio AI, il motore coordina la risposta naturale dei personaggi presenti in scena.)*

- **Eventi SSE emessi:**
  - `event: message_start` → `{ "message_id": "msg_14", "speaker_id": "char_elena", "speaker_name": "Contessa Elena Valenti", "variant_index": 0, "variants_total": 1 }`
  - `event: token` → `{ "delta": "«Sapevo che " }`
  - `event: message_done` → `{ "message_id": "msg_14", "full_text": "...", "tokens_generated": 148, "tokens_per_sec": 42.5 }`
  - `event: director_status` → `{ "status": "updating" }` e poi `{ "status": "ready", "memory_updated": true, "activated_lore_ids": ["lore_01"] }`

#### `POST /api/v1/stories/{id}/messages/{msg_id}/regenerate` *(SSE)*
Genera una nuova variante per un messaggio AI esistente, conservando le varianti precedenti navigabili (`1/2`, `2/2`, ecc.).

#### `POST /api/v1/stories/{id}/messages/{msg_id}/variants/{index}`
Imposta come attiva la variante selezionata dall'utente.

#### `PATCH /api/v1/stories/{id}/messages/{msg_id}`
Modifica il testo di un messaggio (sia dell'utente sia dell'AI).
- **Body:** `{ "content": "Nuovo testo corretto dall'utente" }`

#### `POST /api/v1/stories/{id}/rewind`
Riporta la storia esattamente al messaggio indicato, eliminando (o archiviando in ramo) tutti i messaggi successivi.
- **Body:** `{ "to_message_id": "msg_10" }`

#### `POST /api/v1/stories/{id}/stop`
Interrompe immediatamente la generazione in corso mantenendo il testo già ricevuto.

---

### 4.7 Memoria Asincrona & Lorebook (Modificabili dall'Utente)

#### `GET /api/v1/stories/{id}/memory` / `PUT /api/v1/stories/{id}/memory`
Legge o salva manualmente il riassunto narrativo e gli appunti di regia aggiornati dall'AI Regista.
```json
{
  "summary": "L'utente ha raggiunto Palazzo Valenti sotto la pioggia con il diario incompleto...",
  "director_notes": "Mantenere tensione sottile tra Elena e Lorenzo; ricordare il fermaglio d'argento.",
  "locked_by_user": false,
  "updated_at": "2026-12-08T13:06:12Z"
}
```

#### `GET /api/v1/stories/{id}/lorebook` / `POST /api/v1/stories/{id}/lorebook` / `PUT /api/v1/stories/{id}/lorebook/{entry_id}` / `DELETE /api/v1/stories/{id}/lorebook/{entry_id}`
Gestisce le voci di mondo/oggetti/luoghi del Lorebook.
```json
{
  "id": "lore_01",
  "title": "Il Diario di San Samuele",
  "keywords": ["diario", "pagina mancante", "biblioteca"],
  "content": "Manoscritto del 1784 rilegato in pelle verde scuro; contiene la mappa dei passaggi sotto il palazzo.",
  "enabled": true,
  "always_active": false
}
```

---

### 4.8 Esportazione Storia

#### `GET /api/v1/stories/{id}/export?format=md|txt|html`
Restituisce il file scaricabile completo della storia formattata in modo leggibile:
- `md`: Markdown pulito (titolo, personaggi, stile, dialogo completo).
- `txt`: Testo semplice pronto da leggere ovunque.
- `html`: Pagina HTML editoriale autocontenuta pronta per la stampa / salvataggio in PDF dal browser.

---

## 5. Prontezza per Fase 1 (Modalità Prototipo vs Fase 2 Live)

In **Fase 1**, `ui/js/api-client.js` implementa esattamente le firme dati e i flussi di questo contratto usando un motore dimostrativo locale (`mode: "mock"`). In **Fase 2–3**, Dario implementerà questi stessi endpoint in `engine/` e l'interfaccia di Viola potrà passare a `mode: "live"` senza riscrivere i componenti grafici.
