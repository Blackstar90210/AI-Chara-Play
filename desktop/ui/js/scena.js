/* La Scena: la pagina che si legge e la penna con cui si scrive. */
import { $, $$, h, se, si, narrato, morfa, ponte, fermo, nomeCorto, quanti, errore } from "./base.js";
import { fondale, ritratto } from "./arte.js";
import { S, dual, pronti, pronta, siSveglia, penna, testo, cast, luogo, vivoQui, occupataQui,
  disegna, di, guaio, apriStoria, ricaricaStoria, ricaricaElenco, mettiProva, caricaMotori, preferenze } from "./stato.js";
import { vistaTaccuino } from "./taccuino.js";

const chiE = m => ({ id: m.speaker_id, name: m.speaker_name, avatar_accent: m.avatar_accent });

/* ---------- Pagina ---------- */
function turno(m, i, tot) {
  const io = m.role === "user", v = vivoQui(), scrive = v && v.id === m.id, ultimo = i === tot - 1;
  const n = (m.variants || []).length, a = m.active_variant || 0, fermo_ = occupataQui(), muto = fermo_ || !pronti();
  let corpo;
  if (S.ed && S.ed.id === m.id) {
    corpo = h`<div class="ed"><textarea id="ed" aria-label="Modifica il testo">${S.ed.testo}</textarea><p class="nota">*azione*, «battuta», ((pensiero che vedi solo tu))</p><div class="pie"><button class="btn2" data-a="edNo">Annulla</button><button class="btn" data-a="edSi">Salva</button></div></div>`;
  } else {
    corpo = h`<div class="txt ${scrive ? "vivo" : ""}" id="x-${m.id}">${scrive ? h`<div data-f="vivo"></div>` : narrato(testo(m))}</div>
      ${m.interrupted && ultimo && !scrive && h`<p class="taglio">Si è interrotto qui. Quello che c'era è rimasto. <button class="lnk" data-a="continua" ${se(muto, "disabled")}><u>Fai continuare</u></button></p>`}
      ${!scrive && h`<div class="str">
        ${!io && n > 1 && h`<span class="var"><button data-a="variante" data-m="${m.id}" data-v="${a - 1}" aria-label="Versione precedente" ${se(a === 0 || fermo_, "disabled")}>‹</button>${a + 1} di ${n}<button data-a="variante" data-m="${m.id}" data-v="${a + 1}" aria-label="Versione successiva" ${se(a >= n - 1 || fermo_, "disabled")}>›</button></span>`}
        ${!io && h`<button data-a="riscrivi" data-m="${m.id}" ${se(muto, "disabled")}>Riscrivi</button>`}
        <button data-a="ed" data-m="${m.id}" ${se(fermo_, "disabled")}>Modifica</button>
        <button data-a="annota" data-m="${m.id}" ${se(muto, "disabled")} title="Il Regista ne fa un ricordo">Annota</button>
        ${!ultimo && h`<button data-a="torna" data-m="${m.id}" ${se(fermo_, "disabled")}>Torna qui</button>`}
      </div>`}`;
  }
  return h`<article class="turno ${io ? "me" : ""} ${ultimo ? "ult" : ""}" id="t-${m.id}" data-tocca>${m.event_title && h`<div class="evento">Colpo di scena: ${m.event_title}</div>`}<div class="chi">${ritratto(chiE(m))}<b>${nomeCorto(m.speaker_name)}</b></div><div class="corpo">${corpo}</div></article>`;
}
function pagina(s) {
  const ms = s.messages || [], att = S.att[s.id] || S.nota[s.id] || "", libero = !occupataQui();
  if (!ms.length) {
    const c = cast(s)[0];
    return h`<div class="vuota"><h2>La scena è pronta. Chi comincia?</h2><p>Scrivi tu la prima azione qui sotto${c && h`, oppure lascia che sia ${nomeCorto(c.name)} ad aprire`}.</p>${c && h`<button class="btn" data-a="apre" ${se(!pronti() || !libero, "disabled")}>Comincia ${nomeCorto(c.name)}</button>`}</div><p class="attesa" role="status">${att}</p>`;
  }
  const da = Math.max(0, ms.length - S.mostra), ult = ms.at(-1);
  return h`${da > 0 && h`<p class="prima"><button class="btn2" data-a="prima">Mostra i turni precedenti (${da})</button></p>`}
    ${ms.slice(da).map((m, i) => turno(m, da + i, ms.length))}
    ${ult.role === "user" && libero && h`<p class="taglio sotto">Nessuno ha ancora risposto. <button class="lnk" data-a="continua" ${se(!pronti(), "disabled")}><u>Fai rispondere</u></button></p>`}
    <p class="attesa" role="status">${att}</p>`;
}

/* ---------- Penna ---------- */
export const MODI = {
  parlo: ["Parlo", "Che cosa dici?", "«", "»"],
  agisco: ["Agisco", "Che cosa fai?", "*", "*"],
  penso: ["Penso", "Che cosa pensi? Lo vedrai solo tu.", "((", "))"]
};
/* Il programma aggiunge i simboli solo all'invio: la casella mostra già il risultato. */
const aggiunge = (modo, x) => modo === "penso" || !/[«»*]|\(\(/.test(x);
const veste = (modo, x) => (aggiunge(modo, x) ? modo : "");
function specchio(modo, x) {
  const virgolette = veste(modo, x) === "parlo";
  return h`${(x || MODI[modo][1]).split("\n").map(r => virgolette && r.trim() ? h`<div><b>«</b>${r}<i>»</i></div>` : h`<div>${r || "\u200b"}</div>`)}`;
}
export function aggiornaCampo(n) {
  const casella = n.closest(".casella");
  casella.dataset.veste = veste(S.modo, n.value);
  morfa($("#specchio"), specchio(S.modo, n.value));
  if (n.selectionEnd === n.value.length) casella.scrollTop = casella.scrollHeight;
}
function vestito(modo, x) {
  const righe = x.split(/\n+/).map(r => r.trim()).filter(Boolean);
  if (modo === "penso") {
    /* Un pensiero non deve mai chiudersi a metà e finire all'AI: parentesi doppie o spaiate diventano quadre. */
    let x1 = righe.join(" "), n = 0, pari = !/\(\(|\)\)/.test(x1);
    for (const c of x1) { if (c === "(") n++; else if (c === ")" && --n < 0) pari = false; }
    if (!pari || n) x1 = x1.replace(/\(/g, "[").replace(/\)/g, "]");
    return "((" + x1 + "))";
  }
  if (!aggiunge(modo, x)) return righe.join("\n");
  const [, , a, b] = MODI[modo];
  return righe.map(r => a + r + b).join("\n");
}
function chiuso(s) {
  const d = dual(), sveglia = siSveglia("actor") || siSveglia("director"), p = penna(s.id);
  const salvo = !!(p.bozza || p.pezzi.length) && h` Quello che hai scritto resta qui, finché non chiudi il programma.`;
  const prova = h`<button class="lnk" data-a="prova"><u>Prova senza AI</u></button>`;
  if (sveglia) {
    return h`<div class="chiuso"><div><b>La compagnia si sta preparando</b><p>${siSveglia("actor") ? "L'Attore entra in camerino. La prima volta può volerci un minuto." : "Il Regista rilegge gli appunti."}${salvo}</p></div><progress aria-label="Avvio dei motori"></progress></div>`;
  }
  const senzaMotore = S.runtime && !(S.runtime.cuda_ready && S.runtime.cpu_ready);
  const senzaModelli = !d.actor_model_id || !d.director_model_id;
  if (senzaMotore || senzaModelli) {
    return h`<div class="chiuso"><div><b>Manca ancora qualcosa per cominciare</b><p>${senzaMotore ? "Va scaricato il motore che fa funzionare le AI." : !d.actor_model_id ? "Va scelto un modello per l'Attore." : "Va scelto un modello per il Regista."}${salvo}</p></div>${prova}<button class="btn" data-a="vai" data-v="quinte">Vai dietro le quinte</button></div>`;
  }
  const guasto = ["actor", "director"].filter(r => d[r + "_status"] === "error").map(r => d[r + "_status_message"]).find(Boolean);
  return h`<div class="chiuso"><div><b>${guasto ? "Un motore non è partito" : "Il sipario è chiuso"}</b><p>${guasto || "Per proseguire la storia servono Attore e Regista."}${salvo}</p></div>${prova}<button class="btn" data-a="alza">${guasto ? "Riprova" : "Alza il sipario"}</button></div>`;
}
function vistaPenna(s) {
  if (!pronti()) return chiuso(s);
  const p = penna(s.id), compagni = cast(s), oc = occupataQui();
  const ricordi = (s.lorebook || []).some(e => e.enabled);
  return h`<div class="opz"><div class="modi" role="group" aria-label="Che cosa stai scrivendo">${Object.entries(MODI).map(([k, m], i) => h`<button data-a="modo" data-v="${k}" class="${k === "agisco" ? "f" : ""}" aria-pressed="${si(S.modo === k)}" title="Ctrl+${i + 1}">${m[0]}</button>`)}</div>
    <div class="risp" role="group" aria-label="Chi risponde"><span>Risponde</span>${compagni.length > 1 && h`<button class="t" data-a="mira" data-v="" aria-pressed="${si(!p.mira)}">chi vuole</button>`}${compagni.map(c => h`<button data-a="mira" data-v="${c.id}" aria-pressed="${si(p.mira === c.id || compagni.length === 1)}">${ritratto(c)}${nomeCorto(c.name)}</button>`)}</div>
    <button class="colpo" data-a="colpo" ${se(oc || !s.messages.length || !ricordi, "disabled")} title="${ricordi ? "Il Regista fa accadere qualcosa, partendo dai ricordi" : "Serve almeno un ricordo attivo nel taccuino"}">Colpo di scena</button></div>
    ${S.prova && h`<p class="taglio">Prova senza AI: le risposte sono finte. <button class="lnk" data-a="provaNo"><u>Torna alle AI vere</u></button></p>`}
    <div class="pezzi">${p.pezzi.map(([m, x], i) => h`<button data-a="ripesca" data-i="${i}" title="Riprendi per correggere">${narrato(vestito(m, x))}</button>`)}</div>
    <div class="scrivi"><div class="casella" data-veste="${veste(S.modo, p.bozza)}"><div class="strati"><div class="specchio" id="specchio" aria-hidden="true">${specchio(S.modo, p.bozza)}</div><textarea id="scr" rows="2" aria-label="${MODI[S.modo][1]}" placeholder="${MODI[S.modo][1]}">${p.bozza}</textarea></div></div>${oc
      ? h`<button class="btn" data-a="ferma" ${se(!vivoQui() && S.att[s.id] === "Interrompo…", "disabled")}>Ferma</button>`
      : h`<button class="btn" data-a="invia">In scena</button>`}</div>`;
}

/* ---------- Vista ---------- */
export function vistaScena() {
  const s = S.storia;
  if (!s) return h`<main class="vuotoTotale"><div><h1>Nessuna storia aperta</h1><p>Scegline una in libreria, o comincia da capo.</p><button class="chiaro" data-a="nuova">Comincia una nuova storia</button></div></main>`;
  const l = luogo(s.scenario_id);
  return h`<main class="scena"><section class="palco" aria-label="La storia"><div class="rullo" id="rullo" tabindex="-1"><div class="quadro">${fondale(s.settings.literary_style)}<div class="tit"><h1>${s.title}</h1><p>${l ? l.title : "Scena libera"}</p></div></div><div class="carta" id="carta">${pagina(s)}</div></div><div class="penna" id="penna">${vistaPenna(s)}</div></section>
    <aside class="tacc ${S.taccuino ? "su" : ""}" id="tacc" aria-label="Taccuino di regia">${vistaTaccuino(s)}</aside></main>`;
}

/* Mentre il testo arriva si aggiorna solo il paragrafo che cresce. */
let segue = true, ultimaStoria = "";
export function scriviVivo() {
  const v = vivoQui();
  if (!v) return;
  const n = $("#x-" + CSS.escape(v.id) + " > [data-f]");
  if (!n) return;
  morfa(n, h`${narrato(v.testo, true)}`);
  const u = n.lastElementChild;
  $$(".cur", n).forEach(x => x !== u && x.classList.remove("cur"));
  if (u) u.classList.add("cur");
  if (segue) fondo();
}
export function fondo() {
  const r = $("#rullo");
  if (r) r.scrollTop = r.scrollHeight;
}
export const segui = () => { segue = true; };
export function dopoScena() {
  const r = $("#rullo");
  if (!r) { ultimaStoria = ""; return; }
  $(".palco").style.setProperty("--sb", r.offsetWidth - r.clientWidth + "px");
  if (!r.ascolta) {
    r.ascolta = true;
    r.addEventListener("scroll", () => { segue = r.scrollHeight - r.scrollTop - r.clientHeight < 120; }, { passive: true });
  }
  scriviVivo();
  if (S.storia.id !== ultimaStoria) {
    ultimaStoria = S.storia.id;
    segue = true;
  }
  if (segue && !S.ed) fondo();
}

/* ---------- Azioni ---------- */
const scr = () => { const n = $("#scr"); if (n) { n.focus(); n.setSelectionRange(n.value.length, n.value.length); } };
const sid = () => S.storia.id;
export function att(id, x) {
  if (x) S.att[id] = x;
  else delete S.att[id];
  disegna();
}
/* Avvia un turno dell'AI: se qualcosa va storto lo stato torna libero e l'errore si vede. */
async function recita(frase, chiamata) {
  const id = sid();
  if (S.vivo[id] || S.att[id]) return null;
  segue = true;
  att(id, frase);
  try {
    const r = await chiamata(id);
    if (r && r.story && S.storia && S.storia.id === id) apriStoria(r.story);
    disegna();
    return r || {};
  } catch (e) {
    att(id, "");
    await ricaricaStoria(id).catch(() => {});
    throw e;
  }
}
export async function sveglia(ruoli) {
  const daFare = ruoli.filter(r => !pronta(r) && !siSveglia(r));
  daFare.forEach(r => { S.avvio[r] = true; });
  disegna();
  const esiti = await Promise.allSettled(daFare.map(async r => {
    try {
      if (r === "director" && !dual().director_enabled) await ponte.setDirectorEnabled(true);
      const x = await ponte.startAiRole(r);
      if (x && x.status && x.status !== "ready" && x.status !== "starting") throw new Error(x.status_message || "Il motore non è partito.");
    } finally { S.avvio[r] = false; }
  }));
  await caricaMotori().catch(() => {});
  const no = esiti.find(e => e.status === "rejected");
  if (no) guaio(no.reason);
  else if (S.vista === "scena" && pronti()) scr();
}
export function cambiaModo(m) {
  const p = penna(), x = p.bozza.trim();
  if (m !== S.modo) {
    if (x) p.pezzi.push([S.modo, x]);
    p.bozza = "";
    S.modo = m;
  }
  disegna(true);
  scr();
}
/* Due storie aperte in fretta: vale l'ultimo tocco, non l'ultima risposta. */
let ultimoTocco = 0;
export async function vaiAStoria(id) {
  const mio = ++ultimoTocco;
  if (!S.storia || S.storia.id !== id) {
    const s = await ponte.getStory(id);
    if (mio !== ultimoTocco) return;
    S.storia = s;
    S.mostra = 60;
    preferenze({ active_story_id: id }).catch(() => {});
  }
  S.ed = null;
  S.taccuino = false;
  S.vista = "scena";
  segue = true;
  ultimaStoria = "";
  disegna();
}

export const azioniScena = {
  vai(b) { S.vista = b.dataset.v; S.taccuino = false; ultimaStoria = ""; disegna(); },
  modo(b) { cambiaModo(b.dataset.v); },
  mira(b) { penna().mira = b.dataset.v; disegna(); },
  ripesca(b) {
    const p = penna(), [m, x] = p.pezzi.splice(+b.dataset.i, 1)[0], ora = p.bozza.trim();
    if (ora) p.pezzi.push([S.modo, ora]);
    S.modo = m;
    p.bozza = x;
    disegna(true);
    scr();
  },
  async invia() {
    const p = penna(), prima = { pezzi: p.pezzi, bozza: p.bozza };
    if (occupataQui() || !pronti()) return;
    const pezzi = p.bozza.trim() ? [...p.pezzi, [S.modo, p.bozza.trim()]] : p.pezzi;
    if (!pezzi.length) { scr(); return; }
    if (!cast(S.storia).length) { di("Fai entrare almeno un personaggio dal taccuino."); return; }
    const mira = cast(S.storia).some(c => c.id === p.mira) ? p.mira : null;
    p.pezzi = [];
    p.bozza = "";
    try {
      await recita("La scena si prepara…", id => ponte.sendChatMessage(id, {
        content: pezzi.map(([m, x]) => vestito(m, x)).join("\n"),
        user_persona_id: S.storia.user_persona_id, target_character_id: mira, use_simulation: S.prova
      }));
    } catch (e) {
      Object.assign(p, prima);
      throw e;
    }
    scr();
  },
  async apre() { const c = cast(S.storia)[0]; await recita("Si alza il sipario…", id => ponte.startStoryWithAi(id, c && c.id, S.prova)); },
  async colpo() { await recita("Il Regista prepara un colpo di scena…", id => ponte.triggerLoreEvent(id, penna().mira || null, S.prova)); },
  async riscrivi(b) { await recita("Riscrive la battuta…", id => ponte.regenerateChatVariant(id, b.dataset.m, S.prova)); },
  async continua() { await recita("Riprende da qui…", id => ponte.continueStory(id, penna().mira || null, S.prova)); },
  async ferma() {
    const id = sid();
    if (!S.vivo[id]) att(id, "Interrompo…");
    await ponte.stopGeneration(id);
    setTimeout(() => { if (!S.vivo[id] && S.att[id] === "Interrompo…") { att(id, ""); ricaricaStoria(id).catch(() => {}); } }, 1500);
  },
  alza() { return sveglia(["actor", "director"]); },
  prova() { mettiProva(true); disegna(true); scr(); },
  provaNo() { mettiProva(false); disegna(); },
  async variante(b) {
    await ponte.setMessageVariant(sid(), b.dataset.m, +b.dataset.v);
    await ricaricaStoria();
  },
  ed(b) {
    const m = S.storia.messages.find(x => x.id === b.dataset.m);
    S.ed = { id: m.id, testo: testo(m) };
    segue = false;
    disegna(true);
    $("#ed").focus();
  },
  edNo() { S.ed = null; disegna(); },
  async edSi() {
    const { id, testo: x } = S.ed;
    if (!x.trim()) { di("Il testo non può restare vuoto. Per togliere un turno usa «Torna qui» su quello prima."); return; }
    await ponte.editMessage(sid(), id, x.trim());
    S.ed = null;
    await ricaricaStoria();
  },
  async annota(b) {
    const id = sid();
    att(id, "Il Regista prende nota…");
    try {
      const v = await ponte.extractLorebookFromMessage(id, b.dataset.m, S.prova);
      S.scheda = "ricordi";
      await ricaricaStoria(id);
      di(`Annotato nel taccuino: ${v && v.title ? v.title : "nuovo ricordo"}.`);
    } finally { att(id, ""); }
  },
  async torna(b) {
    const id = sid(), r = await ponte.rewindStory(id, b.dataset.m);
    if (S.storia && S.storia.id === id) apriStoria(r.story);
    segue = true;
    const via = [quanti(r.removed_messages, "turno", "turni"), r.removed_memories ? quanti(r.removed_memories, "ricordo", "ricordi") : ""].filter(Boolean).join(" e ");
    di(`Tolti ${via}.${r.memory_restored ? " Il taccuino è tornato a quel momento." : ""}`, async () => {
      try {
        const s = await ponte.undoRewind(id);
        if (S.storia && S.storia.id === id) apriStoria(s);
        segue = true;
        di("Tutto è tornato com'era.");
      } catch (e) { di(errore(e)); }
    });
    ricaricaElenco().catch(() => {});
  },
  prima() { S.mostra += 100; segue = false; const r = $("#rullo"), y = r.scrollHeight - r.scrollTop; disegna(true); r.scrollTop = r.scrollHeight - y; },
  salta(b) {
    const i = S.storia.messages.findIndex(m => m.id === b.dataset.m);
    if (i < 0) return;
    S.mostra = Math.max(S.mostra, S.storia.messages.length - i + 2);
    S.taccuino = false;
    segue = false;
    disegna(true);
    const n = $("#t-" + CSS.escape(b.dataset.m));
    n.scrollIntoView({ block: "center", behavior: fermo.matches ? "auto" : "smooth" });
    n.classList.add("lampo");
    setTimeout(() => n.classList.remove("lampo"), 1600);
  }
};

