# Changelog — AI Chara-Play (v2.0 Nativa)

Tutte le modifiche rilevanti della nuova edizione nativa di **AI Chara-Play** (`.exe` portatile Windows + `.apk` Android) sono documentate qui in ordine cronologico inverso.

## [2.4.2] - 30.12.2026
### Fix ufficiale (PC Windows + Companion Android 15+ `versionCode = 33`)

- **Motore e modelli:** nuovo ordine. Per l'Attore: Gemma 4 E4B, 12B, 26B-A4B, poi Cydonia 24B. Per il Regista: prima Qwen 3.5 4B, poi 9B.
- **Telefono:** nessuna novità, cambia solo il numero di versione.

## [2.4.1] - 30.12.2026
### Release stabile (PC Windows + Companion Android 15+ `versionCode = 32`)

- **Modelli più chiari:** senza etichette, ognuno con il suo requisito e la pagina di download su Hugging Face.
- **Gemma 4:** E4B per schede da 8 GB e 12B più leggera per schede da 12 GB, al posto della 12B da 8,5 GB.
- Il dettaglio è nella voce `2.4.1-alpha.1` qui sotto.

## [2.4.1-alpha.1] - 30.12.2026
### Modelli più chiari e Gemma 4 per 8 e 12 GB (PC Windows + Companion Android 15+ `versionCode = 31`)

- **Motore e modelli:** tolte le etichette accanto alle AI («Nuovo», «Prosa letteraria», «Da provare» e simili); nomi più semplici e descrizioni basate sulle pagine dei modelli.
- **Requisiti:** ogni AI dice che cosa richiede (memoria della scheda video o del PC).
- **Pagina di download:** ogni AI ha il collegamento alla sua pagina su Hugging Face, che si apre nel browser.
- **Gemma 4:** al posto della 12B da 8,5 GB ci sono **E4B** (schede da 8 GB) e **12B più leggera** (schede da 12 GB). Chi ha già scaricato la vecchia 12B continua a usarla: compare come «Non più in elenco».
- Corretto il peso mostrato per il modello delle immagini (5,8 GB).
- **Telefono:** nessuna novità, cambia solo il numero di versione.

## [2.4.0] - 29.12.2026
### Release stabile (PC Windows + Companion Android 15+ `versionCode = 30`)
**Importante:** aggiorna insieme PC e telefono, poi ricollega il telefono una volta sola con il nuovo QR e il PIN. Le storie, i personaggi e i modelli restano al loro posto.

- **Nuova interfaccia** su PC e telefono: Libreria, Scena e Quinte; la penna con Parlo, Agisco e Penso.
- **Storie al sicuro:** copia automatica giornaliera, ripristino, «Torna qui» con Annulla e risposte interrotte che si possono far continuare.
- **Telefono:** collegamento cifrato (TLS 1.3), tastiera e cursore sistemati quando si riprende un testo.
- Il dettaglio è nelle voci `2.4.0-alpha.1` → `2.4.0-alpha.5` qui sotto.

## [2.4.0-alpha.5] - 22.12.2026

### Migliorato

- **Telefono:** toccando un pezzo già pronto per correggerlo, la tastiera si apre da sola e si scrive dalla fine del testo.

## [2.4.0-alpha.4] - 22.12.2026

### Corretto

- **Telefono:** riprendendo un pezzo, o un messaggio in attesa, il cursore ora è in fondo al testo e non più all'inizio: con la tastiera aperta si continua a scrivere da lì.

## [2.4.0-alpha.3] - 22.12.2026
### La casella di testo mostra quello che comparirà (PC Windows + Companion Android 15+ `versionCode = 27`)
- **Parlo, Agisco, Penso:** premendo il tasto la casella cambia subito. «Parlo» mette le «virgolette» attorno al testo, «Agisco» lo scrive in corsivo, «Penso» lo racchiude nel riquadro «Pensiero, lo vedi solo tu».
- Anche i pezzi già pronti, sopra la casella, hanno lo stesso aspetto che avranno in pagina.
- Se scrivi tu i simboli, il programma non ne aggiunge altri e la casella resta com'è.
- Un pensiero scritto su più righe va in pagina su una riga sola, e le sue parentesi spaiate diventano quadre.
- Quello che riceve l'AI non cambia.

## [2.4.0-alpha.2] - 22.12.2026
### Recupero dell'archivio più sicuro (PC Windows + Companion Android 15+ `versionCode = 26`)
- **Recupero di un archivio danneggiato:** se si interrompe a metà, per esempio perché un altro programma tiene occupato il file, tutto torna com'era. Nella `alpha.1`, in quel caso raro, potevano sparire gli ultimi messaggi.
- **Appunti bloccati:** accanto alla spunta ora è scritto che, quando la togli, il Regista riparte da quel momento.
- **Precisazione sulla `alpha.1`:** il Regista recupera i turni che si era perso, salvo errori ripetuti; dopo tre tentativi falliti di fila riparte dagli ultimi messaggi, e i più vecchi possono restare fuori dal riassunto.
- Chi arriva dalla `2.3.0` trova tutte le novità nella voce `2.4.0-alpha.1`: aggiorna insieme PC e telefono, poi ricollega il telefono una volta sola.

## [2.4.0-alpha.1] - 22.12.2026
### Nuova interfaccia, storie al sicuro e telefono cifrato (PC Windows + Companion Android 15+ `versionCode = 25`)
**Importante:** aggiorna insieme PC e telefono, poi ricollega il telefono una volta sola con il nuovo QR e il PIN. Le storie, i personaggi e i modelli restano al loro posto.

**Nuova interfaccia su PC e telefono**
- Tre luoghi: **Libreria** (storie, personaggi, luoghi), **Scena** (la pagina da leggere e scrivere), **Quinte** (motori, telefono, copie, aggiornamenti).
- Ogni stile letterario ha la sua stanza illustrata, con i suoi colori; luce della pagina Giorno, Notte o automatica.
- La penna ha tre modi, **Parlo**, **Agisco**, **Penso**: i simboli li mette il programma. Quello che scrivi con Penso non raggiunge mai l'AI, nemmeno con parentesi spaiate.
- Il **Taccuino** raccoglie chi è in scena, i ricordi e il tono del racconto. **Cala il sipario** copre tutto con un gesto (F9 sul PC).

**Storie al sicuro**
- **Copia automatica** delle storie una volta al giorno e prima di ogni aggiornamento dell'archivio, con ripristino dalle Quinte; se l'archivio si rovina, il programma propone di ripartire dall'ultima copia buona.
- **Torna qui** toglie anche i ricordi nati dopo quel punto e rimette riassunto e situazione com'erano; si può annullare.
- Una risposta interrotta resta salvata e si può **far continuare**. Se il Regista salta qualche turno (era occupato o spento), al passaggio dopo recupera quelli che si era perso, così il riassunto non resta con dei buchi.
- Le eliminazioni si possono annullare per qualche secondo.
- Nelle storie in cui era stato spento il Regista, ora torna acceso: serve sempre, e nessuna schermata permetteva più di riaccenderlo.

**Collegamento con il telefono**
- Tutto il traffico tra PC e telefono è **cifrato** (TLS 1.3) e il telefono accetta solo il PC il cui codice di sicurezza arriva dal QR o è stato confrontato a mano.
- Se il PC sparisce, la storia aperta resta leggibile finché l'app è aperta e puoi scrivere lo stesso: l'app tiene da parte un messaggio per storia, che parte quando il PC torna. Se nel frattempo la storia è cambiata, chiede prima.
- Le copie delle storie non contengono la chiave del collegamento né i telefoni abbinati: ripristinarne una non fa rientrare un telefono scollegato.
- Dopo 20 PIN sbagliati in tutto, nessun nuovo telefono si collega finché sul PC non premi «Cambia PIN»; un dispositivo muto o troppo insistente non può più bloccare il collegamento.
- **Sipario automatico** con impronta o blocco del telefono, e **Niente schermate** contro foto e registrazioni dello schermo.

**Sotto il cofano**
- Registro dei motori AI per capire perché un avvio fallisce, senza mai scrivere il testo delle storie; avviso sul telefono se sul PC manca un modello.
- Lo scaricamento dei modelli riprende da dove si era fermato e controlla il file prima di usarlo; il motore AI si installa solo se la sua impronta di sicurezza coincide.
- Interfaccia PC divisa in moduli, senza dipendenze esterne e con le stesse protezioni di prima.

