/* Ascolta il motore: testo che arriva, lavoro del Regista, scaricamenti, telefono. */
import { ponte, errore } from "./base.js";
import { S, disegna, di, dual, ricaricaStoria, ricaricaElenco, caricaMotori, presto } from "./stato.js";
import { scriviVivo } from "./scena.js";
import { aggiornaAspetto } from "./schede.js";

const mia = id => S.storia && S.storia.id === id;
const FRASI = {
  checking: "Il Regista ricontrolla la scena…",
  event_planning: "Il Regista prepara un colpo di scena…",
  updating: "Il Regista aggiorna il taccuino…",
  lore_extracting: "Il Regista prende nota…",
  empty_retry: "Non è uscito nulla, ci riprova…",
  language_retry: "È scappato qualcosa in inglese, si corregge…"
};
const crescita = presto(scriviVivo);

function inizio(id, p) {
  const m = p.message && typeof p.message === "object" ? p.message : null, mid = p.message_id || (m && m.id);
  S.vivo[id] = { id: mid, testo: "" };
  delete S.att[id];
  delete S.nota[id];
  if (mia(id)) {
    const lista = S.storia.messages, c = lista.find(x => x.id === mid), v = p.variant_index ?? (m ? m.active_variant : 0);
    if (c) {
      while (c.variants.length <= v) c.variants.push("");
      c.active_variant = v;
      c.interrupted = false;
    } else {
      const chi = S.personaggi.find(x => x.id === p.speaker_id) || {};
      lista.push(m || { id: mid, role: "assistant", speaker_id: p.speaker_id, speaker_name: p.speaker_name, avatar_accent: chi.avatar_accent || "", active_variant: 0, variants: [""], timestamp: "" });
      /* Il turno può essere partito dal telefono: si rilegge la storia per avere anche la battuta che lo precede. */
      ricaricaStoria(id).catch(() => {});
    }
  }
  disegna();
}
function parola(id, p) {
  const v = S.vivo[id] || (S.vivo[id] = { id: p.message_id, testo: "" });
  if (p.full_text != null) v.testo = p.full_text;
  else v.testo += p.token ?? p.delta ?? "";
  if (v.testo && S.nota[id]) { delete S.nota[id]; disegna(); }
  if (mia(id)) crescita();
}
async function fine(id) {
  const v = S.vivo[id];
  delete S.att[id];
  delete S.nota[id];
  if (mia(id)) {
    /* Si tiene in pagina quanto è arrivato finché non torna la versione salvata. */
    const m = v && S.storia.messages.find(x => x.id === v.id);
    if (m) m.variants[m.active_variant] = v.testo;
    delete S.vivo[id];
    await ricaricaStoria(id).catch(() => {});
  } else delete S.vivo[id];
  disegna();
  ricaricaElenco().catch(() => {});
}
function regista(id, p) {
  if (p.status === "ready" || p.status === "error" || p.status === "event_triggered") delete S.nota[id];
  else if (FRASI[p.status]) S.nota[id] = FRASI[p.status];
  if (p.status === "lore_auto_saved" && mia(id)) di(`Nuovo ricordo nel taccuino: ${p.lore_event_title || "voce aggiunta"}.`);
  if (p.status === "error" && (typeof p.message === "string" || p.error)) di("Il Regista: " + errore(p.message || p.error));
  if (p.memory_updated || p.status === "lore_auto_saved") ricaricaStoria().catch(() => {});
  disegna();
}
function racconto(p) {
  const id = p.story_id, tipo = p.event || p.type;
  if (tipo === "message_start") inizio(id, p);
  else if (tipo === "token") parola(id, p);
  else if (tipo === "message_done") fine(id);
  else if (tipo === "director_status") regista(id, p);
  else if (tipo === "error") {
    delete S.att[id];
    delete S.nota[id];
    di(typeof p.message === "string" ? p.message : errore(p.error));
    disegna();
  }
}
const FINITI = ["completed", "installed", "cancelled", "error"];

export async function ascolta() {
  await ponte.onEvent("chat_stream_event", p => p && racconto(p));
  await ponte.onEvent("ai_status_changed", p => {
    if (!p) return;
    const prima = { ...dual() };
    S.info = { ...(S.info || {}), dual_ai: p };
    for (const [r, n] of [["actor", "L'Attore è pronto."], ["director", "Il Regista è pronto."]]) {
      if (p[r + "_status"] === "ready" && prima[r + "_status"] && !["ready", "updating"].includes(prima[r + "_status"]) && !S.avvio[r]) di(n);
    }
    disegna();
  });
  await ponte.onEvent("model_download_progress", p => {
    if (!p || !p.model_id) return;
    if (FINITI.includes(p.status)) {
      delete S.scarica[p.model_id];
      caricaMotori().catch(() => {});
      if (p.status === "error") di(p.message || "Il modello non si è scaricato. Quello che è arrivato resta: riprova e riparte da lì.");
      else if (p.status !== "cancelled") di("Modello scaricato e verificato.");
    } else S.scarica[p.model_id] = p;
    disegna();
  });
  await ponte.onEvent("runtime_install_progress", p => {
    if (!p) return;
    S.motore = FINITI.includes(p.status) ? null : p;
    if (!S.motore) {
      di(p.status === "completed" ? "Il motore è pronto." : p.message || "Il motore non si è installato.");
      caricaMotori().catch(() => {});
    }
    disegna();
  });
  await ponte.onEvent("update_download_progress", p => {
    if (!p) return;
    S.pacco = p.status === "cancelled" || p.status === "error" ? null : { ...(S.pacco || {}), ...p };
    if (p.status === "error") di(p.message || "L'aggiornamento non si è scaricato.");
    if (p.status === "ready") di("Aggiornamento scaricato e verificato: si installa da Quinte.");
    disegna();
  });
  await ponte.onEvent("vision_extraction_progress", p => p && aggiornaAspetto(p.message));
  await ponte.onEvent("lan_state_changed", p => { if (p) { S.lan = p; disegna(); } });
  await ponte.onEvent("stories_changed", p => {
    ricaricaElenco().then(() => {
      if (!S.storia || S.nascosti.has(S.storia.id) || S.storie.some(s => s.id === S.storia.id)) return;
      /* Cancellata dal telefono, o assente nella copia appena ripristinata. */
      di(`«${S.storia.title}» non c'è più.`);
      Object.assign(S, { storia: null, ed: null, taccuino: false });
      if (S.vista === "scena") S.vista = "libreria";
      disegna();
    }).catch(() => {});
    if (p && mia(p.story_id) && !S.vivo[p.story_id]) ricaricaStoria(p.story_id).catch(() => {});
  });
}
