# AI Chara-Play

**AI Chara-Play** è un'applicazione desktop **100% locale per Windows** dedicata al **roleplay narrativo in lingua italiana** (sia non esplicito che esplicito/NSFW), progettata per funzionare senza abbonamenti, senza servizi cloud esterni e senza inviare mai storie o personaggi fuori dal tuo computer.

Basata su un'architettura a **Doppia AI locale** (**AI Attore** sulla scheda video + **AI Regista** in memoria RAM) e dotata di un'interfaccia curata in stile *"Salotto Letterario"*, AI Chara-Play può essere usata sia su PC sia comodamente dallo **smartphone collegato al Wi-Fi di casa** tramite **QR Code + PIN** (come app web installabile PWA).

---

## Scopo del programma

Molti servizi online di roleplay narrativo impongono abbonamenti mensili, filtri rigidi, perdita di coerenza nelle storie lunghe e archiviazione delle conversazioni su server esterni.

**AI Chara-Play** nasce per offrire un'alternativa **privata, controllabile e pronta all'uso**:

- **Privacy totale:** storie, personaggi, Lorebook, impostazioni e preferenze restano salvati esclusivamente in locale sul tuo PC (`data/ai_chara_play.db`).
- **Controllo creativo reale:** decidi in ogni momento stile letterario, personaggi in scena, prospettiva, lunghezza, **Modalità Esplicita (ON/OFF)** e memoria della storia.
- **Pronto all'uso anche per utenti non tecnici:** nessun comando da terminale richiesto nella versione portatile Windows — basta estrarre lo ZIP, avviare con un doppio clic e scaricare (o importare) i modelli `.gguf` direttamente dall'interfaccia grafica.
- **Continuità PC + Smartphone:** inizi una scena al computer e continui dal telefono sul divano, restando sempre e solo dentro la rete Wi-Fi privata di casa.

---

## Architettura Doppia AI (VRAM + RAM)

Per garantire risposte rapide in italiano curato e una memoria solida anche dopo decine di turni, il motore locale separa nettamente due istanze `llama-server` (`llama.cpp`):

```text
[PC Windows / Smartphone su Wi-Fi locale (QR + PIN)]
                        │
                        ▼
       [Interfaccia "Salotto Letterario" (ui/)]
                        │  HTTP / SSE locale (solo LAN)
                        ▼
       [Motore & Database SQLite Locale (engine/)]
         ├──► [AI Attore  — GPU CUDA / VRAM]  → scrive la risposta in italiano
         │                                       seguendo stile e paletti
         └──► [AI Regista — CPU / RAM]        → aggiorna in background memoria,
                                                 Lorebook e appunti di scena
```

- L'**AI Attore** resta fissa nella **VRAM della scheda video** per la massima velocità di generazione.
- L'**AI Regista** (attivabile o disattivabile a scelta) gira su **CPU + RAM** in modo asincrono subito dopo ogni risposta, così non scarica mai il modello principale dalla GPU e non rallenta il turno successivo.

---

## Funzionalità principali

### 1. Personaggi, Identità Utente e Scenari
- **Schede Personaggio AI:** nome, aspetto, personalità, modo di parlare, confini/preferenze e messaggio iniziale.
- **Personaggi Utente multipli:** crea più identità personali, imposta quella predefinita, scegline una per ogni storia o cambiala al volo turno per turno con **"Scrivi come:"**. Regola anti-impersonazione attiva di serie affinché l'AI non agisca né parli mai al posto dell'utente.
- **Multi-personaggio AI:** porta uno o più personaggi AI nella stessa scena scegliendo chi risponde.
- **Libreria Scenari:** crea e riutilizza ambientazioni e atmosfere con stile predefinito.

