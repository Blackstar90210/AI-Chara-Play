/* Schede di personaggi, identità e luoghi, e la nuova storia. */
import { $, h, se, si, morfa, ponte, nomeCorto } from "./base.js";
import { ATMOSFERE, atm } from "./arte.js";
import { S, disegna, di, guaio, cancella, visibili, luogo, apriStoria, preferenze, caricaMotori } from "./stato.js";
import { finestra, ridisegnaFinestra, chiudi } from "./finestre.js";
import { vaiAStoria } from "./scena.js";

const TINTE = ["#d4a359", "#7ea6b8", "#c97d8a", "#9b8ac4", "#7bb392", "#a88b6e"];
const campo = (id, nome, v, { aria, righe, es, primo } = {}) => h`<label for="c-${id}">${nome}</label>${righe
  ? h`<textarea id="c-${id}" name="${id}" rows="${righe}" placeholder="${es || ""}">${v || ""}</textarea>`
  : h`<input id="c-${id}" name="${id}" value="${v || ""}" placeholder="${es || ""}" ${se(primo, "data-primo")}>`}${aria || ""}`;
const pie = (elimina, ok = "Salva") => h`<div class="pie">${elimina && h`<button type="button" class="lnk elimina" data-a="${elimina[0]}" data-v="${elimina[1]}">Elimina</button>`}<button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn">${ok}</button></div>`;
const testi = (f, ...n) => Object.fromEntries(n.map(k => [k, String(f.get(k) || "").trim()]));

/* ---------- Aspetto ricavato da immagini ---------- */
const V = { file: [], occupata: false, nota: "", tipo: "" };
const haOcchi = () => S.modelli.some(m => m.role === "vision" && ["installed", "active"].includes(m.status) && (!m.needs_mmproj || m.mmproj_path));
function pannello() {
  return h`${V.file.length > 0 && h`<div class="foto">${V.file.map((f, i) => h`<button type="button" data-a="fotoVia" data-i="${i}" title="Togli ${f.nome}" ${se(V.occupata, "disabled")}><img src="${f.uri}" alt="${f.nome}"></button>`)}</div>`}
    <div class="fila">${haOcchi()
      ? h`<label class="btn2 scegli">Scegli immagini<input type="file" data-c="foto" accept="image/png,image/jpeg,image/webp" multiple ${se(V.occupata, "disabled")}></label>${V.file.length > 0 && (V.occupata ? h`<button type="button" class="btn2" data-a="fotoFerma">Ferma</button>` : h`<button type="button" class="btn2" data-a="fotoLeggi">Descrivi l'aspetto</button>`)}`
      : h`<span class="nota">Per ricavare l'aspetto da un'immagine serve un modello che sa guardare: si scarica in Quinte.</span>`}</div>${V.nota && h`<p class="nota" role="status">${V.nota}</p>`}`;
}
const occhi = tipo => { Object.assign(V, { file: [], occupata: false, nota: "", tipo }); return h`<div class="occhi" id="occhi">${pannello()}</div>`; };
function ridisegnaOcchi() {
  const n = $("#occhi");
  if (n) morfa(n, pannello());
}
export function aggiornaAspetto(m) { if (V.occupata && m) { V.nota = m; ridisegnaOcchi(); } }
function riduci(file) {
  return new Promise((ok, no) => {
    const url = URL.createObjectURL(file), img = new Image();
    img.onerror = () => { URL.revokeObjectURL(url); no(new Error(`«${file.name}» non è un'immagine leggibile. Usa PNG, JPG o WEBP.`)); };
    img.onload = () => {
      const k = Math.min(1, 1024 / Math.max(img.naturalWidth, img.naturalHeight)), c = document.createElement("canvas");
      c.width = Math.max(1, Math.round(img.naturalWidth * k));
      c.height = Math.max(1, Math.round(img.naturalHeight * k));
      const x = c.getContext("2d");
      x.fillStyle = "#fff";
      x.fillRect(0, 0, c.width, c.height);
      x.drawImage(img, 0, 0, c.width, c.height);
      URL.revokeObjectURL(url);
      ok({ nome: file.name, uri: c.toDataURL("image/jpeg", 0.88) });
    };
    img.src = url;
  });
}

