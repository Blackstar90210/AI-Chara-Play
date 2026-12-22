/* Il taccuino di regia: chi è in scena, che cosa ricordare, con che tono raccontare. */
import { h, se, si, ponte, nomeCorto } from "./base.js";
import { ATMOSFERE, fondale, ritratto, atm } from "./arte.js";
import { S, disegna, di, cancella, regola, ricaricaStoria, apriStoria, identita, visibili, penna, pronta } from "./stato.js";
import { finestra, conferma } from "./finestre.js";

const seg = (campo, scelte, ora) => h`<div class="seg">${scelte.map(([v, n]) => h`<button data-a="regola" data-k="${campo}" data-v="${v}" aria-pressed="${si(ora === v)}">${n}</button>`)}</div>`;
export const leva = (azione, acceso, nome, nota, dati = "") => h`<button class="lev" role="switch" aria-checked="${si(acceso)}" data-a="${azione}" data-v="${dati}"><i></i><span><b>${nome}</b><small>${nota}</small></span></button>`;

function inScena(s) {
  const io = identita(s.user_persona_id) || { name: "Tu", id: "io" };
  const m = s.memory || {};
  return h`<h3>Chi c'è</h3>
    <div class="pers io">${ritratto(io)}<span><b>${io.name}</b><small>Sei tu. Nessuno parla al tuo posto.</small></span></div>
    ${S.identita.length > 1 && h`<label class="nota" for="chiSono">Interpreti</label><select id="chiSono" data-c="chiSono">${S.identita.map(p => h`<option value="${p.id}" ${se(p.id === s.user_persona_id, "selected")}>${p.name}</option>`)}</select>`}
    <div class="gruppo">${visibili(S.personaggi).map(c => {
      const d = s.active_character_ids.includes(c.id);
      return h`<button class="pers ${d ? "" : "via"}" data-a="cast" data-v="${c.id}" aria-pressed="${si(d)}">${ritratto(c)}<span><b>${c.name}</b><small>${c.subtitle}</small></span><span class="q">${d ? "In scena" : "Fai entrare"}</span></button>`;
    })}</div>
    <h3>In questo momento</h3><p class="situazione">${m.director_notes || "Il Regista non ha ancora preso appunti."}</p>
    <p><button class="btn2" data-a="correggi">Correggi la situazione</button></p>
    <p class="nota">${m.locked_by_user ? "Bloccata da te: il Regista la legge, ma non la cambia." : "La aggiorna il Regista a ogni turno, per evitare che qualcuno attraversi una porta chiusa."}</p>`;
}
function ricordi(s) {
  const voci = visibili(s.lorebook), m = s.memory || {};
  return h`<h3>La storia fin qui</h3><p class="situazione">${m.summary || "Ancora niente da riassumere."}</p>
    <div class="fila"><button class="btn2" data-a="correggi">Correggi</button><button class="btn2" data-a="riassumi" ${se(!!S.att[s.id] || !!S.vivo[s.id] || !(S.prova || pronta("director")), "disabled")}>Riscrivi da capo</button></div>
    <h3>Da non dimenticare</h3><p class="nota">I ricordi nati durante la storia sono legati al loro turno: se torni indietro, spariscono con lui.</p>
    <ul class="ric">${voci.map(e => {
      const n = s.messages.findIndex(x => x.id === e.origin_message_id) + 1;
      return h`<li id="r-${e.id}" class="${e.enabled ? "" : "spento"}"><p><b>${e.title}</b>${e.content && h` ${e.content}`}</p><div>${e.always_active && h`<span>Sempre presente</span>`}${n > 0 && h`<button data-a="salta" data-m="${e.origin_message_id}">Turno ${n}</button>`}<button data-a="ricSpegni" data-v="${e.id}">${e.enabled ? "Metti da parte" : "Riprendi"}</button><button data-a="ricModifica" data-v="${e.id}">Correggi</button><button data-a="ricVia" data-v="${e.id}">Dimentica</button></div></li>`;
    })}${!voci.length && h`<li><p>Ancora nessun ricordo.</p></li>`}</ul>
    <p><button class="btn2" data-a="ricModifica">Aggiungi un ricordo</button></p>`;
}
function tono(s) {
  const t = s.settings, ev = t.lore_events_enabled === false ? "mai" : t.lore_events_frequency || "medium";
  return h`<h3>Atmosfera</h3><div class="stili">${Object.entries(ATMOSFERE).map(([k, v]) => h`<button data-atm="${k}" data-a="regola" data-k="literary_style" data-v="${k}" title="${v.t}" aria-pressed="${si(atm(t.literary_style) === k)}">${fondale(k)}<span>${v.n}</span></button>`)}</div>
    ${t.literary_style === "personalizzato" && h`<label for="stileMio">Come va raccontata</label><textarea id="stileMio" data-c="stileMio" rows="4" placeholder="Prosa asciutta, come un poliziesco italiano degli anni Settanta">${S.stileMio ?? t.custom_style_prompt}</textarea>`}
    <h3>Voce narrante</h3>${seg("pov", [["third_person", "Terza"], ["first_person", "Prima"]], t.pov)}
    <h3>Risposte</h3>${seg("response_length", [["short", "Brevi"], ["medium", "Medie"], ["long", "Lunghe"]], t.response_length)}
    <h3>Fantasia</h3>${seg("creativity", [["precise", "Fedele"], ["balanced", "Misurata"], ["vivid", "Vivida"]], t.creativity)}
    <h3>Colpi di scena</h3>${seg("eventi", [["mai", "Mai"], ["low", "Di rado"], ["medium", "A volte"], ["high", "Spesso"]], ev)}
    ${leva("regolaLeva", t.explicit_mode, "Modalità esplicita", t.explicit_mode ? "Attiva solo per questa storia." : "Spenta: le scene intime restano fuori campo.", "explicit_mode")}
    ${leva("regolaLeva", t.pre_turn_director !== false, "Controllo prima di ogni risposta", "Il Regista verifica posizioni, porte e abiti. Più coerenza, qualche secondo in più.", "pre_turn_director")}
    ${leva("regolaLeva", t.auto_lore_archive !== false, "Il Regista annota da solo", "Segreti, oggetti e svolte finiscono tra i ricordi.", "auto_lore_archive")}
    <h3>Questa storia</h3><div class="fila"><button class="btn2" data-a="rinomina">Cambia titolo</button><button class="btn2" data-a="esporta" data-v="${s.id}">Esporta</button></div>`;
}
export function vistaTaccuino(s) {
  return h`<div class="tabs" role="tablist">${[["scena", "In scena"], ["ricordi", "Ricordi"], ["tono", "Tono"]].map(([k, n]) => h`<button role="tab" data-a="scheda" data-v="${k}" aria-selected="${si(S.scheda === k)}">${n}</button>`)}<button class="x" data-a="taccuino">Chiudi</button></div><div class="foglio" id="foglio-${S.scheda}" role="tabpanel">${{ scena: inScena, ricordi, tono }[S.scheda](s)}</div>`;
}