### 2. Regia Narrativa, Stili e Memoria
- **Modalità Esplicita (ON / OFF):** interruttore immediato con indicatore visivo dedicato e aggiornamento dinamico delle istruzioni di sistema.
- **Stili Letterari:** *Classico/Ottocentesco, Gotico, Noir, Fantasy Epico, Intimista, Contemporaneo* + stile completamente personalizzato.
- **Memoria Automatica & Lorebook:** riassunto di scena e note di regia gestiti dal Regista in background, sempre leggibili e modificabili manualmente; Lorebook con attivazione automatica per parole chiave.
- **Controlli di Chat completi:** streaming in tempo reale, **Rigenera** con cronologia delle varianti (`‹ ›`), **Modifica** di qualsiasi messaggio, **Torna a questo punto** (rewind) ed **Esportazione** in `.md`, `.txt` e `.html` stampabile in PDF.

### 3. Gestore Modelli AI Integrato (`.gguf`)
- Preparazione guidata del motore `llama-server` (Windows CUDA + CPU) in un clic.
- Catalogo integrato di modelli *uncensored / abliterated* adatti al roleplay in italiano (Attore VRAM e Regista RAM) con download guidato e barra di avanzamento.
- Importazione diretta di file `.gguf` già presenti sul PC, selezione rapida dal Pannello Regia ed eliminazione sicura dei modelli scaricati per liberare spazio.

### 4. Accesso Smartphone via QR Code + PIN (PWA)
- Attivabile e disattivabile in qualunque momento dal pulsante **Collega Smartphone** sul PC.
- Genera un **QR Code offline** con l'indirizzo Wi-Fi locale e un **PIN a 6 cifre** (separato dal QR, rigenerabile o personalizzabile).
- Installabile come **PWA** su Android e iPhone per un'esperienza a schermo intero.

### 5. Aggiornamenti e Cronologia Releases
- Dal pulsante versione nella barra superiore (es. `v1.1.0`) puoi aprire il pannello **Aggiornamenti e Cronologia Versioni**.
- **Aggiornamento online da GitHub Releases:** verifica su richiesta nuove release, scarica il pacchetto `.zip` con verifica automatica del checksum `SHA-256`, crea un backup di ripristino e riavvia il programma.
- **Aggiornamento locale da file `.zip`:** permette di scegliere un pacchetto `AI-Chara-Play-vX.Y.Z.zip` dal PC, verificarne versione e integrità e installarlo in sicurezza preservando sempre `data/`, `models/` e `runtime/`.

---

## Requisiti hardware

| Componente | Configurazione consigliata | Configurazione minima |
|---|---|---|
| **Sistema operativo** | Windows 11 (64-bit) | Windows 10/11 (64-bit) |
| **Scheda video (GPU)** | NVIDIA RTX con **12–16 GB VRAM** (es. RTX 5070 Ti) per modelli 12B–24B | GPU NVIDIA 8 GB VRAM (modelli 7B–8B quantizzati) |
| **Memoria RAM** | **32 GB RAM** (per AI Regista in background) | 16 GB RAM (con AI Regista opzionale disattivabile) |
| **Spazio disco** | 15–30 GB liberi per i modelli `.gguf` scelti | ~10 GB liberi per un primo modello |

---

## Installazione e avvio rapido

### Metodo consigliato (Pacchetto Portatile da GitHub Releases)
1. Scarica l'ultimo archivio `AI-Chara-Play-vX.Y.Z.zip` dalla sezione **[Releases](https://github.com/Blackstar90210/AI-Chara-Play/releases)**.
2. Estrai la cartella `AI-Chara-Play` dove preferisci (es. `Desktop` o `Documenti`).
3. Fai doppio clic su **`Avvia_AI_Chara-Play.bat`**: il pacchetto include già Python 3.12 Embedded e tutte le librerie necessarie.
4. Clicca su **Modelli AI** → **Prepara motore AI**, poi scarica o importa il tuo modello `.gguf`.

Per una guida passo-passo completa consulta [LEGGIMI_GUIDA_RAPIDA.md](LEGGIMI_GUIDA_RAPIDA.md).