/* ---------- Nuova storia ---------- */
let N = null;
function frase() {
  const o = (lista, v, f) => lista.map(p => h`<option value="${p.id}" ${se(p.id === v, "selected")}>${f(p)}</option>`);
  return h`<h2>Una nuova storia</h2><div class="frase">Io sarò <select name="io" data-c="nuovaStoria" aria-label="Chi interpreti">${o(S.identita, N.io, p => p.name)}</select><br>
    nel luogo chiamato <select name="lu" data-c="nuovaStoria" aria-label="Luogo"><option value="" ${se(!N.lu, "selected")}>ancora da decidere</option>${o(S.luoghi, N.lu, l => l.title)}</select><br>
    insieme a <span class="c">${visibili(S.personaggi).map(p => h`<button type="button" data-a="nCast" data-v="${p.id}" aria-pressed="${si(N.cast.includes(p.id))}">${nomeCorto(p.name)}</button>`)}</span><br>
    e l'atmosfera sarà <select name="st" data-c="nuovaStoria" aria-label="Atmosfera">${Object.entries(ATMOSFERE).map(([k, v]) => h`<option value="${k}" ${se(N.st === k, "selected")}>${v.n.toLowerCase()}</option>`)}</select>.</div>
    <label for="n-t">Titolo, se lo hai già</label><input id="n-t" name="t" data-i="nuovaStoria" value="${N.t}" placeholder="Senza titolo, per ora">
    ${!S.personaggi.length && h`<p class="nota">Prima serve almeno un personaggio: crealo dalla libreria.</p>`}
    <div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn" ${se(!N.cast.length, "disabled")}>Entra in scena</button></div>`;
}
export function nuovaStoria({ io, lu, c } = {}) {
  const l = luogo(lu), consigliati = l ? l.recommended_character_ids.filter(id => visibili(S.personaggi).some(p => p.id === id)) : [];
  N = {
    io: io || (S.identita.find(p => p.is_default) || S.identita[0] || {}).id || "", lu: lu || "",
    cast: c ? [c] : consigliati.length ? consigliati : visibili(S.personaggi).slice(0, 1).map(p => p.id),
    st: l ? atm(l.default_style) : "gotico", t: ""
  };
  finestra(frase(), {
    async invio() {
      const luogoScelto = luogo(N.lu);
      let s = await ponte.createStory({ title: N.t.trim() || (luogoScelto ? luogoScelto.title : "Senza titolo"), scenario_id: N.lu || null, user_persona_id: N.io || null, active_character_ids: N.cast });
      if (s.settings.literary_style !== N.st) s = await ponte.updateStorySettings(s.id, { literary_style: N.st });
      apriStoria(s);
      preferenze({ active_story_id: s.id }).catch(() => {});
      await vaiAStoria(s.id);
    }
  });
}

