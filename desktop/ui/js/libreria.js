/* La Libreria: storie, personaggi e luoghi, più l'importazione delle chat. */
import { h, se, si, ponte, nudo, nomeCorto, quanti, quando, errore } from "./base.js";
import { ATMOSFERE, fondale, ritratto, atm } from "./arte.js";
import { S, disegna, di, cancella, visibili, cast, ricaricaElenco } from "./stato.js";
import { finestra, ridisegnaFinestra } from "./finestre.js";
import { vaiAStoria } from "./scena.js";

const cerca = (...x) => !S.cerca || x.join(" ").toLowerCase().includes(S.cerca.toLowerCase());
const ultimo = s => { const m = (s.messages || []).at(-1); return m ? nudo((m.variants || [])[m.active_variant]) : ""; };
const conta = s => s.message_count || (s.messages || []).length;
const elenco = new Intl.ListFormat("it", { type: "conjunction" });
const compagnia = s => elenco.format(cast(s).map(c => nomeCorto(c.name)));

function storie() {
  return h`<div class="libri">${visibili(S.storie).filter(s => cerca(s.title, compagnia(s))).map(s => h`<div class="lb" id="s-${s.id}" data-atm="${atm(s.settings.literary_style)}"><button class="libro" data-a="apri" data-v="${s.id}" aria-label="Apri ${s.title}"><div class="cop">${fondale(s.settings.literary_style)}<b>${s.title}</b></div></button><small>${conta(s) ? quanti(conta(s), "turno", "turni") : "Da cominciare"}${compagnia(s) && h`, con ${compagnia(s)}`}</small><small>${quando(s.updated_at)}</small><div class="fila"><button class="via" data-a="esporta" data-v="${s.id}">Esporta</button><button class="via" data-a="storiaVia" data-v="${s.id}">Elimina</button></div></div>`)}
    <div class="lb nuovo" id="s-nuova"><button class="libro" data-a="nuova"><div class="cop">Comincia una nuova storia</div></button><div class="fila"><button class="via" data-a="importa">Importa una chat</button></div></div></div>`;
}
function gente() {
  return h`<ul class="gente">${visibili(S.personaggi).filter(p => cerca(p.name, p.subtitle, (p.tags || []).join(" "))).map(p => h`<li id="p-${p.id}">${ritratto(p)}<div><b>${p.name}</b><p>${p.subtitle}</p><p>${p.personality}</p><div class="fila"><button data-a="nuova" data-c="${p.id}">Nuova storia insieme</button><button data-a="scheda_personaggio" data-v="${p.id}">Modifica</button></div></div></li>`)}</ul>
    <p class="dopo"><button class="btn2" data-a="scheda_personaggio">Crea un personaggio</button></p>
    <h2>Chi interpreti tu</h2><ul class="gente">${visibili(S.identita).filter(p => cerca(p.name, p.role_summary)).map(p => h`<li id="i-${p.id}">${ritratto(p)}<div><b>${p.name}</b><p>${p.role_summary}</p><div class="fila"><button data-a="nuova" data-io="${p.id}">Nuova storia nei suoi panni</button><button data-a="scheda_identita" data-v="${p.id}">Modifica</button></div></div></li>`)}</ul>
    <p class="dopo"><button class="btn2" data-a="scheda_identita">Crea un'identità</button></p>`;
}
function luoghi() {
  return h`<ul class="luoghi">${visibili(S.luoghi).filter(l => cerca(l.title, l.setting, l.atmosphere)).map(l => h`<li id="l-${l.id}" data-atm="${atm(l.default_style)}"><div class="v">${fondale(l.default_style)}</div><div><b>${l.title}</b><p>${l.setting}${l.atmosphere && h` ${l.atmosphere}`}</p><div class="fila"><button class="btn2" data-a="nuova" data-l="${l.id}">Ambienta qui una storia</button><button class="lnk chiara" data-a="scheda_luogo" data-v="${l.id}">Modifica</button></div></div></li>`)}</ul>
    <p class="dopo"><button class="btn2" data-a="scheda_luogo">Crea un luogo</button></p>`;
}
export function vistaLibreria() {
  const u = S.storia && !S.nascosti.has(S.storia.id) ? S.storia : visibili(S.storie)[0], x = u && ultimo(u);
  const occhiello = !u ? "" : u.settings.explicit_mode ? "Il testo resta chiuso finché non la riprendi." : x ? x.slice(0, 170) + (x.length > 170 ? "…" : "") : "La scena è pronta, manca solo la prima parola.";
  return h`<main class="lib" id="lib"><section class="ripr">${fondale(u ? u.settings.literary_style : "gotico")}<div>${u
    ? h`<h1>${u.title}</h1><p>${occhiello}</p><button class="chiaro" data-a="apri" data-v="${u.id}">Riprendi la storia</button>`
    : h`<h1>Il salotto è pronto</h1><p>Manca solo la prima storia.</p><button class="chiaro" data-a="nuova">Comincia</button>`}</div></section>
    <section class="scaf"><div class="riga1"><div class="tabs" role="tablist">${[["storie", "Storie"], ["gente", "Personaggi"], ["luoghi", "Luoghi"]].map(([k, n]) => h`<button role="tab" data-a="ripiano" data-v="${k}" aria-selected="${si(S.lib === k)}">${n}</button>`)}</div><input class="campo" id="cerca" type="search" data-i="cerca" placeholder="Cerca" aria-label="Cerca nella libreria" value="${S.cerca}"></div><div id="ripiano-${S.lib}">${{ storie, gente, luoghi }[S.lib]()}</div></section></main>`;
}