### Avvio da codice sorgente (Sviluppatori)
Requisito: **Python 3.12+** su Windows.

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r engine\requirements.txt
python -m engine.run --lan --port 8765 --desktop
```

Oppure avvia direttamente con `Avvia_AI_Chara-Play.bat` (rileva automaticamente `.venv/` se `python_embedded/` non è presente).

Per eseguire la suite di test automatici:

```powershell
.\.venv\Scripts\python.exe -m pytest -q
```

Per generare in locale il pacchetto portatile Windows (con Python 3.12 Embedded):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build_release_zip.ps1
```

---

## Come aggiornare senza perdere i propri dati

Questa repository contiene esclusivamente il **codice base vergine** del programma: nessun dato utente, nessuna storia e nessun modello AI è incluso nei pacchetti di rilascio.

Quando installi una nuova release di **AI Chara-Play** (direttamente dal pannello **Aggiornamenti** dentro l'app — da GitHub o da file `.zip` locale — oppure estraendo manualmente il pacchetto):
1. L'updater integrato chiude in sicurezza il motore locale, crea un backup temporaneo dei soli file di programma, applica l'aggiornamento e riavvia automaticamente AI Chara-Play.
2. Le tue cartelle personali non vengono **mai toccate né sovrascritte**:
   - `data/` (database delle storie, personaggi, scenari, memoria e Lorebook)
   - `models/` (file `.gguf` già scaricati)
   - `runtime/` (binari `llama-server` già preparati)

Al riavvio ritroverai tutto esattamente dov'era, con il programma aggiornato.

---

## Privacy e sicurezza

- **Zero telemetria e zero cloud:** nessuna connessione silenziosa verso server esterni all'avvio. Le uniche richieste di rete esterna partono **solo su azione esplicita dell'utente** (preparazione runtime `llama.cpp`, download di un modello `.gguf` scelto dall'utente o clic su *Controlla nuove versioni*).
- **Asset UI 100% offline:** nessun font, script o libreria caricata da CDN esterne.
- **Confinamento LAN stretto:** l'accesso da smartphone è disattivato di default; quando attivato, accetta esclusivamente indirizzi di rete privata locale (RFC 1918 / ULA), protetti da **PIN a 6 cifre** con limite anti-forza bruta, cookie `HttpOnly`, header `CSP` e protezione anti-CSRF.
- **Operazioni critiche solo su localhost:** configurazione PIN, gestione runtime, importazione/eliminazione modelli e controllo aggiornamenti sono accessibili esclusivamente dal PC principale.

---

## Struttura della repository

```text
AI-Chara-Play/
├── .github/workflows/           CI (pytest) e automazione GitHub Releases Windows
├── engine/                      Backend locale FastAPI, SQLite, orchestratore Doppia AI,
│   │                            gestore modelli, runtime llama.cpp, LAN/PIN e updater
│   └── tests/                   Suite di test automatici pytest
├── ui/                          Interfaccia "Salotto Letterario" Desktop + Smartphone PWA
│   ├── css/                     Design system e layout 100% offline
│   ├── js/                      Client API live/mock e controller interfaccia
│   └── assets/                  Icona vettoriale locale
├── scripts/
│   └── build_release_zip.ps1    Generazione pacchetto portatile Windows con Python Embedded
├── Avvia_AI_Chara-Play.bat      Lanciatore Windows doppio clic
├── Configura_Firewall_WiFi.bat  Configurazione guidata porta 8765 (solo rete Privata)
├── LEGGIMI_GUIDA_RAPIDA.md      Guida rapida per l'utente finale
├── LEGGIMI_GUIDA_RAPIDA.html    Versione stampabile/PDF della guida rapida
├── CHANGELOG.md                 Cronologia completa delle versioni
└── README.md                    Questo documento
```

Le cartelle `data/`, `models/`, `runtime/` e `releases/` vengono create automaticamente in locale sul PC dell'utente e sono escluse dal tracciamento Git.