/* ---------- Schede ---------- */
const togli = (nome, lista, chiamata) => b => {
  const x = S[lista].find(p => p.id === b.dataset.v);
  chiudi();
  cancella(x.id, `${nome}: ${x.name || x.title}.`, async () => {
    await chiamata(x.id);
    S[lista] = S[lista].filter(p => p.id !== x.id);
  });
};
export const azioniSchede = {
  nuova(b) { nuovaStoria({ io: b.dataset.io, lu: b.dataset.l, c: b.dataset.c }); },
  nCast(b) {
    const v = b.dataset.v;
    N.cast = N.cast.includes(v) ? N.cast.filter(x => x !== v) : [...N.cast, v];
    ridisegnaFinestra(frase());
  },
  fotoVia(b) { V.file.splice(+b.dataset.i, 1); ridisegnaOcchi(); },
  async fotoFerma() { await ponte.cancelVisionExtraction(); },
  async fotoLeggi() {
    V.occupata = true;
    V.nota = "Guardo le immagini…";
    ridisegnaOcchi();
    try {
      const nome = ($("#c-name") || {}).value || "", r = await ponte.extractAppearanceFromImages(V.tipo, nome, V.file.map(f => f.uri)), a = $("#c-appearance");
      const nuovo = ((r && r.appearance) || "").trim();
      if (a && nuovo) a.value = a.value.trim() ? a.value.trim() + "\n\n" + nuovo : nuovo;
      V.nota = nuovo ? "Aspetto aggiunto qui sopra: rileggilo prima di salvare." : "Nessuna descrizione: prova con un'altra immagine.";
    } catch (e) { V.nota = ""; guaio(e); } finally {
      V.occupata = false;
      ridisegnaOcchi();
      caricaMotori().catch(() => {});
    }
  },
  scheda_personaggio(b) {
    const c = S.personaggi.find(p => p.id === b.dataset.v) || { tags: [], avatar_accent: TINTE[S.personaggi.length % TINTE.length] };
    finestra(h`<h2>${c.id ? c.name : "Un nuovo personaggio"}</h2>
      <div class="due-campi"><div>${campo("name", "Nome", c.name, { es: "Beatrice Rinaldi", primo: !c.id })}</div><div>${campo("subtitle", "Chi è, in poche parole", c.subtitle, { es: "Pittrice solitaria" })}</div></div>
      ${campo("personality", "Carattere", c.personality, { righe: 3 })}
      ${campo("appearance", "Aspetto", c.appearance, { righe: 3 })}${occhi("character")}
      ${campo("speech_style", "Come parla", c.speech_style, { es: "Italiano raffinato, pause calcolate" })}
      ${campo("boundaries", "I suoi limiti: che cosa non farebbe mai", c.boundaries, { es: "Non tradisce chi si fida di lei" })}
      ${campo("opening_message", "Come entra in scena", c.opening_message, { righe: 3, es: "*Chiuse l'ombrello.* «Sei in ritardo.»" })}
      <div class="due-campi"><div>${campo("tags", "Etichette", (c.tags || []).join(", "), { es: "Gotico, Venezia" })}</div><div><label for="c-tinta">Colore</label><input id="c-tinta" name="avatar_accent" type="color" value="${c.avatar_accent}"></div></div>
      ${pie(c.id && ["personaggioVia", c.id])}`, {
      larga: true,
      async invio(f) {
        const d = testi(f, "name", "subtitle", "personality", "appearance", "speech_style", "boundaries", "opening_message", "avatar_accent");
        if (!d.name) throw new Error("Come si chiama? Il nome è l'unico campo obbligatorio.");
        d.tags = String(f.get("tags")).split(",").map(x => x.trim()).filter(Boolean);
        await (c.id ? ponte.updateCharacter(c.id, d) : ponte.createCharacter(d));
        S.personaggi = await ponte.listCharacters();
        disegna();
        di(c.id ? "Scheda salvata." : `${d.name} fa parte della compagnia.`);
      }
    });
  },
  scheda_identita(b) {
    const p = S.identita.find(x => x.id === b.dataset.v) || { avatar_accent: "#8e8578", is_default: !S.identita.length };
    finestra(h`<h2>${p.id ? p.name : "Una nuova identità"}</h2><p class="nota">È chi interpreti tu. L'AI non parlerà e non agirà mai al suo posto.</p>
      ${campo("name", "Nome", p.name, { es: "Marco Bellavista", primo: !p.id })}
      ${campo("role_summary", "Chi è", p.role_summary, { righe: 2, es: "Investigatore rientrato in città dopo dieci anni" })}
      ${campo("appearance", "Aspetto", p.appearance, { righe: 3 })}${occhi("persona")}
      ${campo("notes", "Appunti per il Regista", p.notes)}
      <label for="c-tinta">Colore</label><input id="c-tinta" name="avatar_accent" type="color" value="${p.avatar_accent}">
      <label class="spunta"><input type="checkbox" name="is_default" ${se(p.is_default, "checked")}> Proponimi questa per le nuove storie</label>
      ${pie(p.id && S.identita.length > 1 && ["identitaVia", p.id])}`, {
      larga: true,
      async invio(f) {
        const d = { ...testi(f, "name", "role_summary", "appearance", "notes", "avatar_accent"), is_default: f.has("is_default") };
        if (!d.name) throw new Error("Come ti chiami? Il nome è l'unico campo obbligatorio.");
        await (p.id ? ponte.updatePersona(p.id, d) : ponte.createPersona(d));
        S.identita = await ponte.listPersonas();
        disegna();
      }
    });
  },
  scheda_luogo(b) {
    const l = S.luoghi.find(x => x.id === b.dataset.v) || { default_style: "gotico", recommended_character_ids: [] };
    finestra(h`<h2>${l.id ? l.title : "Un nuovo luogo"}</h2>
      ${campo("title", "Nome del luogo", l.title, { es: "Villa abbandonata sul lago", primo: !l.id })}
      ${campo("setting", "Dove siamo", l.setting, { righe: 3 })}
      ${campo("atmosphere", "Che aria tira", l.atmosphere, { es: "Camino acceso, pioggia sui vetri" })}
      ${campo("opening_premise", "Come comincia", l.opening_premise, { righe: 3 })}
      <label for="c-st">Atmosfera</label><select id="c-st" name="default_style">${Object.entries(ATMOSFERE).map(([k, v]) => h`<option value="${k}" ${se(atm(l.default_style) === k, "selected")}>${v.n}</option>`)}</select>
      <fieldset><legend>Chi ci si trova bene</legend>${visibili(S.personaggi).map(c => h`<label class="spunta"><input type="checkbox" name="cast" value="${c.id}" ${se(l.recommended_character_ids.includes(c.id), "checked")}> ${c.name}</label>`)}</fieldset>
      <label class="spunta"><input type="checkbox" name="default_explicit" ${se(l.default_explicit, "checked")}> Le storie qui cominciano in modalità esplicita</label>
      ${pie(l.id && ["luogoVia", l.id])}`, {
      larga: true,
      async invio(f) {
        const d = { ...testi(f, "title", "setting", "atmosphere", "opening_premise", "default_style"), default_explicit: f.has("default_explicit"), recommended_character_ids: f.getAll("cast") };
        if (!d.title) throw new Error("Dai un nome al luogo.");
        await (l.id ? ponte.updateScenario(l.id, d) : ponte.createScenario(d));
        S.luoghi = await ponte.listScenarios();
        disegna();
      }
    });
  },
  personaggioVia: togli("Personaggio tolto", "personaggi", id => ponte.deleteCharacter(id)),
  identitaVia: togli("Identità tolta", "identita", id => ponte.deletePersona(id)),
  luogoVia: togli("Luogo tolto", "luoghi", id => ponte.deleteScenario(id))
};
function leggiNuova(v, n) {
  N[n.name] = v;
  if (n.name === "lu") {
    const l = luogo(v);
    if (l) {
      N.st = atm(l.default_style);
      const c = l.recommended_character_ids.filter(id => visibili(S.personaggi).some(p => p.id === id));
      if (c.length) N.cast = c;
    }
  }
  if (n.nodeName === "SELECT") ridisegnaFinestra(frase());
}
export const cambiSchede = {
  nuovaStoria: leggiNuova,
  async foto(_, n) {
    const scelti = [...n.files].slice(0, 4 - V.file.length);
    if (n.files.length > scelti.length) di("Al massimo quattro immagini per volta.");
    n.value = "";
    for (const f of scelti) try { V.file.push(await riduci(f)); } catch (e) { guaio(e); }
    ridisegnaOcchi();
  }
};