## [2.3.0] - 20.12.2026
### Release Ufficiale Stabile (`Latest`, PC Windows + Companion Android 15+ `versionCode = 24`)
Promozione definitiva del ciclo `v2.3.0-alpha.1` → `v2.3.0-alpha.9`, approvata dal CEO:
- **Scudo Lingua Italiana multilivello & anti-inglesismi isolati:** blocco automatico dei passaggi in inglese e delle singole parole intruse (con retry mirato), stop ai prefissi nome in apertura messaggio.
- **Auto-Lorebook frequente & «↻ Rigenera Memoria»:** generazione automatica guidata dagli archetipi di tutti gli 8 stili letterari e rigenerazione manuale della Memoria Lunga su PC e Android.
- **Ottimizzazione RAM `llama-server`:** supporto automatico a `--load-mode none` (con fallback legacy `--no-mmap`), `--parallel 1`, `--cache-ram 512/0`, `--ctx-checkpoints 4/2`, indicatore visivo della modalità RAM in UI e timeout sicuri.
- **Gemma 4 26B-A4B Heretic & fix risposte vuote:** nuovo modello MoE in catalogo (6 modelli totali), `--jinja` e `--reasoning off` automatici per AI Attore e AI Regista, fallback HTTP 400/422, pulizia tag `<think>`/`<|channel>thought` e recupero trasparente `empty_retry`.
- **Blocco invio con AI spente & avvio remoto Wi-Fi LAN:** guardia unificata `ensure_dual_ai_ready` (HTTP `409`), finestra e banner di blocco su Desktop e Android con avvio rapido 1-clic (endpoint `POST /api/v2/lan/ai/start` ed eventi live `ai_status_changed` / SSE `ai_status`), rimossi tutti i fallback silenziosi alla simulazione e risolto il bug `actorReady is not defined`.
- **Aggiornamenti diretti GitHub su Android & interruttore build pre-release:** client HTTPS isolato con allowlist, redirect manuali, verifica obbligatoria `SHA-256`, `FileProvider` e filtro persistente **«Consenti build pre-release (alpha / rc)»** su Desktop e Android; risolto il crash `UnknownFormatConversionException` sulla barra di download (`UpdatesDialog.kt`).
- **Logo ufficiale Windows su Companion Android:** icona adattiva e monocromatica (*Themed Icons*), `mipmap-*` PNG legacy (quadrate e rotonde con bordo oro) e logo `ic_brand_logo.png` nella barra superiore di `PairingScreen`.

## [2.3.0-alpha.9] - 20.12.2026
### Corretto (Fix crash updater Android & fix errore `actorReady is not defined` su Windows)
- **Android — Fix crash al clic su «Scarica e aggiorna» (`UpdatesDialog.kt`):** corretto il crash immediato `UnknownFormatConversionException: Conversion = '·'` sulla barra di avanzamento del download (il simbolo `%` letterale dentro la stringa passata a `.format(...)` veniva interpretato da `java.util.Formatter` come segnaposto invalido). Ora i valori numerici sono formattati separatamente prima dell'interpolazione Kotlin, eliminando qualsiasi rischio di eccezione.
  - **Nota importante per chi arriva da `v2.3.0-alpha.7`:** l'aggiornamento da dentro la `alpha.7` usa la vecchia schermata col bug; installa manualmente l'APK **`v2.3.0-alpha.9`** una sola volta da GitHub Releases (stesso certificato di firma: mantiene tutti i dati e gli abbinamenti), poi gli aggiornamenti successivi torneranno a funzionare direttamente dall'app.
- **Windows — Fix errore `actorReady is not defined` (`desktop/ui/js/app.js`):** rimosso il riferimento residuo alla variabile `actorReady` (non più dichiarata in `handleSendMessage` dopo l'introduzione della guardia `isDualAiReady()` nella `alpha.7`), rimossi i vecchi rami morti di fallback silenzioso alla simulazione in `handleSendMessage` e `handleRegenerateMessage`, e uniformata la guardia di `handleTriggerLoreEvent` a `showDualAiBlockedWarning()`.
- **Allineamento versioni PC + Android:** entrambi avanzati a **`v2.3.0-alpha.9`** (`versionCode = 23` su Android; include il logo ufficiale Windows su Android introdotto in `v2.3.0-alpha.8`).

## [2.3.0-alpha.8] - 20.12.2026
### Aggiunto & Migliorato (Logo ufficiale Windows su app Companion Android)
- **Icona launcher adattiva e monocromatica Android (`ic_launcher_background.xml`, `ic_launcher_foreground.xml`, `ic_launcher_monochrome.xml`, `mipmap-anydpi-v26/`):** sostituito il robottino verde predefinito di Android Studio con la riproduzione vettoriale fedele del logo Windows (`desktop/src-tauri/icons/icon.png`: pennino stilografico dorato `#D4A359`, foro/spacco `#121114`, fascetta e tratto ondulato crema `#ECE7DF` su sfondo `#121114`), proporzionata dentro la safe zone `66×66dp` per icone rotonde/squircle e con variante monocromatica per le *Themed Icons* di Android 13–16.
- **Icone `mipmap-*` PNG legacy:** rimossi i vecchi `.webp` predefiniti e generati i PNG `ic_launcher.png` (da `desktop/src-tauri/icons/icon.png`) e `ic_launcher_round.png` (circolari con bordo oro `#D4A359` e anello sottile `#57452C`) per tutte le densità (`mdpi`–`xxxhdpi`).
- **Logo dentro l'interfaccia Android (`res/drawable-nodpi/ic_brand_logo.png`, `PairingScreen.kt`):** sostituita l'icona generica del libretto nella barra superiore della schermata di collegamento con la copia esatta del logo Windows.
- **Scope:** pre-release **solo Companion Android** (`versionCode = 22`, stesso certificato di firma della `alpha.7`); Desktop Windows invariato a `v2.3.0-alpha.7`.

## [2.3.0-alpha.7] - 20.12.2026
### Aggiunto (Blocco invio con AI spente + avvio remoto su APK & interruttore build pre-release)
- **Blocco invio messaggi quando AI Attore o AI Regista sono spente (PC Windows & Companion Android):**
  - Backend Rust (`chat_service.rs`, `commands.rs`, `events_hub.rs`, `lan_server.rs`): aggiunto il controllo unificato `ensure_dual_ai_ready` su invio messaggio, prima mossa AI, rigenerazione variante ed evento Lorebook (codici HTTP `409`: `DUAL_AI_NOT_READY`, `ACTOR_NOT_READY`, `DIRECTOR_NOT_READY`; la modalità **Prova simulata** resta sempre utilizzabile);
  - Nuovo endpoint Wi-Fi locale autenticato `POST /api/v2/lan/ai/start` (`actor` / `director` / `both`) con eventi live in tempo reale `ai_status_changed` (Desktop) e SSE `ai_status` (Android) quando un motore parte, diventa pronto o restituisce un errore;
  - **Desktop UI (`index.html`, `app.js`):** finestra di avviso dedicata `#modalAiNotReady` + banner sopra la barra di scrittura che bloccano l'invio conservando il testo digitato e permettono di avviare in 1 clic **Attore**, **Regista** o **Entrambe** (con feedback live e chiusura automatica appena entrambi i motori sono pronti);
  - **Android Companion (`CompanionViewModel.kt`, `ChatScreen.kt`, `LanApiClient.kt`):** rimosso il passaggio silenzioso automatico alla modalità simulata quando l'Attore è spento; ora compare un avviso Material 3 che blocca l'invio conservando il testo, offre **Avvia entrambe / Avvia AI Attore / Avvia AI Regista** sul PC via Wi-Fi locale (anche dentro il cassetto **Regia**) e mostra una notifica appena i motori si avviano e diventano pronti.
- **Interruttore aggiornamenti per build pre-release (`alpha / rc`):**
  - **Desktop (`updater.rs`, `commands.rs`, `app.js`, `tauri-bridge.js`):** aggiunta la casella **«Consenti download build pre-release (alpha / rc)»** persistita in SQLite (`update_include_prereleases`), che ricalcola immediatamente la lista release e **blocca** lato Rust il download di qualsiasi build pre-release quando disattivata;
  - **Android (`SecureTokenStore.kt`, `CompanionViewModel.kt`, `UpdatesDialog.kt`):** preferenza «Includi pre-release (alpha / rc)» ora **persistita** tra i riavvii dell'app e **blocco esplicito** del download se disattivata.
- **Allineamento versioni PC + Android:** entrambe le app avanzate alla pre-release locale **`v2.3.0-alpha.7`** (`versionCode = 21` su Android).

## [2.3.0-alpha.6] - 20.12.2026
### Corretto (Fix risposte vuote su Gemma 4 12B / 26B-A4B e Qwen 3.5: `--jinja`, `--reasoning off` & recovery)
- **Attivati automaticamente `--jinja` e `--reasoning off` per AI Attore e AI Regista (`desktop/src-tauri/src/llama_orchestrator.rs`):**
  - `parse_llama_server_capabilities` ora rileva anche `--jinja` e `--reasoning` (token-boundary esatto: `--reasoning-format` non produce falsi positivi) con `minimal_fallback()` sicuro;
  - `build_llama_args_with_capabilities` passa `--jinja` (necessario al template nativo Gemma 4 `<|turn>` / `<|channel>thought` e al parametro `chat_template_kwargs.enable_thinking = false` su Gemma 4 e Qwen 3.5) e `--reasoning off` quando supportati dal binario `llama-server` installato.
- **Fallback HTTP 400/422 sull'AI Attore (`llama_orchestrator.rs`):** `stream_chat_completion_from_url` ora ritenta automaticamente senza `chat_template_kwargs` se un vecchio binario `llama-server` lo rifiuta.
- **Protezione anti-fumetto vuoto (`prompt_builder.rs`, `chat_service.rs`, `app.js`):**
  - Aggiunta `build_empty_response_retry_prompt` (`max_tokens >= 600`) con **1 tentativo di recupero trasparente** (`empty_retry`) quando la prima risposta risulta vuota senza errori HTTP;
  - Se anche il secondo tentativo resta vuoto, viene emesso un errore esplicito `EMPTY_RESPONSE` in italiano invece di salvare silenziosamente un fumetto vuoto.
- **Scope:** pre-release **solo Desktop Windows** (`AI-Chara-Play.exe`); app Companion Android invariata a `v2.3.0-alpha.2` (`versionCode = 20`).

## [2.3.0-alpha.5] - 20.12.2026
### Aggiunto & Migliorato (Gemma 4 26B-A4B Heretic in catalogo, Scudo Anti-Inglesismi Singoli & Thinking-Off Attore)
- **Nuovo modello scaricabile in catalogo (`model_manager.rs`, `tauri-bridge.js`):** aggiunto **Gemma 4 26B-A4B Heretic — Prosa & Dialoghi MoE Uncensored (`i1-IQ4_XS`, 13,92 GB)** come opzione **AI Attore** da 16 GB VRAM: architettura Mixture-of-Experts (~26B totali, ~4B attivi per token), quantizzazione imatrix per italiano naturale, velocità elevata e zero rifiuti.
- **Scudo Lingua Italiana anti-inglesismi singoli (`prompt_builder.rs`, `chat_service.rs`):**
  - Introdotta `find_intrusive_english_words` per rilevare anche singoli connettivi, avverbi o verbi narrativi inglesi infiltrati in una frase italiana (es. `despite`, `however`, `although`, `suddenly`, `whispered`, ecc.), senza falsi positivi sui prestiti d'uso comune (`cottage`, `blog`, `internet`, `smartphone`) né sui titoli in Title Case;
  - `detect_english_drift` ora scatta immediatamente anche su queste singole parole intruse, e il retry automatico (`build_italian_retry_prompt_with_words`) segnala esattamente i termini da sostituire in italiano naturale;
  - Rafforzati i promemoria di sistema e di recenza in coda al turno utente contro gli inglesismi isolati.
- **Spegnimento ragionamento interno anche per l'AI Attore (`llama_orchestrator.rs`, `prompt_builder.rs`):**
  - Le richieste in streaming verso l'AI Attore ora includono `"chat_template_kwargs": { "enable_thinking": false }` (come già l'AI Regista), evitando che modelli «thinking» (Gemma 4, Qwen 3/3.5) consumino token o mostrino ragionamenti interni;
  - `strip_think_tags` (esteso anche ai blocchi `<|channel>thought...<channel|>` di Gemma 4) viene applicato anche da `clean_actor_output`.
