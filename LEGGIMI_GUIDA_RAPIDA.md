# AI Chara-Play — Guida Rapida (Pronto all'Uso)

Benvenuto in **AI Chara-Play**, il tuo programma 100% locale per sessioni di roleplay narrativo in italiano con **Doppia AI** (**AI Attore** sulla scheda video + **AI Regista** sulla memoria RAM del PC) e accesso opzionale dallo **smartphone sul Wi-Fi di casa**.

Tutte le tue storie, i personaggi e le impostazioni restano **esclusivamente sul tuo computer**.

---

## 1. Avvio in un doppio clic
1. Estrai l'intera cartella `AI-Chara-Play` dove preferisci (es. su `Desktop` o `Documenti`).
2. Fai doppio clic su **`Avvia_AI_Chara-Play.bat`**.
3. Si aprirà direttamente la finestra desktop dedicata di **AI Chara-Play** con barra superiore personalizzata (senza finestre nere di terminale aperte). Quando chiudi la finestra con la `×`, anche il motore locale si spegne in modo pulito.

---

## 2. Prima configurazione dei Modelli AI (si fa una sola volta)
1. Nella barra in alto di AI Chara-Play clicca su **Modelli AI**.
2. Nel riquadro in alto clicca su **Prepara motore AI** e attendi il completamento della barra (scarica automaticamente il motore `llama-server` per scheda video NVIDIA e CPU).
3. Scegli un modello per l'**AI Attore (Scheda Video / VRAM)** — consigliato: *NemoMix Unleashed 12B (Uncensored)* — e clicca **Scarica** (oppure **Importa file `.gguf` dal PC** se ne hai già uno).
4. Facoltativo ma consigliato: scarica anche un modello leggero per l'**AI Regista (RAM / CPU)** — consigliato: *Qwen 2.5 3B Abliterated* — per mantenere memoria e Lorebook aggiornati in background.
5. Al termine del download clicca **Usa questo modello**: sei subito pronto a scrivere!

---

## 3. Come usare la Regia e i Personaggi
- **I Tuoi Personaggi (Utente):** nella colonna sinistra → **Personaggi** puoi creare quanti personaggi personali vuoi, scegliere il predefinito e cambiare identità anche turno per turno con **"Scrivi come:"**. L'AI non scriverà mai azioni o parole al posto tuo.
- **Personaggi AI e Multi-personaggio:** puoi creare più personaggi AI e attivarne uno o più nella stessa scena.
- **Modalità Esplicita (ON / OFF):** interruttore immediato nel Pannello Regia (destra) o in alto a destra nella storia.
- **Stili Letterari, Memoria & Lorebook:** nel Pannello Regia puoi cambiare stile in qualsiasi momento, leggere o correggere a mano la Memoria del Regista e aggiungere voci al Lorebook.
- **Controlli Chat:** su ogni messaggio puoi usare **Rigenera** (scorrendo tra le varianti con `‹ ›`), **Modifica**, **Torna a questo punto** ed **Esporta** (`.md`, `.txt`, `.html` stampabile in PDF).

---

## 4. Collegare lo Smartphone (solo sul tuo Wi-Fi di casa)
1. Se è la prima volta che usi lo smartphone, fai doppio clic su **`Configura_Firewall_WiFi.bat`** e scegli **`1`** per autorizzare la porta locale `8765` solo sulla rete Privata/Casa di Windows.
2. In AI Chara-Play sul PC clicca su **Collega Smartphone** e attiva l'interruttore **Accesso da Smartphone sulla rete Wi-Fi locale**.
3. Assicurati che il telefono sia sullo stesso Wi-Fi del PC, inquadra il **QR Code** con la fotocamera e inserisci il **PIN a 6 cifre** mostrato sul PC.
4. Su Android o iPhone puoi scegliere *"Aggiungi alla schermata Home"* dal menu del browser per usarlo a schermo intero come un'app.
5. Quando spegni l'interruttore sul PC (o chiudi AI Chara-Play), lo smartphone viene disconnesso subito.

---

## 5. Aggiornamenti e nuove versioni (Online da GitHub o da file `.zip`)
1. Clicca sul pulsante della versione (es. **`v1.1.0`**) nella barra in alto per aprire il pannello **Aggiornamenti e Cronologia Versioni**.
2. **Aggiornamento online da GitHub:** clicca **Controlla su GitHub**; se è disponibile una nuova release pubblica puoi cliccare **Scarica e installa da GitHub** (verifica automaticamente il checksum `SHA-256` e riavvia il programma).
3. **Aggiornamento locale da file `.zip`:** clicca **Aggiorna da file ZIP** e scegli il pacchetto `AI-Chara-Play-vX.Y.Z.zip` dal tuo PC; il programma controlla il pacchetto, aggiorna solo i file dell'app lasciando intatte le tue cartelle `data/`, `models/` e `runtime/`, e si riavvia da solo.