const NOTE = { literary_style: v => `Atmosfera: ${ATMOSFERE[v].n.toLowerCase()}.` };
export const azioniTaccuino = {
  scheda(b) { S.scheda = b.dataset.v; disegna(); },
  taccuino() { S.taccuino = !S.taccuino; disegna(); },
  async cast(b) {
    const v = b.dataset.v, ora = S.storia.active_character_ids, c = S.personaggi.find(p => p.id === v), dentro = ora.includes(v);
    if (dentro && ora.length === 1) { di("In scena deve restare almeno un personaggio."); return; }
    if (penna().mira === v) penna().mira = "";
    await regola({ active_character_ids: dentro ? ora.filter(x => x !== v) : [...ora, v] }, nomeCorto(c.name) + (dentro ? " esce di scena." : " entra in scena."));
  },
  async regola(b) {
    const { k, v } = b.dataset;
    if (k === "eventi") await regola(v === "mai" ? { lore_events_enabled: false } : { lore_events_enabled: true, lore_events_frequency: v });
    else await regola({ [k]: v }, NOTE[k] && NOTE[k](v));
  },
  async regolaLeva(b) { await regola({ [b.dataset.v]: b.getAttribute("aria-checked") !== "true" }); },
  correggi() {
    const m = S.storia.memory, id = S.storia.id;
    finestra(h`<h2>Gli appunti del Regista</h2>
      <label for="m-s">La storia fin qui</label><textarea id="m-s" name="summary" rows="6">${m.summary}</textarea>
      <label for="m-n">In questo momento: luoghi, porte, abiti, chi vede che cosa</label><textarea id="m-n" name="notes" rows="5" data-primo>${m.director_notes}</textarea>
      <label class="spunta"><input type="checkbox" name="lock" ${se(m.locked_by_user, "checked")}> Non farli più cambiare dal Regista</label>
      <p class="nota">Quando togli la spunta, il Regista riparte da quel momento.</p>
      <div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn">Salva</button></div>`, {
      async invio(f) {
        await ponte.updateMemory(id, { summary: f.get("summary").trim(), director_notes: f.get("notes").trim(), locked_by_user: f.has("lock") });
        await ricaricaStoria(id);
      }
    });
  },
  async riassumi() {
    const s = S.storia;
    if (!(await conferma("Riscrivere gli appunti?", s.memory.locked_by_user
      ? "Gli appunti sono bloccati da te. Il Regista li riscriverà da capo rileggendo gli ultimi scambi, e quello che avevi scritto andrà perso."
      : "Il Regista rilegge gli ultimi scambi e riscrive da capo riassunto e situazione.", "Riscrivi"))) return;
    S.att[s.id] = "Il Regista rilegge la storia…";
    disegna();
    try {
      await ponte.regenerateDirectorMemory(s.id, S.prova);
      await ricaricaStoria(s.id);
      di("Appunti riscritti.");
    } finally { delete S.att[s.id]; disegna(); }
  },
  async ricSpegni(b) {
    const e = S.storia.lorebook.find(x => x.id === b.dataset.v);
    await ponte.updateLorebookEntry(S.storia.id, e.id, { title: e.title, keywords: e.keywords, content: e.content, enabled: !e.enabled, always_active: e.always_active });
    await ricaricaStoria();
  },
  ricVia(b) {
    const id = S.storia.id, e = S.storia.lorebook.find(x => x.id === b.dataset.v);
    cancella(e.id, `Ricordo tolto: ${e.title}.`, async () => {
      await ponte.deleteLorebookEntry(id, e.id);
      await ricaricaStoria(id);
    });
  },
  ricModifica(b) {
    const id = S.storia.id, e = S.storia.lorebook.find(x => x.id === b.dataset.v) || { title: "", content: "", keywords: [], enabled: true, always_active: false };
    finestra(h`<h2>${e.id ? "Correggi il ricordo" : "Un nuovo ricordo"}</h2>
      <label for="r-t">Titolo: un luogo, un oggetto, un patto, un segreto</label><input id="r-t" name="title" value="${e.title}" placeholder="La chiave della serra" data-primo>
      <label for="r-c">Che cosa va ricordato</label><textarea id="r-c" name="content" rows="4">${e.content}</textarea>
      <label for="r-k">Torna in mente quando si parla di</label><input id="r-k" name="keywords" value="${(e.keywords || []).join(", ")}" placeholder="serra, chiave, cancello">
      <label class="spunta"><input type="checkbox" name="always" ${se(e.always_active, "checked")}> Tienilo sempre presente</label>
      <div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn">Salva</button></div>`, {
      async invio(f) {
        const dati = { title: f.get("title").trim(), content: f.get("content").trim(), keywords: f.get("keywords").split(",").map(x => x.trim()).filter(Boolean), enabled: e.enabled, always_active: f.has("always") };
        if (!dati.title || !dati.content) throw new Error("Servono un titolo e una frase da ricordare.");
        if (e.id) await ponte.updateLorebookEntry(id, e.id, dati);
        else await ponte.createLorebookEntry(id, dati);
        await ricaricaStoria(id);
      }
    });
  },
  rinomina() {
    const id = S.storia.id;
    finestra(h`<h2>Il titolo della storia</h2><input name="title" aria-label="Titolo" value="${S.storia.title}" data-primo><div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn">Salva</button></div>`, {
      async invio(f) {
        const title = f.get("title").trim();
        if (!title) throw new Error("Scrivi un titolo.");
        apriStoria(await ponte.updateStorySettings(id, { title }));
      }
    });
  },
  esporta(b) {
    const id = b.dataset.v, F = [["json", "Copia completa", "Con ricordi, stile e versioni: si può importare di nuovo."], ["html", "Libro da stampare", "Impaginato come un libro. Dal browser: Stampa, poi Salva come PDF."], ["md", "Markdown", "Per Obsidian, Word e gli editor di testo."], ["txt", "Testo semplice", "Si apre ovunque."]];
    finestra(h`<h2>Esporta la storia</h2><p class="nota">Il file resta sul PC, nella cartella delle esportazioni.</p><ul class="scelte">${F.map(([k, n, d]) => h`<li><button type="button" data-a="esportaIn" data-v="${id}" data-k="${k}"><b>${n}</b><small>${d}</small></button></li>`)}</ul><div class="pie"><button type="button" class="btn2" data-a="chiudi">Chiudi</button></div>`);
  },
  async esportaIn(b) {
    const r = await ponte.exportStory(b.dataset.v, b.dataset.k);
    finestra(h`<h2>Storia esportata</h2><p class="percorso">${r.saved_path || r.filename}</p><div class="pie"><button type="button" class="btn2" data-a="chiudi">Chiudi</button><button type="button" class="btn" data-a="cartella" data-v="exports">Apri la cartella</button></div>`);
  }
};
export const cambiTaccuino = {
  chiSono: v => regola({ user_persona_id: v }, "Ora interpreti " + nomeCorto((identita(v) || {}).name) + "."),
  stileMio: async v => { await regola({ custom_style_prompt: v }, "Stile salvato."); S.stileMio = undefined; }
};