- **Scope:** pre-release **solo Desktop Windows** (`AI-Chara-Play.exe`); app Companion Android invariata a `v2.3.0-alpha.2` (`versionCode = 20`).

## [2.3.0-alpha.4] - 20.12.2026
### Corretto (`--load-mode none` per build moderne di `llama-server` + verifica visiva in UI)
- **Fix disattivazione `mmap` su `ggml-org/llama.cpp` recente (`desktop/src-tauri/src/llama_orchestrator.rs`):** nelle build recenti di `llama-server`, il vecchio flag `--no-mmap` è stato rimosso e sostituito da **`--load-mode none`** (`-lm none`). Nella `alpha.3` il rilevamento automatico cercava solo `--no-mmap`, quindi disattivava silenziosamente il flag lasciando `mmap` attivo su Windows (`28,4 GB / 92%`).
  - `parse_llama_server_capabilities` e `build_llama_args_with_capabilities` ora rilevano e usano **`--load-mode none`** sulle build moderne, mantenendo **`--no-mmap`** come fallback automatico per build meno recenti;
  - `probe_llama_server_capabilities`: timeout esteso a **`15s`** e fallback sicuro (nessun flag opzionale indovinato) in caso di errore o timeout, evitando il parsing di output `--help` troncati;
  - Mostrata nella colonna destra (sotto Attore e Regista quando pronti) la modalità RAM realmente attiva (`RAM ottimizzata (load-mode none)` / `RAM ottimizzata (no-mmap)` / `RAM standard (mmap)`).
- **Scope:** pre-release **solo Desktop Windows** (`AI-Chara-Play.exe`); app Companion Android invariata a `v2.3.0-alpha.2` (`versionCode = 20`).