/* ---------- Importazione ---------- */
let I = null;
function vistaImporta() {
  const p = I.anteprima;
  if (!p) {
    return h`<h2>Importa una chat</h2><p>Un'esportazione del programma (.json, .md, .txt, .html) o una chat di un altro programma (.jsonl). Diventa una storia nuova: quelle che hai già non cambiano.</p>
      <p><button type="button" class="btn" data-a="impScegli" ${se(I.occupata, "disabled")}>${I.occupata ? "Leggo il file…" : "Scegli un file"}</button></p>${I.errore && h`<p class="errore" role="alert">${I.errore}</p>`}
      ${I.recenti.length > 0 && h`<h3>Esportate di recente</h3><ul class="scelte">${I.recenti.slice(0, 12).map(f => h`<li><button type="button" data-a="impApri" data-v="${f.path}" ${se(I.occupata, "disabled")}><b>${f.filename}</b><small>${quando(f.modified_at)}</small></button></li>`)}</ul>`}
      <div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button></div>`;
  }
  return h`<h2>Controlla prima di importare</h2>${(p.warnings || []).map(w => h`<p class="errore">${w}</p>`)}
    <label for="i-t">Titolo</label><input id="i-t" name="title" value="${I.titolo}" data-i="importa">
    <p class="nota">${quanti(p.message_count, "messaggio", "messaggi")}, atmosfera ${ATMOSFERE[atm(p.literary_style)].n.toLowerCase()}${p.explicit_mode && ", modalità esplicita"}</p>
    <label for="i-io">Tu sei</label><select id="i-io" name="io" data-c="importa">${S.identita.map(x => h`<option value="${x.id}" ${se(x.id === I.io, "selected")}>${x.name}</option>`)}</select>
    <fieldset><legend>In scena</legend>${visibili(S.personaggi).map(c => h`<label class="spunta"><input type="checkbox" name="cast" value="${c.id}" data-c="importa" ${se(I.cast.includes(c.id), "checked")}> ${c.name}</label>`)}</fieldset>
    ${(p.detected_speakers || []).length > 0 && h`<fieldset><legend>Chi parla nel file</legend>${p.detected_speakers.map(s => h`<div class="chiparla"><span>${s.name} <small>${quanti(s.count, "turno", "turni")}</small></span><div class="seg carta2">${[["user", "Sono io"], ["assistant", "È l'AI"]].map(([k, n]) => h`<button type="button" data-a="impRuolo" data-v="${s.name}" data-k="${k}" aria-pressed="${si(I.ruoli[s.name] === k)}">${n}</button>`)}</div></div>`)}</fieldset>`}
    ${p.has_memory && h`<label class="spunta"><input type="checkbox" name="mem" data-c="importa" ${se(I.mem, "checked")}> Porta con sé gli appunti del Regista</label>`}
    ${p.lorebook_count > 0 && h`<label class="spunta"><input type="checkbox" name="lore" data-c="importa" ${se(I.lore, "checked")}> Porta con sé ${quanti(p.lorebook_count, "ricordo", "ricordi")}</label>`}
    ${(p.preview_messages || []).length > 0 && h`<h3>I primi turni</h3><ul class="primi">${p.preview_messages.map(m => h`<li><b>${m.speaker_name}</b> ${m.excerpt}</li>`)}</ul>`}
    <div class="pie"><button type="button" class="btn2" data-a="importa">Cambia file</button><button class="btn" ${se(!I.cast.length, "disabled")}>Importa la storia</button></div>`;
}
async function leggi(percorso) {
  Object.assign(I, { occupata: true, errore: "" });
  ridisegnaFinestra(vistaImporta());
  try {
    const p = await ponte.inspectChatImportFile(percorso), noti = (p.suggested_character_ids || []).filter(id => S.personaggi.some(c => c.id === id));
    Object.assign(I, {
      percorso, anteprima: p, titolo: p.title || "Chat importata", mem: true, lore: true,
      io: p.suggested_persona_id || (S.identita.find(x => x.is_default) || S.identita[0] || {}).id || "",
      cast: noti.length ? noti : S.personaggi.slice(0, 1).map(c => c.id),
      ruoli: Object.fromEntries((p.detected_speakers || []).map(s => [s.name, s.guessed_role === "user" ? "user" : "assistant"]))
    });
  } catch (e) { I.errore = errore(e); }
  I.occupata = false;
  ridisegnaFinestra(vistaImporta());
}
export const azioniLibreria = {
  ripiano(b) { S.lib = b.dataset.v; disegna(); },
  apri(b) { return vaiAStoria(b.dataset.v); },
  storiaVia(b) {
    const s = S.storie.find(x => x.id === b.dataset.v);
    if (visibili(S.storie).length < 2) { di("Tieni almeno una storia in libreria."); return; }
    if (S.vivo[s.id]) { di("Questa storia sta andando avanti proprio ora: ferma prima la scrittura."); return; }
    cancella(s.id, `Storia tolta dalla libreria: ${s.title}.`, async () => {
      await ponte.deleteStory(s.id);
      await ricaricaElenco();
      if (S.storia && S.storia.id === s.id) {
        S.storia = S.storie[0] ? await ponte.getStory(S.storie[0].id) : null;
        if (S.vista === "scena") S.vista = "libreria";
      }
    });
    if (S.storia && S.storia.id === s.id && S.vista === "scena") S.vista = "libreria";
  },
  async importa() {
    I = { recenti: [], occupata: false, errore: "", anteprima: null };
    finestra(vistaImporta(), {
      larga: true,
      async invio() {
        if (!I.anteprima) return true;
        const s = await ponte.importChatFromFile(I.percorso, {
          title: I.titolo.trim() || I.anteprima.title, user_persona_id: I.io || null, active_character_ids: I.cast, speaker_roles: I.ruoli,
          import_memory: !!I.anteprima.has_memory && I.mem, import_lorebook: I.anteprima.lorebook_count > 0 && I.lore
        });
        await ricaricaElenco();
        await vaiAStoria(s.id);
        di(`Storia importata: ${quanti(s.messages.length, "messaggio", "messaggi")}.`);
      }
    });
    I.recenti = await ponte.listExportFiles().catch(() => []);
    if (!I.anteprima) ridisegnaFinestra(vistaImporta());
  },
  async impScegli() {
    const r = await ponte.browseChatImportFile(), p = r && !r.cancelled && (r.path || r.file_path);
    if (p) await leggi(p);
  },
  impApri(b) { return leggi(b.dataset.v); },
  impRuolo(b) { I.ruoli[b.dataset.v] = b.dataset.k; ridisegnaFinestra(vistaImporta()); }
};
export const cambiLibreria = {
  cerca(v) { S.cerca = v; disegna(); },
  importa(v, n) {
    if (n.name === "title") I.titolo = v;
    else if (n.name === "io") I.io = v;
    else if (n.name === "cast") I.cast = n.checked ? [...I.cast, v] : I.cast.filter(x => x !== v);
    else I[n.name] = n.checked;
    if (n.name !== "title") ridisegnaFinestra(vistaImporta());
  }
};
