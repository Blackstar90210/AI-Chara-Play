# AI Chara-Play

**[🇮🇹 Italiano](#italiano)** · **[🇬🇧 English](#english)** · [Download](../../releases) · [Issues](../../issues)

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/copertina-scuro.png">
    <img src="promo/2.4/copertina-chiaro.png" width="100%" alt="AI Chara-Play: la libreria sul PC e una scena sul telefono">
  </picture>
</p>

<a name="italiano"></a>

# 🇮🇹 Italiano

**AI Chara-Play è pensato in primo luogo per il pubblico italiano:** l'interfaccia, le storie e l'app per il telefono sono in italiano.

**Le tue storie interattive, con l'AI sul tuo computer.** AI Chara-Play è un programma gratuito per Windows, portatile, per il roleplay narrativo in italiano: un'AI **Attore** dà voce ai personaggi e un'AI **Regista** tiene il filo della storia. C'è anche l'app per Android, per continuare dal telefono sulla rete di casa.

> **Serve un PC adatto, e le AI si scaricano a parte.** Il programma richiede una scheda video NVIDIA con almeno 8 GB di memoria, e ci sono modelli per 8, 12 e 16 GB; i modelli occupano diversi GB su disco.

**Vai a:** [Scarica](#it-scarica) · [Anteprima](#it-anteprima) · [Cosa fa](#it-funzioni) · [Cosa manca](#it-manca) · [Privacy](#it-privacy) · [Pareri](#it-pareri) · [Per chi programma](#it-codice) · [Sostieni](#it-sostieni)

<a name="it-scarica"></a>

## Scarica

**Sul PC (Windows)**

1. Apri le [release](../../releases) e scarica `AI-Chara-Play-v…-win64-portable.zip` della versione più recente.
2. Estrailo in una cartella a tua scelta e avvia `AI-Chara-Play.exe`, lasciandogli accanto `WebView2Loader.dll`. Non c'è niente da installare.
3. Vai in **Quinte**, premi **Scarica il motore** e scarica (o importa) un modello `.gguf` per l'Attore e uno per il Regista.

**Sul telefono (facoltativo)**

4. Con **Android 15 o più recente**, scarica dalle [release](../../releases) il file `AI-Chara-Play-Companion-v….apk` e installalo.
5. Sul PC apri **Quinte → Telefono** e accendi il collegamento; sul telefono tocca **Inquadra il codice** e scrivi il PIN.

Prima di installarlo, tieni presente che:

- può avere errori;
- Windows e Android possono avvisare che non conoscono il programma;
- senza modelli c'è la **Prova senza AI** (risposte finte), per guardarsi intorno.

<a name="it-anteprima"></a>

## Anteprima

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/libreria-scuro.png">
    <img src="promo/2.4/libreria-chiaro.png" width="32%" alt="La libreria delle storie su PC e telefono">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/penna-scuro.png">
    <img src="promo/2.4/penna-chiaro.png" width="32%" alt="La penna con Parlo e Penso">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/personaggi-scuro.png">
    <img src="promo/2.4/personaggi-chiaro.png" width="32%" alt="La scheda di un personaggio sul PC">
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/taccuino-scuro.png">
    <img src="promo/2.4/taccuino-chiaro.png" width="32%" alt="Il taccuino: chi è in scena e i ricordi">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/tono-scuro.png">
    <img src="promo/2.4/tono-chiaro.png" width="32%" alt="Le atmosfere e una scena intimista">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/torna-scuro.png">
    <img src="promo/2.4/torna-chiaro.png" width="32%" alt="Le versioni di una risposta e il menu con Torna qui">
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/motori-scuro.png">
    <img src="promo/2.4/motori-chiaro.png" width="32%" alt="Attore, Regista, motore e modelli nelle Quinte">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/telefono-scuro.png">
    <img src="promo/2.4/telefono-chiaro.png" width="32%" alt="Il codice QR e il PIN sul PC e l'app che li aspetta">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/sicuro-scuro.png">
    <img src="promo/2.4/sicuro-chiaro.png" width="32%" alt="Le copie di sicurezza e la pagina Il tuo PC sul telefono">
  </picture>
</p>

Tocca un'immagine per ingrandirla. Le schermate vengono dall'interfaccia del programma, con storie, nomi e codici di esempio.

<a name="it-funzioni"></a>

## Cosa fa

**Le particolarità**

- **Due AI, tutto in casa**: l'Attore lavora sulla scheda video, il Regista sulla memoria del PC.
- **Parlo, Agisco, Penso**: scegli il modo e scrivi, i simboli li mette il programma. Quello che pensi non arriva all'AI.
- **Chi comincia lo scegli tu**: scrivi la prima azione o lascia che apra il personaggio.
- **Il tuo personaggio resta tuo**: regole e blocchi automatici per evitare che l'AI parli o agisca al posto tuo.
- **Scudo lingua italiana**: per evitare che la storia scivoli in inglese.
- **Torna qui**: riparti da un punto della storia, con «Annulla».
- **Storie al sicuro**: copie automatiche e ripristino.
- **Dal telefono**: la stessa storia sulla rete di casa, con il collegamento cifrato.

<details>
<summary><b>Tutti i giorni: libreria, scena, taccuino, toni…</b></summary>

- **Libreria**: storie, personaggi, luoghi e le identità che puoi interpretare.
- **Personaggi**: carattere, aspetto, modo di parlare, limiti e frase d'apertura. Con un modello per le immagini, l'aspetto si ricava da una foto.
- **Scena**: più personaggi insieme, scegli chi risponde, risposte che arrivano mentre vengono scritte.
- **Versioni**: riscrivi una risposta, scorri le varianti, modifica il testo.
- **Taccuino**: chi è in scena, riassunto della storia, ricordi che puoi bloccare e Lorebook a parole chiave.
- **Tono**: Classico, Gotico, Noir, Fantasy epico, Intimista, Contemporaneo, Erotico o il tuo stile; voce narrante, lunghezza e fantasia; interruttore **Esplicito**.
- **Colpi di scena**: quando vuoi, o proposti dal Regista.
- **Importa ed esporta**: JSON, Markdown, testo o HTML; importa anche le chat di SillyTavern (`.jsonl`).

</details>

<details>
<summary><b>Motore e modelli</b></summary>

- Il motore `llama-server` di llama.cpp si scarica e si toglie dal programma.
- C'è un catalogo di modelli per l'Attore, il Regista e le immagini, e puoi aggiungere i file `.gguf` che hai già.
- Se uno scaricamento si interrompe, riprende da dove era arrivato.
- I modelli sono di terzi, ognuno con la sua licenza.
- Nel programma ogni modello mostra il suo requisito e il collegamento alla pagina di download su Hugging Face.

| A che cosa serve | Modello | Requisito |
|---|---|---|
| Attore | Gemma 4 E4B Heretic | scheda video NVIDIA da 8 GB |
| Attore | Gemma 4 12B Heretic | scheda video NVIDIA da 12 GB |
| Attore | Gemma 4 26B-A4B Heretic | scheda video NVIDIA da 16 GB |
| Attore | Cydonia 24B v4.3 | scheda video NVIDIA da 16 GB |
| Regista | Qwen 3.5 4B Abliterated | circa 3,5 GB di memoria del PC liberi |
| Regista | Qwen 3.5 9B Abliterated | circa 7 GB di memoria del PC liberi |
| Immagini | Qwen 3 VL 8B Abliterated | scheda video NVIDIA da 8 GB |

I requisiti sono indicativi.

</details>

<details>
<summary><b>Telefono e aggiornamenti</b></summary>

- Il collegamento è spento finché non lo accendi: QR, PIN e porta automatica o scelta da te.
- Dal telefono continui le storie, ne cominci di nuove, usi il taccuino e svegli i motori del PC.
- Aggiornamenti da GitHub, quando li chiedi, con verifica `SHA-256`; sul PC anche da un file `.zip`.
- Durante un aggiornamento le cartelle `data/`, `models/` e `runtime/` non vengono sovrascritte.

</details>

<a name="it-manca"></a>

## Cosa non c'è

- Un'interfaccia in altre lingue: per ora c'è solo l'italiano.
- Versioni per macOS, Linux e iPhone.
- L'uso fuori casa: il telefono parla solo con il PC, sulla stessa rete.
- Personaggi, luoghi e identità si creano sul PC, non dal telefono.

<a name="it-privacy"></a>

## Privacy

Storie, personaggi e ricordi restano sul tuo PC. Niente account, niente cloud, niente telemetria.

<details>
<summary><b>Tutti i dettagli</b></summary>

- I dati stanno nella cartella `data/`, accanto al programma. Il database **non è cifrato**: chi può usare il tuo PC può leggerlo.
- Le AI girano sul tuo PC.
- Il programma va su Internet per scaricare il motore (GitHub) e i modelli (Hugging Face) e per cercare aggiornamenti (GitHub), quando glielo chiedi.
- Il collegamento con il telefono è cifrato e vale solo sulla rete di casa.
- Sul telefono puoi chiedere l'impronta per rientrare (**Sipario automatico**) e impedire le schermate (**Niente schermate**). La fotocamera serve per inquadrare il codice.
- I registri degli errori, in `data/logs`, non contengono il testo delle storie.

</details>

<a name="it-pareri"></a>

## Pareri e segnalazioni

Apri una segnalazione nella scheda [Issues](../../issues), in italiano o in inglese: versione, sistema, cosa hai fatto e cosa è successo. **La pagina è pubblica**: non scrivere password, PIN o contenuti delle tue storie, e controlla le schermate prima di allegarle.

<a name="it-codice"></a>

## Per chi programma

Il programma per PC è scritto in Rust con Tauri v2, l'app Android in Kotlin con Jetpack Compose.

<details>
<summary><b>Struttura del codice</b></summary>

- `desktop/src-tauri/`: la parte nativa (database SQLite, AI, aggiornamenti, importazione ed esportazione).
- `desktop/ui/`: l'interfaccia, senza risorse esterne.
- `android/`: l'app per il telefono.
- `docs/`: il contratto tra PC e telefono.
- `promo/`: le immagini di presentazione.
- `CHANGELOG.md`: la cronologia delle versioni.

</details>

<details>
<summary><b>Compilazione</b></summary>

Servono Rust (`stable-x86_64-pc-windows-gnu` con MinGW UCRT, oppure MSVC) e, per Android, JDK 17 e l'Android SDK 36.

```powershell
# PC: test ed eseguibile
cd desktop/src-tauri
rustup run stable-x86_64-pc-windows-gnu cargo test
rustup run stable-x86_64-pc-windows-gnu cargo build --release --bin AI-Chara-Play

# Android: APK di prova
cd ../../android
./gradlew assembleDebug
```

</details>

<a name="it-sostieni"></a>

## Sostieni il progetto

AI Chara-Play è gratuita. Se ti piace, puoi offrirmi un caffè. La donazione è facoltativa e non sblocca funzioni in più.

<a href="https://paypal.me/LucaMaiolini"><img src="https://img.shields.io/badge/Dona_con-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Dona con PayPal" height="36"></a> <a href="https://ko-fi.com/blackstar90210"><img src="https://img.shields.io/badge/Sostienimi_su-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Sostienimi su Ko-fi" height="36"></a>

[↑ Torna all'inizio](#italiano) · [🇬🇧 Read in English](#english)

---

<a name="english"></a>

# 🇬🇧 English

**AI Chara-Play is made first and foremost for an Italian audience:** the interface, the stories and the phone app are in Italian only.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/copertina-scuro.png">
    <img src="promo/2.4/en/copertina-chiaro.png" width="100%" alt="AI Chara-Play: the library on the PC and a scene on the phone">
  </picture>
</p>

**Your interactive stories, with the AI on your own computer.** AI Chara-Play is a free, portable Windows program for narrative roleplay in Italian: an **Actor** AI voices the characters and a **Director** AI keeps the thread of the story. There is also an Android app, to carry on from your phone on your home network.

> **You need a suitable PC, and the AI models are downloaded separately.** The program requires an NVIDIA graphics card with at least 8 GB of memory, and there are models for 8, 12 and 16 GB; the models take several GB of disk space. Button names below are given as you see them, with a translation.

**Jump to:** [Download](#en-download) · [Preview](#en-preview) · [Features](#en-features) · [What's missing](#en-missing) · [Privacy](#en-privacy) · [Feedback](#en-feedback) · [For developers](#en-code) · [Support](#en-support)

<a name="en-download"></a>

## Get it

**On the PC (Windows)**

1. Open the [releases](../../releases) and download `AI-Chara-Play-v…-win64-portable.zip` from the latest version.
2. Extract it wherever you like and run `AI-Chara-Play.exe`, keeping `WebView2Loader.dll` next to it. There is nothing to install.
3. Go to **Quinte** (Backstage), press **Scarica il motore** (download the engine) and download or import one `.gguf` model for the Actor and one for the Director.

**On the phone (optional)**

4. On **Android 15 or later**, download `AI-Chara-Play-Companion-v….apk` from the [releases](../../releases) and install it.
5. On the PC open **Quinte → Telefono** (Phone) and turn the link on; on the phone tap **Inquadra il codice** (scan the code) and type the PIN.

Before you install it, keep in mind that:

- it may have bugs;
- Windows and Android may warn you that they don't recognize the program;
- without any model you can use **Prova senza AI** (try without AI, with placeholder replies) to look around.

<a name="en-preview"></a>

## Preview

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/libreria-scuro.png">
    <img src="promo/2.4/en/libreria-chiaro.png" width="32%" alt="The story library on PC and phone">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/penna-scuro.png">
    <img src="promo/2.4/en/penna-chiaro.png" width="32%" alt="Writing with the speak and think modes">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/personaggi-scuro.png">
    <img src="promo/2.4/en/personaggi-chiaro.png" width="32%" alt="A character sheet on the PC">
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/taccuino-scuro.png">
    <img src="promo/2.4/en/taccuino-chiaro.png" width="32%" alt="The notebook: who is on stage and the memories">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/tono-scuro.png">
    <img src="promo/2.4/en/tono-chiaro.png" width="32%" alt="The moods and an intimate scene">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/torna-scuro.png">
    <img src="promo/2.4/en/torna-chiaro.png" width="32%" alt="Reply versions and the menu with return here">
  </picture>
</p>
<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/motori-scuro.png">
    <img src="promo/2.4/en/motori-chiaro.png" width="32%" alt="Actor, Director, engine and models on the PC">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/telefono-scuro.png">
    <img src="promo/2.4/en/telefono-chiaro.png" width="32%" alt="The QR code and PIN on the PC, and the phone app waiting for them">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="promo/2.4/en/sicuro-scuro.png">
    <img src="promo/2.4/en/sicuro-chiaro.png" width="32%" alt="Backups on the PC and the PC page on the phone">
  </picture>
</p>

Tap an image to enlarge it. The screens come from the program's interface, with made-up stories, names and codes.

<a name="en-features"></a>

## Features

**What makes it different**

- **Two AIs, all at home**: the Actor runs on the graphics card, the Director in the PC's memory.
- **Parlo, Agisco, Penso** (speak, act, think): pick a mode and write, the program adds the punctuation. What you think never reaches the AI.
- **You choose who starts**: write the first action or let the character open.
- **Your character stays yours**: rules and automatic stops to keep the AI from speaking or acting for you.
- **Italian language guard**: to keep the story from slipping into English.
- **Torna qui** (return here): start again from a point in the story, with undo.
- **Stories kept safe**: automatic backups and restore.
- **From your phone**: the same story on your home network, over an encrypted link.

<details>
<summary><b>Every day: library, scene, notebook, moods…</b></summary>

- **Library**: stories, characters, places and the identities you can play.
- **Characters**: personality, looks, way of speaking, limits and opening line. With an image model, looks can be drawn from a picture.
- **Scene**: several characters at once, choose who answers, replies appear as they are written.
- **Versions**: rewrite a reply, flip between variants, edit the text.
- **Notebook**: who is on stage, a story summary, memories you can lock and a keyword Lorebook.
- **Mood**: Classic, Gothic, Noir, Epic fantasy, Intimate, Contemporary, Erotic or your own style; narrator voice, length and creativity; an **Esplicito** (explicit) switch.
- **Plot twists**: whenever you like, or suggested by the Director.
- **Import and export**: JSON, Markdown, text or HTML; SillyTavern chats (`.jsonl`) can be imported too.

</details>

<details>
<summary><b>Engine and models</b></summary>

- The `llama-server` engine from llama.cpp is downloaded and removed from inside the program.
- There is a catalogue of models for the Actor, the Director and images, and you can add `.gguf` files you already have.
- An interrupted download resumes where it stopped.
- The models are made by third parties, each with its own license.
- In the program each model shows its requirement and a link to its download page on Hugging Face.

| Role | Model | Requirement |
|---|---|---|
| Actor | Gemma 4 E4B Heretic | NVIDIA graphics card, 8 GB |
| Actor | Gemma 4 12B Heretic | NVIDIA graphics card, 12 GB |
| Actor | Gemma 4 26B-A4B Heretic | NVIDIA graphics card, 16 GB |
| Actor | Cydonia 24B v4.3 | NVIDIA graphics card, 16 GB |
| Director | Qwen 3.5 4B Abliterated | about 3.5 GB of free PC memory |
| Director | Qwen 3.5 9B Abliterated | about 7 GB of free PC memory |
| Images | Qwen 3 VL 8B Abliterated | NVIDIA graphics card, 8 GB |

Requirements are indicative.

</details>

<details>
<summary><b>Phone and updates</b></summary>

- The link is off until you turn it on: QR code, PIN, and an automatic or chosen port.
- From the phone you continue stories, start new ones, use the notebook and wake the PC's engines.
- Updates from GitHub, when you ask, with `SHA-256` verification; on the PC also from a `.zip` file.
- An update never overwrites the `data/`, `models/` and `runtime/` folders.

</details>

<a name="en-missing"></a>

## What's missing

- An interface in other languages: for now it is Italian only.
- Versions for macOS, Linux and iPhone.
- Use away from home: the phone only talks to the PC, on the same network.
- Characters, places and identities are created on the PC, not on the phone.

<a name="en-privacy"></a>

## Your privacy

Stories, characters and memories stay on your PC. No account, no cloud, no telemetry.

<details>
<summary><b>All the details</b></summary>

- Your data is in the `data/` folder, next to the program. The database is **not encrypted**: anyone who can use your PC can read it.
- The AIs run on your PC.
- The program goes online to download the engine (GitHub) and the models (Hugging Face), and to check for updates (GitHub), when you ask it to.
- The link with the phone is encrypted and works on your home network only.
- On the phone you can require your fingerprint to get back in (**Sipario automatico**) and block screenshots (**Niente schermate**). The camera is used to scan the code.
- Error logs, in `data/logs`, never contain the text of your stories.

</details>

<a name="en-feedback"></a>

## Feedback

Open an [issue](../../issues), in English or Italian: version, system, what you did and what happened. **The page is public**: don't post passwords, PINs or anything from your stories, and check your screenshots before attaching them.

<a name="en-code"></a>

## For developers

The PC program is written in Rust with Tauri v2, the Android app in Kotlin with Jetpack Compose.

<details>
<summary><b>Code structure</b></summary>

- `desktop/src-tauri/`: the native part (SQLite database, AI, updates, import and export).
- `desktop/ui/`: the interface, with no external resources.
- `android/`: the phone app.
- `docs/`: the contract between PC and phone (Italian).
- `promo/`: promotional images.
- `CHANGELOG.md`: version history (Italian).

</details>

<details>
<summary><b>Building</b></summary>

You need Rust (`stable-x86_64-pc-windows-gnu` with MinGW UCRT, or MSVC) and, for Android, JDK 17 and Android SDK 36.

```powershell
# PC: tests and executable
cd desktop/src-tauri
rustup run stable-x86_64-pc-windows-gnu cargo test
rustup run stable-x86_64-pc-windows-gnu cargo build --release --bin AI-Chara-Play

# Android: debug APK
cd ../../android
./gradlew assembleDebug
```

</details>

<a name="en-support"></a>

## Support the project

AI Chara-Play is free. If you like it, you can buy me a coffee. Donating is optional and doesn't unlock any extra features.

<a href="https://paypal.me/LucaMaiolini"><img src="https://img.shields.io/badge/Donate_with-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Donate with PayPal" height="36"></a> <a href="https://ko-fi.com/blackstar90210"><img src="https://img.shields.io/badge/Support_me_on-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Support me on Ko-fi" height="36"></a>

[↑ Back to top](#english) · [🇮🇹 Leggi in italiano](#italiano)