## [2.3.0-alpha.3] - 20.12.2026
### Corretto / Ottimizzato (Riduzione drastica utilizzo RAM su Windows per AI Attore e AI Regista)
- **Ottimizzazione avvio `llama-server.exe` (`desktop/src-tauri/src/llama_orchestrator.rs`):** sulla base della diagnosi reale su Windows 11 (32 GB RAM + RTX 4070 Ti Super: `27,7 GB / 90%` in uso e `36,6 GB` vincolata a riposo con entrambi i motori attivi, di cui `12,0 GB` trattenuti dall'Attore e `7,9 GB` dalla Regista a causa di `mmap` e cache default), introdotti:
  - **`--no-mmap`** su Attore e Regista per evitare che Windows trattenga in RAM «In uso» i file `.gguf` mappati (`+11,5 GB` sull'Attore in VRAM e `+4,6 GB` extra sulla Regista);
  - **`--parallel 1`** su entrambi i ruoli (utente singolo: full context garantito e zero slot extra sprecati);
  - **`--cache-ram 512`** sull'Attore e **`--cache-ram 0`** sulla Regista (al posto del default `8192 MiB` per ciascun processo);
  - **`--ctx-checkpoints 4`** sull'Attore e **`--ctx-checkpoints 2`** sulla Regista (al posto del default `32`, critico sui modelli ibridi **Qwen 3.5**);
  - **Rilevamento automatico compatibilità flag (`probe_llama_server_capabilities`):** interroga `llama-server --help` con timeout `5s` e lettura pipe limitata anti-deadlock prima dell'avvio, così eventuali binari meno recenti in `runtime/` non falliscono per argomenti sconosciuti;
  - **Timeout avvio Attore `90s`** (al posto di `45s`) per assorbire il caricamento sequenziale `--no-mmap` di modelli da ~13 GB anche su SSD SATA (Regista invariata a `45s`).
- **Scope:** pre-release **solo Desktop Windows** (`AI-Chara-Play.exe`); app Companion Android invariata a `v2.3.0-alpha.2` (`versionCode = 20`).

## [2.3.0-alpha.2] - 20.12.2026
### Aggiunto (Aggiornamento diretto da GitHub Releases sull'app Android 15+)
- **Aggiornamenti integrati da GitHub su Android (`updater/GitHubUpdatePolicy.kt`, `GitHubUpdaterClient.kt`, `ApkInstallerHelper.kt`, `ui/updates/UpdatesDialog.kt`):**
  - Nuovo pulsante **Aggiornamenti** (con pallino di notifica) nella barra superiore sia della schermata **Collegamento / PC già abbinato** (funziona anche a PC spento) sia dell'**Archivio Storie**;
  - Client HTTPS dedicato e completamente separato da `LanApiClient` (la chat con il PC resta blindata sulla sola rete Wi-Fi locale RFC 1918 / ULA): contatta GitHub solo su azione esplicita dell'utente e valida manualmente **ogni singolo redirect** contro la allowlist HTTPS ufficiale (`api.github.com`, `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`, `github-releases.githubusercontent.com`), rafforzata anche in `network_security_config.xml`;
  - Confronto **SemVer** completo (incluse pre-release `alpha`/`rc` con interruttore dedicato), download streaming con progresso (`%`, MB, velocità, ETA) e annullamento, **verifica obbligatoria `SHA-256`** (file `.sha256` e/o `digest` GitHub, con eliminazione immediata del file in caso di mancata corrispondenza);
  - Validazione `packageName` tramite `PackageManager`, condivisione protetta con `FileProvider` (`cache-path: updates/`), e gestione guidata del permesso Android 15 *«Installa app sconosciute»* (`REQUEST_INSTALL_PACKAGES`) con aggiornamento automatico dello stato al rientro nell'app.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.3.0-alpha.2`** (`versionCode = 20` su Android).

## [2.3.0-alpha.1] - 20.12.2026
### Aggiunto (Scudo Lingua Italiana, Anti-Prefisso Nome, Auto-Lorebook & Rigenera Memoria)
- **Scudo Lingua Italiana multilivello (`prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):** contrasta la deriva verso l'inglese nelle storie molto lunghe (130+ turni con Cydonia 24B v4.3 + Qwen 3.5 9B):
  - **Ancora invisibile di recenza** in coda all'ultimo turno utente (rispettando la stretta alternanza Mistral/Cydonia) e vincolo esplicito di lingua nel blocco finale di sistema;
  - **Stretta alternanza `user`/`assistant`** quando la finestra scorrevole tronca i turni vecchi e stima prudente dei token italiani (`2,8` caratteri/token) per non sforare `--ctx-size 8192`;
  - **Calibrazione penalità anti-ripetizione** (`repeat_last_n: 384`, `presence_penalty: 0.08–0.14`, `frequency_penalty: 0.04–0.07`, `repeat_penalty: 1.04–1.05`) per evitare di spingere i modelli locali fuori dall'italiano;
  - **Rilevatore deterministico `O(N)` di deriva inglese (`detect_english_drift`)** applicato sia all'AI Regista (scarta aggiornamenti Memoria, briefing pre-turno e voci Lorebook in inglese impedendo il contagio) sia all'AI Attore (esegue automaticamente 1 retry trasparente con vincolo italiano rinforzato se la bozza scivola in inglese).
- **Stop al nome personaggio all'inizio di ogni messaggio (`prompt_builder.rs`):**
  - Omesso il prefisso `[Nome]: ` anche sui messaggi utente nelle storie a personaggio singolo per non indurre l'AI a imitare il formato da copione;
  - Estesa la pulizia live streaming e salvataggio (`SpeakerPrefixStreamFilter` / `strip_leading_speaker_prefix`) a varianti come `*Nome:*`, `_Nome:_`, `(Nome):`, `«Nome»:`, `Nome —`, `Nome -` e nome isolato sulla prima riga (`Nome\n...`);
  - Aggiunta regola narrativa di terza persona italiana naturale con soggetto sottinteso e variazione degli attacchi.
- **Auto-salvataggio frequente nel Lorebook basato su archetipi e cliché di genere (`db.rs`, `prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):**
  - Nuova impostazione per storia `auto_lore_archive` (attiva di default, con interruttore dedicato su PC e Android);
  - Nello stesso passaggio post-turno della Regista (zero latenza extra), ogni 2 turni AI la Regista archivia automaticamente nel Lorebook gli elementi duraturi emersi (oggetti chiave / Pistola di Čechov, segreti, patti, luoghi, svolte) calibrati su tutti gli 8 stili letterari, con deduplicazione intelligente, esclusione `((...))`/barriere e controllo lingua italiana.
- **Pulsante «↻ Rigenera Memoria» su PC e Android (`commands.rs`, `lan_server.rs`, `simulator.rs`, `app.js`, `ChatScreen.kt`, `CompanionViewModel.kt`):**
  - Nuovo comando Tauri `regenerate_director_memory` + endpoint LAN protetto `POST /api/v2/lan/stories/:id/memory/regenerate` + supporto *Prova simulata*;
  - Ricostruisce da zero Riassunto e Stato Fisico di Scena in italiano pulito a partire dagli ultimi 14 scambi visibili, dallo Scenario e dai punti fermi del Lorebook (scartando vecchi appunti eventualmente sporcati e preservando il lucchetto `Blocca memoria` previa conferma).
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.3.0-alpha.1`** (`versionCode = 19` su Android).

## [2.2.0] - 16.12.2026
### Release ufficiale stabile (PC Windows + Companion Android 15+)
Promuove a versione stabile il lavoro delle pre-release `2.2.0-alpha.1` → `2.2.0-alpha.7`, con un solo cambiamento rispetto alla `alpha.7`: la pulizia del catalogo dei modelli.
- **Aspetto da immagini:** pulsante `✨ Compila da immagini` nelle schede Personaggi AI e Profili Utente, con AI Vision locale.
- **Apertura scena fedele alla Premessa** dello Scenario, con AI Regista attiva anche al primo turno.
- **Smartphone:** abbinamento che resta memorizzato e avvio opzionale del collegamento Wi-Fi insieme al PC.
- **Lorebook:** eventi narrativi con i classici cliché (anche a comando con `⚡`) e «Salva nel Lorebook» da un messaggio.
- **Nuovo stile letterario «Erotico»** (l'esplicitezza resta regolata solo da Esplicito ON/OFF).
- **Gestore Modelli rinnovato:** il catalogo ha ora 5 modelli: **Cydonia 24B v4.3** e **Gemma 4 12B Heretic** (AI Attore), **Qwen 3.5 9B** e **4B** (AI Regista), **Qwen 3 VL 8B** (immagini).
- **Rimossi dal catalogo i 7 modelli superati:** NemoMix Unleashed 12B, Cydonia 24B v4.1, Gemma 3 12B, Qwen 2.5 7B e 3B, Dolphin 3.0 3B, Qwen 2.5 VL 7B. Chi li ha già scaricati **non perde nulla**: restano installati, utilizzabili ed eliminabili, con l'etichetta «Importato dal PC».
- **Nota:** Cydonia v4.3, Gemma 4 12B e i due Qwen 3.5 non sono ancora stati provati con un motore reale.
- **Android:** `versionCode = 18`.

## [2.2.0-alpha.7] - 15.12.2026
### Aggiunto (Nuovi modelli AI nel catalogo del Gestore Modelli)
- **Quattro nuovi modelli scaricabili (`model_manager.rs`, ponte `tauri-bridge.js`):** il catalogo passa da 8 a 12 modelli. I modelli precedenti restano disponibili e invariati; i nuovi non hanno l'etichetta «Consigliato» finché non vengono provati in italiano.
  - **AI Attore (VRAM):** **Cydonia 24B v4.3** (`IQ4_XS`, 12,76 GB, versione più recente della v4.1) e **Gemma 4 12B Heretic** (`Q5_K_M`, 8,55 GB, senza rifiuti).
  - **AI Regista (RAM/CPU):** **Qwen 3.5 9B Abliterated** (`Q4_K_M`, 5,63 GB) e **Qwen 3.5 4B Abliterated** (`Q4_K_M`, 2,71 GB), successori dei Qwen 2.5.
  - Link di download verificati su Hugging Face (accesso libero, nessun login). Il motore `llama-server` si scarica già sempre nell'ultima versione ufficiale, quindi riconosce le architetture nuove.
### Modificato
- **AI Regista senza ragionamento interno (`llama_orchestrator.rs`):** le richieste del Regista ora includono `chat_template_kwargs.enable_thinking = false`, così i modelli «thinking» (come Qwen 3.5) non consumano i token e il tempo massimo in pensieri invisibili. Eventuali blocchi `<think>…</think>` rimasti nella risposta vengono comunque rimossi prima di cercare il JSON di memoria e Lorebook. Per i modelli senza ragionamento nulla cambia.
- **Test:** il catalogo è verificato a 12 modelli (ruoli, id e nomi file senza duplicati, link validi); nuovo test sul Regista con risposta «thinking».
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.2.0-alpha.7`** (`versionCode = 17` su Android).

## [2.2.0-alpha.6] - 15.12.2026
### Aggiunto (Stile letterario «Erotico» e Lorebook calibrato sul genere)
- **Nuovo stile letterario `erotico` (`db.rs`, `prompt_builder.rs`, `exporters.rs`, `simulator.rs`):** ottava opzione accanto a Classico, Gotico, Noir, Fantasy Epico, Intimista, Contemporaneo e Personalizzato.
  - Istruzione per l'AI Attore: tensione sensuale e desiderio che crescono per gradi, attenzione a pelle, respiro, sguardi, profumi e ritmo dei corpi, prosa italiana curata e mai volgare senza ragione.
  - Lo stile **non attiva da solo** la Modalità Esplicita: il livello di esplicitezza resta regolato soltanto dall'interruttore **Esplicito ON/OFF** (a Modalità Esplicita spenta l'AI evita le scene sessualmente esplicite); il consenso tra adulti e la coerenza psicologica restano sempre richiesti.
- **Lorebook calibrato sul genere (`prompt_builder.rs`, `chat_service.rs`, `simulator.rs`):** il repertorio dei classici cliché usato dall'AI Regista per gli eventi dal Lorebook ha una nuova *Declinazione Erotica* (vicinanza forzata come blackout o temporale, interruzioni nel momento più teso, oggetti/profumi/luoghi del Lorebook che risvegliano un desiderio o un ricordo intimo, confessioni sfiorate, gelosie e rivalità, gesti e sguardi che accorciano la distanza). Anche l'evento di ripiego e quello della *Prova simulata* seguono lo stile.
- **Interfaccia allineata PC & Companion Android:** «Erotico» compare nei selettori di stile di PC (`desktop/ui/js/app.js`, ponte `tauri-bridge.js`) e Android (`LanApiModels.kt`, menu stile del Cassetto Regia). Le storie e i file importati o esportati con stile `erotico` sono riconosciuti.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.2.0-alpha.6`** (`versionCode = 16` su Android).

## [2.2.0-alpha.5] - 15.12.2026
### Aggiunto (Salva nel Lorebook da un messaggio — AI Regista Archivista)
- **Trasforma un fumetto in una voce del Lorebook (`prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):**
  - L'AI Regista (CPU/RAM) legge il fumetto scelto (dell'utente o dell'AI) insieme ai due turni precedenti e allo Scenario, e ne ricava una nuova voce Lorebook abilitata con **titolo**, **parole chiave** e **descrizione** in italiano, evitando i titoli già presenti.
  - I **pensieri privati `((...))`** dei turni utente non vengono mai salvati; un messaggio composto solo da pensieri privati o vuoto viene rifiutato con un avviso chiaro.
  - Se l'AI Regista restituisce un JSON troncato o non valido, viene comunque salvata una voce di ripiego pulita ricavata dal testo visibile (mai dati grezzi o nascosti).
  - Supporto completo in *Prova simulata* (voce di prova creata senza AI).
- **Nuovo comando IPC `extract_lorebook_event_from_message` ed endpoint LAN `POST /api/v2/lan/stories/{id}/messages/{msg_id}/lorebook`** (protetto da Bearer token; `409` se la Regista non è pronta), con stato live `director_status: lore_extracting` nella barra Regia.
- **Interfaccia allineata PC & Companion Android (`desktop/ui/`, `android/`):**
  - PC: nuovo pulsante **`📜 Al Lorebook`** sotto ogni fumetto, con indicazione «Salvataggio nel Lorebook…» durante il lavoro e avviso finale con il titolo della nuova voce (modificabile in *Memoria & Lore*).
  - Android: nuova voce **«Salva nel Lorebook»** nel menu `⋮` di ogni fumetto.
### Risolto
- Rimosso un blocco di codice duplicato tre volte in `prompt_builder.rs` che impediva la compilazione del programma.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.2.0-alpha.5`** (`versionCode = 15` su Android).

## [2.2.0-alpha.4] - 14.12.2026
### Aggiunto (Eventi Narrativi dal Lorebook — AI Regista & Classici Cliché)
- **Regia Eventi dal Lorebook con Classici Cliché Narrativi (`prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`, `db.rs`):**
  - L'AI Regista (CPU/RAM) riceve tutte le voci abilitate del Lorebook (ruotandole per evitare ripetizioni e sanitizzandole come dati narrativi anti-injection) insieme a un repertorio dei classici cliché della narrazione (*Pistola di Čechov*, *interruzione sul momento più teso*, *segreto che affiora / indizio involontario*, *imprevisto ambientale*, *arrivo inatteso / messaggio misterioso*, *malinteso / dilemma*) declinato automaticamente sullo **Stile Letterario** della storia (`gotico`, `noir`, `fantasy_epico`, `intimista`, `classico`, `contemporaneo`, `personalizzato`).
  - Integrazione a zero chiamate CPU extra nel JSON del Regista Pre-Turno (con prompt dedicato snello quando *Coerenza Massima* è spenta), validazione rigorosa degli ID solo contro voci Lorebook realmente abilitate, rispetto del Muro della Percezione (barriere visive) e dei pensieri privati `((...))`.
  - L'evento viene passato dietro le quinte all'AI Attore (forzando anche la relativa voce Lorebook nel contesto del turno) affinché lo intrecci naturalmente nella scena senza termini tecnici e senza mai impersonare l'utente.
- **Impostazioni per storia & lancio manuale immediato (`db.rs`, `commands.rs`, `lan_server.rs`, `simulator.rs`):**
  - Nuove impostazioni persistenti in `StorySettings`: `lore_events_enabled` (ON di default) e `lore_events_frequency` (`low` Raro · `medium` Equilibrato · `high` Vivace) con cooldown automatico per turni e riallineamento su `rewind_story`.
  - Nuovo comando IPC `trigger_lore_event` ed endpoint LAN `POST /api/v2/lan/stories/{id}/lore-event` (protetto da Bearer token) per forzare subito un evento dal Lorebook, con supporto anche in *Prova simulata*.
- **Interfaccia allineata PC & Companion Android (`desktop/ui/`, `android/`):**
  - Nuovi controlli in *Pannello Regia* (PC) e *Cassetto Regia* (Android): interruttore **Eventi dal Lorebook (Cliché Narrativi)**, selettore ritmo (**Raro / Equilibrato / Vivace**) e pulsante **`⚡ Lancia evento ora`** (anche come tasto rapido **`⚡ Evento`** nella barra del compositore su PC e Android).
  - Avviso discreto live nella barra Regia (`✦ Evento Lorebook: Titolo · Cliché`) quando un evento scatta dietro le quinte.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.2.0-alpha.4`** (`versionCode = 14` su Android).

## [2.2.0-alpha.3] - 14.12.2026
### Risolto & Aggiunto (Abbinamento Persistente Smartphone PC ↔ Android & Auto-Avvio Wi-Fi)
- **Persistenza sicura degli smartphone abbinati sul PC (`db.rs`, `lan_auth.rs`, `lan_server.rs`):**
  - Introdotta la tabella SQLite `lan_paired_devices` in `data/ai_chara_play.db` che conserva esclusivamente **salt e impronta crittografica SHA-256** del token di sessione (mai token o PIN in chiaro, confronto a tempo costante `subtle::ConstantTimeEq`, limite di sicurezza a `32` dispositivi).
  - Rimossa la scadenza automatica a 12 ore (`SESSION_TTL_SECONDS = 0`): uno smartphone abbinato rimane ricordato tra un riavvio e l'altro del PC finché non viene rimosso esplicitamente con **Disconnetti** dal PC o **Scollega** dall'app Android.
  - Spegnere il collegamento Wi-Fi o chiudere `AI-Chara-Play.exe` (`stop_sync`) mette in pausa il server inviando il nuovo evento SSE non distruttivo `server_paused` invece di revocare i dispositivi salvati.
  - Rigenerare o personalizzare il PIN aggiorna il codice solo per eventuali nuovi abbinamenti senza scollegare gli smartphone già salvati.
- **Avvio automatico opzionale del collegamento Wi-Fi all'apertura del PC (`lan_server.rs`, `commands.rs`, `lib.rs`, `desktop/ui/`):**
  - Aggiunto il comando IPC `set_lan_auto_start` e l'interruttore **«Avvia collegamento Wi-Fi all'apertura del PC»** nella finestra *Collega Smartphone* (spento di default; quando attivato riavvia il server Wi-Fi locale all'apertura di `AI-Chara-Play.exe`, sempre confinato alla rete privata RFC 1918/ULA).
- **Riconnessione automatica & 1-tap sull'App Companion Android (`LanApiClient.kt`, `CompanionViewModel.kt`, `PairingScreen.kt`, `MainActivity.kt`):**
  - L'app Android non cancella più il collegamento salvato quando il PC è spento, irraggiungibile (`CONNECTION_ERROR`), in pausa (`server_paused`) o con il Wi-Fi locale spento (`403 LAN_DISABLED`); cancella la sessione solo su revoca/rimozione esplicita (`401` / `session_revoked`) o su tocco di **Dimentica PC** / **Scollega**.
  - Aggiunto il riquadro **«PC già abbinato»** nella schermata iniziale con pulsante **«Riconnetti subito»**, **«Dimentica PC»** e tentativo automatico al rientro nell'app (`onAppResumed`).
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla pre-release **`v2.2.0-alpha.3`** (`versionCode = 13` su Android).

## [2.2.0-alpha.2] - 14.12.2026
### Risolto & Migliorato (Apertura Scena Fedele alla Premessa & Regista Pre-Turno al Turno 1)
- **Priorità assoluta allo Scenario rispetto allo Spunto iniziale del personaggio (`prompt_builder.rs`):**
  - Quando una storia usa uno Scenario valorizzato (*Luogo*, *Atmosfera* o *Premessa iniziale*), lo *Spunto iniziale* generico della scheda personaggio (es. legato a un luogo differente) non viene più iniettato in apertura, eliminando contaminazioni tra ambientazioni e ruoli.
  - Deduplicazione automatica di *Atmosfera* quando coincide con la *Premessa iniziale*, sanitizzazione dei campi Scenario (anti-injection su newline/caratteri di controllo/`«`/`»` con troncamento preventivo) ed etichetta modulata (*Premessa iniziale VINCOLANTE* al turno 1 → *Premessa di partenza* dai turni 2+).
  - Omissione automatica al turno 1 della sezione Memoria non bloccata dall'utente (`!locked_by_user`), evitando di duplicare la Premessa come *Eventi osservabili finora* o di trascinare appunti di un primo messaggio scartato durante la rigenerazione.
- **Regole esplicite di aderenza cronologica, spaziale e fisica in apertura (`prompt_builder.rs`):**
  - Rafforzati sia il vincolo finale del `system_prompt` sia la direttiva di avvio scena per impedire salti temporali, inversioni di ruolo (chi arriva/chiede vs chi vive nel luogo), abbigliamento/meteo estranei e sguardi attraverso barriere chiuse (es. porta d'ingresso ancora chiusa).
- **AI Regista Pre-Turno attiva anche sul Turno 1 + contesto Scenario persistente (`chat_service.rs`, `prompt_builder.rs`, `llama_orchestrator.rs`, `db.rs`):**
  - Quando il Regista e *Coerenza Massima* sono attivi e lo Scenario ha contesto (o la memoria è bloccata con note personalizzate), l'AI Regista analizza la Premessa prima del primo messaggio AI (e su rigenerazione del turno 1) fissando posizione di partenza, eventuale barriera iniziale chiusa, stato fisico coerente e vincoli di apertura.
  - Passato il contesto dello Scenario (con cap sicuri dentro i 4096 token CPU) anche ai turni successivi del Regista pre-turno e all'aggiornamento memoria post-turno (`run_director_memory_update`).
  - Hardening concorrenza e cancellazione: acquisizione atomica del lock di generazione prima della scrittura SQLite in `start_story_with_ai_shared` (elimina race TOCTOU) e rimozione sicura del placeholder vuoto (`delete_empty_message_if_present`) se l'utente annulla durante la verifica pre-turno al turno 1.

## [2.2.0-alpha.1] - 14.12.2026
### Aggiunto (Compilazione Aspetto da Immagini con AI Vision Locale in VRAM)
- **Catalogo & Gestore Modelli con supporto `mmproj` (`db.rs`, `migration.rs`, `model_manager.rs`, `runtime_manager.rs`, `desktop/ui/`):**
  - Introdotto il nuovo ruolo modello **`vision`** (`Analisi Immagini (Vision)`) con migrazione automatica sicura della colonna `installed_models.mmproj_path` anche sui database `v2.0`/`v2.1` esistenti.
  - Aggiunti in catalogo **Qwen 3 VL 8B Abliterated (`Q4_K_M` + `mmproj-Q8_0`)** e **Qwen 2.5 VL 7B Abliterated (`Q4_K_M` + `mmproj-Q8_0`)** con download combinato 1-click di modello e modulo visivo, filtraggio `mmproj` nella scansione `models/`, pulizia completa su eliminazione e importazione locale con rilevamento automatico o scelta manuale del file `mmproj`.
- **Orchestratore Vision in VRAM su richiesta (`llama_orchestrator.rs`, `commands.rs`, `lib.rs`):**
  - Esecuzione temporanea di `llama-server.exe` CUDA con `--mmproj` e `--jinja` su `127.0.0.1:8773` (solo durante l'analisi, liberando subito la scheda video al termine).
  - Gestione automatica anti-OOM su RTX 5070 Ti (16 GB VRAM): se l'AI Attore è attiva, viene messa temporaneamente in pausa prima dell'analisi e riavviata automaticamente al termine o su annullamento (`VisionProcessGuard` RAII + `cancel_vision_extraction`).
  - Validazione rigorosa lato Rust di `1..=4` immagini (`PNG`/`JPEG`/`WEBP`) tramite controllo MIME, decodifica base64 stretta, magic bytes e limiti di dimensione (`4 MB` per immagine, `12 MB` totali), senza salvare le immagini nel database.
- **Pulsante `✨ Compila da immagini` nelle schede (`desktop/ui/`):**
  - Integrato nelle finestre **Personaggi AI** (*Aspetto fisico*) e **Profili Utente** (*Aspetto*) con trascinamento/selezione fino a 4 immagini, ridimensionamento automatico lato client (`max 1024px` JPEG), anteprima miniature, opzione di sostituzione/accodamento testo e stato live in italiano.

## [2.1.0] - 14.12.2026
### Release Stabile Ufficiale (PC Windows Portatile + Companion Android 15+)
Promozione ufficiale a release stabile (`Latest`) del ciclo `v2.1.0-alpha.1` → `v2.1.0-rc.10` con tutte le funzionalità della Fase 5 e i miglioramenti narrativi e UX consolidati:
- **Server Wi-Fi LAN `axum` + App Companion Android 15+ (`android/`):** collegamento in locale tramite QR Code + PIN a 6 cifre (spento di default, confinato alle reti private RFC 1918/ULA, `Porta Automatica` / `Porta Manuale`, streaming SSE live, stile *Salotto Letterario*, fotocamera offline, Keystore AES-256-GCM e Cassetto Regia).
- **Regista Semantico 7B, Scheda di Scena Strutturata & Filtro Sensoriale (`model_manager.rs`, `prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):**
  - Nuovo modello **Qwen 2.5 7B Abliterated — Regista Semantico (`Q4_K_M`)** 100% RAM/CPU in catalogo + **Regia Pre-Turno «Coerenza Massima»** attivabile su PC e Android.
  - **Muro della Percezione** + **Filtro Sensoriale Anti-Metagaming** dietro barriere visive chiuse, difesa anti-leak anche su JSON troncato, timeout estesi (`25s`/`55s`), freno anti-ripetizione a finestra lunga (`repeat_last_n: 512` + `presence/frequency_penalty`), coerenza genere grammaticale italiano e normalizzazione virgolette `«...»` `O(N)`.
- **Pensieri Privati `((...))` nascosti all'AI su PC e Android:** filtro lineare `O(N)` prima dell'invio ad Attore, Regista, Lorebook e simulatore.
- **UX Desktop & Updater:** auto-scroll reattivo all'invio/streaming (con rilevamento dello scroll manuale verso l'alto), posizione stabile su Modifica/Attivazione AI, copia formattata dai fumetti (`*...*`, `«...»`, `((...))`), rimozione prefissi `[Nome]:` / asterischi spaiati e aggiornamento integrato offline `.zip` e online GitHub Releases con verifica SHA-256.
- **Allineamento versioni PC + Android:** rilasciate entrambe le piattaforme alla versione stabile **`v2.1.0`** (`versionCode = 12` su Android).

## [2.1.0-rc.10] - 14.12.2026
### Risolto (UX Desktop PC — Ripristino Auto-Scroll Chat su Invio & Streaming)
- **Corretto il blocco dello scroll automatico all'invio di un messaggio (`desktop/ui/js/app.js`):**
  - Risolta la race condition introdotta in `rc.8` tra `scroll-behavior: smooth` (`layout.css`) e i ridisegni sincroni di `renderCenterStage()` su `handleSendMessage`, `stories_changed`, `message_start`, `director_status` e `message_done`, che azzeravano l'animazione verso il basso lasciando la chat immobile.
  - Introdotti `scrollNarrativeToBottomImmediate()` (scorrimento sincrono con bypass temporaneo di `scroll-behavior: smooth`), `pendingScrollToBottom` e `autoFollowBottom` con rilevamento dello scroll manuale verso l'alto (`narrativeScroll` listener) per seguire ogni token della risposta finché l'utente non risale a rileggere messaggi precedenti.
  - Preservata integralmente la stabilità di scroll su **✎ Modifica**, **Annulla**, **Salva modifica**, cambio variante e attivazione/arresto AI dalla colonna destra.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.10`** (`versionCode = 11` su Android).

## [2.1.0-rc.9] - 14.12.2026
### Migliorato & Aggiunto (Regista Semantico 7B, Scheda di Scena Strutturata & Filtro Sensoriale)
- **Nuovo modello Regista Semantico 7B in catalogo (`model_manager.rs`):**
  - Aggiunto **Qwen 2.5 7B Abliterated — Regista Semantico (`Q4_K_M`, 4,36 GiB / ~5,4 GB RAM)** come modello Regista consigliato per PC con 32 GB RAM (100% CPU/RAM, zero impatto sui 16 GB VRAM dell'AI Attore), mantenendo i modelli leggeri da 3B disponibili nel catalogo.
- **Scheda Semantica Strutturata + Filtro Sensoriale Anti-Metagaming (`prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):**
  - Evoluta la **Regia Pre-Turno («Coerenza Massima»)** con analisi JSON strutturata (`response_format: json_object` con fallback automatico per `llama-server` legacy) che traccia posizioni esatte (stanza/punto), stato fisico, genere grammaticale e **barriere visive attive** (es. tenda della doccia chiusa, porta chiusa, stanze diverse).
  - Quando una barriera visiva è attiva, il **Filtro Sensoriale** consegna all'AI Attore *solo* la versione percepibile dell'ultimo turno utente (dialoghi parlati ad alta voce e suoni reali), tenendo nascosti i dettagli visivi dietro la barriera (senza mai modificare la chat salvata dell'utente) ed eliminando allucinazioni di suoni inesistenti usati per sbirciare.
  - Il segmento `Nascosto (non visto dall'AI)` nello Stato Fisico di Scena del Regista (`director_notes`) resta conservato per la continuità del Regista ma viene filtrato automaticamente (`strip_hidden_director_notes`) prima dell'iniezione nell'AI Attore.
- **Affidabilità Regista su CPU (`llama_orchestrator.rs`):**
  - Aumentato il timeout del controllo pre-turno da `8s` a `25s` (`max_tokens: 460`) e del post-turno da `40s` a `55s` (`max_tokens: 520`), aggiungendo attesa breve (fino a `4s`, sempre interrompibile con *Interrompi*) se il post-turno precedente sta terminando invece di saltare silenziosamente a 0 ms.
- **Snellimento prompt Attore & normalizzazione virgolette italiane (`prompt_builder.rs`):**
  - Snelliti i blocchi ripetitivi del prompt di sistema dell'AI Attore, rafforzato il formato `*azione*` / `«dialogo»` e aggiunta la normalizzazione automatica lineare `O(N)` `normalize_italian_dialogue_quotes` (`"..."` / `“...”` → `«...»`) in `clean_actor_output`.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.9`** (`versionCode = 10` su Android).

## [2.1.0-rc.8] - 14.12.2026
### Risolto (UX Desktop PC — Scroll Stabile & Copia Formattata dai Fumetti)
- **Eliminato il ritorno al primo messaggio della chat su Modifica e attivazione AI (`desktop/ui/js/app.js`):**
  - `renderCenterStage()` ora preserva `narrativeScroll.scrollTop` e l'ancoraggio esatto del messaggio in modifica (`data-msg-id`) quando si resta sulla stessa storia (usando `focus({ preventScroll: true })` sulla textarea di modifica), così cliccando **✎ Modifica**, **Annulla**, **Salva modifica**, cambiando variante o attivando/arrestando le due AI dalla colonna destra la chat resta esattamente dov'è.
  - `renderRightPanel()` preserva ora anche lo scroll della colonna di destra (`#rightPanelContent`) finché si resta nello stesso tab (*Regia & Paletti* o *Memoria & Lore*), evitando salti in cima quando si clicca **▶ Avvia Attore** o **▶ Avvia Regista**.
- **Copia e incolla dal fumetto con formattazione completa per Utente e AI (`desktop/ui/js/app.js`):**
  - `renderNarrativeTokens` conserva i delimitatori originali (`data-raw-text`, `data-open`/`data-close`) sugli span `.narrative-action` (`*...*`) e `.narrative-thought` (`((...))`), e un handler `copy` dedicato su `#narrativeContainer` ricostruisce la formattazione esatta (`*azioni*`, `«dialoghi»`, `((pensieri))` e a capo) negli appunti sia su selezione intera del fumetto sia su selezioni parziali o multi-messaggio, escludendo i pulsanti di controllo del footer.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.8`** (`versionCode = 9` su Android).

## [2.1.0-rc.7] - 13.12.2026
### Migliorato & Aggiunto (Regia Pre-Turno «Coerenza Massima», Anti-Ripetizione a Finestra Lunga & Coerenza Genere)
- **Regia Pre-Turno «Coerenza Massima» attivabile/disattivabile (`db.rs`, `prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`, `desktop/ui/`, `android/`):**
  - Prima che l'AI Attore risponda (o rigeneri una variante), se **Coerenza Massima** è attiva (default ON) e l'AI Regista (RAM/CPU) è pronta e libera, esegue un briefing lampo di continuità (~1–2s, timeout 8s, cancellabile all'istante con *Interrompi* e fallback trasparente a 0 ms se il Regista è impegnato) producendo 4 punti schematici vincolanti: `POSIZIONI`, `STATO FISICO`, `GENERE GRAMMATICALE` e `VINCOLI TURNO` (sempre filtrati dai pensieri privati `((...))`).
  - Aggiunto lo switch **Coerenza Massima (Regia Pre-Turno)** nel pannello Regia di Desktop Windows e Companion Android (`StorySettings.pre_turn_director`, 100% retrocompatibile) con stato live `"Regista (RAM): verifica coerenza scena…"`.
- **Freno anti-ripetizione a finestra lunga (`prompt_builder.rs`, `llama_orchestrator.rs`):**
  - Estesa la memoria anti-ripetizione di `llama-server` con `repeat_last_n: 512`, `presence_penalty` (`0.20–0.28`) e `frequency_penalty` (`0.10–0.16`) insieme a una direttiva di variazione lessicale, riducendo drasticamente il riciclo di cliché e descrizioni identiche tra turni consecutivi.
- **Anti-impersonazione indiretta & Coerenza del genere grammaticale italiano (`prompt_builder.rs`):**
  - Introdotto il divieto esplicito di attribuire indirettamente all'utente micro-movimenti o gesti mai descritti nell'ultimo turno, e rafforzato il vincolo di coerenza rigorosa del genere grammaticale italiano (aggettivi, participi e pronomi).
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.7`** (`versionCode = 8` su Android).

## [2.1.0-rc.6] - 13.12.2026
### Migliorato & Aggiunto (Coerenza Narrativa Forte, Muro della Percezione, Stato di Scena & Pensieri Privati `((...))`)
- **Muro della Percezione (anti-metagaming) & Coerenza Fisica/Causale (`prompt_builder.rs`, `llama_orchestrator.rs`, `chat_service.rs`):**
  - Introdotte istruzioni esplicite (con doppia ancora in apertura e chiusura del prompt, neutre rispetto al genere letterario) per impedire al personaggio AI di "leggere la mente" dell'utente o reagire a segreti, pensieri non detti o eventi fuori vista, e per rispettare rigorosamente posizione, accessi/porte, abbigliamento, oggetti e ordine logico delle azioni.
  - Evoluta l'**AI Regista** (RAM/CPU, es. Qwen 2.5 3B) affinché aggiorni i **soli fatti osservabili** (`summary`) e mantenga in `director_notes` una scheda sintetica dello **Stato Fisico di Scena** (`Luoghi | Porte/Oggetti | Abbigliamento | Azioni in corso/imminenti | Limiti percezione`), alzando il budget di risposta a `440` token, abbassando la temperatura a `0.18` e portando il timeout in background a `40s`.
  - Aggiunti `min_p` (`0.05–0.08`) e `repeat_penalty` (`1.05–1.06`) e ricalibrati `temperature`/`top_p` sui tre preset di creatività per massimizzare la coerenza logica sui modelli locali (in particolare Cydonia 24B v4.1 e NemoMix 12B) preservando una prosa italiana naturale e ricca.
  - Aggiunta la pulizia automatica `clean_orphan_asterisks` / `clean_actor_output` per rimuovere singoli asterischi spaiati a fine o inizio paragrafo (es. `per il momento.*`) preservando blocchi `*azione*` multilinea validi e grassetti `**testo**`, applicata anche alla cronologia.
- **Pensieri Privati `((...))` nascosti all'AI su PC e Android (`prompt_builder.rs`, `simulator.rs`, `desktop/ui/`, `android/`):**
  - Aggiunto il terzo pulsante rapido **`((Pensiero))`** nella barra di scrittura di Desktop Windows e Companion Android accanto a `*Azione*` e `«Dialogo»` (inserimento diretto `(())` con cursore centrato o avvolgimento del testo selezionato).
  - I pensieri tra `((...))` restano visibili in chat con uno stile grafico dedicato (corsivo discreto con sfondo morbido) ma vengono filtrati automaticamente prima dell'invio ad **AI Attore**, **AI Regista**, **Lorebook** e **Prova simulata** (con gestione lineare `O(N)` di parentesi singole interne `)))`, blocchi annidati e UTF-8 completo; un turno di solo pensiero viene tradotto in silenzio osservabile).
  - Sostituite le regex di formattazione messaggi con scanner lineari `O(N)` sia su Desktop (`app.js`) sia su Android (`ChatScreen.kt`) e aggiornate le etichette del pannello Memoria su entrambe le app.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.6`** (`versionCode = 7` su Android).

## [2.1.0-rc.5] - 13.12.2026
### Risolto (Fix critico helper PowerShell — sostituzione reale & riavvio automatico su Windows)
- **Corretti i flag Windows di avvio dell'helper di aggiornamento (`updater.rs::launch_staged_update`):**
  - La combinazione precedente `CREATE_NO_WINDOW | DETACHED_PROCESS` (`0x08000008`) è incompatibile nelle API Windows `CreateProcessW` e faceva terminare subito `powershell.exe` prima che eseguisse anche una sola riga dello script (`update.log` non creato, app chiusa senza aggiornamento né riavvio).
  - Sostituita con `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP` (`0x08000200`), aggiunto controllo rapido di sopravvivenza (`120 ms`) prima di chiudere l'app, aumentati i retry di copia su eventuali lock a `15 × 400 ms`, aggiunta pausa di rilascio handle (`350 ms`) prima di `Start-Process` e verificato l'intero flusso reale end-to-end con `powershell.exe` su Windows 11.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.5`** (`versionCode = 6` su Android).

## [2.1.0-rc.4] - 13.12.2026
### Risolto & Migliorato (Aggiornamento da `.zip` Windows & Feedback Visivo Avvio Modelli AI)
- **Stabilità aggiornamento offline tramite pacchetto `.zip` e selettore file Windows (`commands.rs`, `portable.rs`):**
  - Eseguita l'inizializzazione COM STA dedicata (`CoInitializeEx(COINIT_APARTMENTTHREADED)` su thread OS dedicato) per la finestra nativa Windows `GetOpenFileNameW` (`browse_update_zip`, `browse_gguf_file`, `browse_chat_import_file`).
  - Resi asincroni con `spawn_blocking` i comandi `inspect_local_update_zip`, `apply_local_update_zip` e `apply_github_update` e spostata la chiusura pulita (`app_handle.exit(0)`) sul thread grafico principale (`run_on_main_thread`), evitando blocchi e crash WebView2 durante lo staging o il riavvio per aggiornamento da `.zip`.
- **Feedback visivo immediato all'avvio/attivazione dei modelli AI (`desktop/ui/js/app.js`, `desktop/ui/css/components.css`):**
  - Premendo **▶ Avvia Attore**, **▶ Avvia Regista**, **↻ Riavvia** nel Pannello Regia oppure **Attiva come Attore / Regista** in *Modelli AI*, l'interfaccia mostra subito lo stato attivo di preparazione: pulsante con **spinner animato** («Avvio in corso…»), badge luminoso pulsante, **barra di caricamento** nella scheda del modello, aggiornamento del pulsante `Modelli AI` nella barra in alto e messaggio di conferma/errore preciso al termine del caricamento.
- **Allineamento versioni PC + Android:** portate entrambe le applicazioni alla **`v2.1.0-rc.4`** (`versionCode = 5` su Android).

## [2.1.0-rc.3] - 13.12.2026
### Risolto (Pulizia risposte AI senza prefisso `[Nome personaggio]:`)
- **Rimozione automatica del prefisso `[Nome]:` nelle risposte dell'AI (`prompt_builder.rs`, `chat_service.rs`):**
  - Eliminato l'inserimento del prefisso `[Nome personaggio]: ` davanti ai precedenti messaggi `assistant` nella cronologia inviata al modello quando il personaggio AI attivo è uno solo, evitando che il modello locale imiti il formato ripetendo `[Clara Moretti]:` all'inizio del testo (già mostrato nell'intestazione della scheda).
  - Ripuliti automaticamente anche eventuali messaggi storici precedenti e aggiunto un filtro in tempo reale sullo streaming (`SpeakerPrefixStreamFilter` + `strip_leading_speaker_prefix`) sia su Desktop sia su Companion Android.
  - Allineate le versioni di PC Windows e Companion Android a **`v2.1.0-rc.3`** (`versionCode = 4`).

## [2.1.0-rc.2] - 13.12.2026
### Risolto e Allineato (Feedback CEO — UI Android Salotto Letterario, Simboli Diretti & Versioni Allineate)
- **Allineamento versioni Desktop Windows e Companion Android (`v2.1.0-rc.2`):**
  - Versioni di `AI-Chara-Play.exe` (`Cargo.toml`, `tauri.conf.json`, topbar e modale Diagnostica/Aggiornamenti) e della Companion Android (`build.gradle.kts` `versionCode = 3`, `versionName = "2.1.0-rc.2"`, badge versione nell'intestazione) portate entrambe a `2.1.0-rc.2`.
- **Simboli `*Azione*` e `«Dialogo»` con cursore al centro su PC e Android (`desktop/ui/js/app.js`, `ChatScreen.kt`):**
  - Toccando o cliccando `*Azione*` e `«Dialogo»` senza testo selezionato vengono ora inseriti esclusivamente i simboli `**` o `«»` (senza parole segnaposto come `*azioni*` o testo fittizio) posizionando il cursore direttamente al centro (`*|*` e `«|»`) per scrivere subito; se è presente una selezione di testo, questa viene avvolta dai rispettivi delimitatori.
- **Schermata di abbinamento & tastiera PIN su Android (`MainActivity.kt`, `PairingScreen.kt`):**
  - Rimosso il doppio padding delle barre di sistema (`WindowInsets` gestiti un'unica volta per ciascuna schermata), eliminando lo spazio vuoto nella parte superiore dell'applicazione.
  - Aggiunti `imePadding()` + scorrimento automatico (`BringIntoViewRequester`) sul riquadro del PIN a 6 cifre così il campo e il pulsante rimangono visibili sopra la tastiera durante la digitazione.
- **Design unificato «Salotto Letterario» (`SalottoComponents.kt`, `Theme.kt`, `StoriesScreen.kt`, `ChatScreen.kt`):**
  - Ridisegnato il box di scrittura della chat Android sul modello esatto del programma PC: barra superiore con bordo sottile, pulsanti compatti `*Azione*` / `«Dialogo»` e contenitore unificato `--bg-input` (`#17151B` / `#FFFFFF`) con bordo che si illumina in oro (o bordeaux con *Esplicito ON*) al focus e pulsante **Invia** integrato all'interno del box.
  - Allineati colori degli input, raggi di curvatura (`8dp`/`12dp`/`14dp`) e bordi sottili su tutte le schede Android.

## [2.1.0-rc.1] - 13.12.2026
### Risolto (Fix critico aggiornamento online tramite GitHub)
- **Risolto crash all'avvio del download / applicazione aggiornamento da GitHub (`updater.rs`, `commands.rs`):**
  - I comandi `download_github_update` e `apply_github_update` / `apply_local_update_zip` usavano `tokio::spawn` su un thread sincrono Tauri privo di reactor Tokio attivo (`panic = "abort"` nella build `.exe`), causando la chiusura immediata del programma appena partiva il download da GitHub. Sostituito ovunque con `tauri::async_runtime::spawn` (inclusa chiusura pulita del server LAN prima del riavvio).
- **Rilevamento corretto delle pre-release (`v2.1.0-rc.1`) e dei messaggi di stato (`updater.rs`, `app.js`):**
  - Chi usa una pre-release (`alpha` / `rc`) ora rileva correttamente le nuove pre-release successive anche in presenza di una release stabile precedente (`v2.0.0`), filtrando le release con pacchetto `.zip` + `.sha256` valido; inoltre nella UI Desktop è mostrato chiaramente anche un eventuale aggiornamento di anteprima disponibile.
  - Distinto l'errore `403` per limite temporaneo API GitHub (`rate_limited`) rispetto alla repository privata, preservato lo stato avanzamento in `handleDownloadGithubUpdate` e aggiunto un breve retry automatico in PowerShell se un file resta temporaneamente bloccato alla chiusura.

## [2.1.0-alpha.1] - 13.12.2026
### Aggiunto (Fase 5 — Server Wi-Fi LAN & App Companion Android 15+)
- **Server Wi-Fi locale integrato nel programma Windows (`lan_auth.rs`, `lan_server.rs`, `events_hub.rs`, `chat_service.rs`):**
  - Spento di default all'avvio del programma; attivabile e disattivabile in diretta dalla finestra **Collega Smartphone** senza riavviare l'app.
  - Abbinamento **QR Code + PIN a 6 cifre** separato (il QR contiene solo `aicp://pair?host=<IP>&port=<PORT>&v=2`, mai il PIN).
  - Scelta diretta tramite due pulsanti dedicati: **Porta Automatica** (preferisce `8780` con fallback su porta libera) e **Porta Manuale** (`1024..65535`).
  - Selettore scheda di rete (privilegiando Wi-Fi/Ethernet reali rispetto ad adattatori virtuali), RIGENERA PIN o PIN personalizzato, elenco dispositivi collegati e disconnessione istantanea singola o totale.
  - Sincronizzazione bidirezionale in tempo reale via **SSE (`GET /api/v2/lan/events`)** e bus eventi condiviso: le storie, i messaggi, la modalità Esplicita e le risposte in streaming si aggiornano dal vivo su entrambi gli schermi.
- **App Companion Android nativa (`android/`, Kotlin + Jetpack Compose, Android 15 / API 35+):**
  - Progetto Android nativo esclusivo per Android 15+, compilato in `.apk` firmato (`AI-Chara-Play-Companion-v2.1.0-alpha.1.apk`).
  - Scansione QR Code **100% offline** (CameraX + ZXing, zero servizi cloud/Google) oppure inserimento manuale `IP:Porta`, oltre al collegamento rapido su emulatore Android.
  - Interfaccia "Salotto Letterario" a una mano con Archivio Storie, creazione di nuove storie vuote, scelta prima mossa (*Cedi la prima mossa all'AI*), streaming token dal vivo con pulsante **Interrompi**, varianti, modifica, *rewind*, **Cassetto Regia** (Esplicito ON/OFF, 7 Stili Letterari, stato Attore/Regista, Memoria Lunga, Lorebook) e preferenze di lettura locali.

### Sicurezza e Hardening
- **Solo reti private locali (RFC 1918 / IPv6 ULA):** sia il server `axum` su PC sia l'interceptor `OkHttp` su Android rifiutano qualsiasi indirizzo pubblico o dominio esterno; il server LAN espone solo API JSON/SSE per l'app Android (nessuna UI web HTML/PWA).
- **Nessun bypass sul loopback & anti brute-force:** ogni endpoint protetto richiede sempre un token `Bearer` valido ottenuto con il PIN (incluso loopback); 5 PIN errati bloccano l'IP per 60 secondi (`429 PIN_RATE_LIMITED`).
- **Android Keystore AES-256-GCM:** il token di sessione sul telefono viene cifrato con chiave hardware-backed non esportabile e escluso da backup cloud/USB; zero segreti nei log.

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
