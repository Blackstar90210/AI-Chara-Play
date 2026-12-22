/* Stato del programma: che cosa è aperto, che cosa sta succedendo, che cosa è stato caricato. */
import { ponte, errore, pulisciErrore, versione } from "./base.js";

export const S = {
  vista: "libreria", scheda: "scena", lib: "storie", cerca: "", taccuino: false,
  info: null, migrazione: null, runtime: null, modelli: [], agg: null, lan: null, copie: null, copieTutte: false,
  pref: { theme: "dark", font_family: "serif", font_size_px: 18, active_story_id: null },
  identita: [], personaggi: [], luoghi: [], storie: [], storia: null,
  modo: "parlo", penne: {}, ed: null, mostra: 60,
  vivo: {}, att: {}, nota: {}, vista_max: false, sipario: false,
  avvio: { actor: false, director: false }, attivo: "", prova: false,
  scarica: {}, motore: null, pacco: null, zip: null, cercaAgg: false, applica: "",
  file: { percorso: "", visivo: "", ruolo: "actor", nome: "" },
  porta: "8780", pin: "", occupato: new Set(), nascosti: new Set()
};

const PROVA = "acp_v2_simulation_mode";
try { S.prova = localStorage.getItem(PROVA) === "true"; } catch { /* preferenza facoltativa */ }
export function mettiProva(v) {
  S.prova = !!v;
  try { localStorage.setItem(PROVA, String(S.prova)); } catch { /* preferenza facoltativa */ }
}

/* ---------- Letture comode ---------- */
export const dual = () => (S.info && S.info.dual_ai) || {};
// "updating": il Regista è acceso e sta prendendo appunti, si può continuare a scrivere.
export const pronta = ruolo => ["ready", "updating"].includes(dual()[ruolo + "_status"]);
export const pronti = () => S.prova || (pronta("actor") && pronta("director"));
export const siSveglia = ruolo => S.avvio[ruolo] || dual()[ruolo + "_status"] === "starting";
export const visibili = lista => (lista || []).filter(x => !S.nascosti.has(x.id));
export const personaggio = id => S.personaggi.find(p => p.id === id);
export const identita = id => S.identita.find(p => p.id === id);
export const luogo = id => S.luoghi.find(l => l.id === id);
export const cast = s => (s.active_character_ids || []).map(personaggio).filter(Boolean);
export const vivoQui = () => (S.storia && S.vivo[S.storia.id]) || null;
export const occupataQui = () => !!(S.storia && (S.vivo[S.storia.id] || S.att[S.storia.id]));
/* Ogni storia tiene la propria bozza: passando da una all'altra non si perde niente. */
export function penna(id = S.storia && S.storia.id) {
  return S.penne[id] || (S.penne[id] = { pezzi: [], bozza: "", mira: "" });
}
export const testo = m => {
  const v = vivoQui();
  if (v && v.id === m.id) return v.testo;
  return (m.variants && m.variants[m.active_variant]) || "";
};
export const novita = () => !!(S.agg && (S.agg.update_available || S.agg.status === "update_available"));

/* ---------- Disegno: chi cambia lo stato chiama disegna() ---------- */
/* Un solo disegno per fotogramma. Se la finestra è coperta i fotogrammi si fermano: ci pensa il timer. */
export function presto(f) {
  let r = 0, t = 0;
  const via = () => { cancelAnimationFrame(r); clearTimeout(t); r = t = 0; };
  const va = () => { via(); f(); };
  return subito => {
    if (subito) va();
    else if (!t) {
      r = requestAnimationFrame(va);
      t = setTimeout(va, 90);
    }
  };
}
let pittore = () => {};
export const affidaDisegno = f => { pittore = f; };
export const disegna = presto(() => pittore());

/* ---------- Avvisi, con Annulla ---------- */
export const avviso = { testo: "", annulla: null, timer: 0 };
export function di(testo, annulla) {
  clearTimeout(avviso.timer);
  Object.assign(avviso, { testo: pulisciErrore(testo), annulla: annulla || null });
  avviso.timer = setTimeout(() => { avviso.testo = ""; disegna(); }, annulla ? 9000 : Math.min(9000, 3200 + avviso.testo.length * 35));
  disegna();
}
export const guaio = e => di(errore(e));

/* Le cancellazioni aspettano qualche secondo: finché c'è «Annulla» non è stato tolto niente davvero. */
const inAttesa = new Map();
export function cancella(id, testoAvviso, esegui) {
  S.nascosti.add(id);
  const fai = async () => {
    if (!inAttesa.has(id)) return;
    clearTimeout(inAttesa.get(id).t);
    inAttesa.delete(id);
    try { await esegui(); } catch (e) { guaio(e); }
    S.nascosti.delete(id);
    disegna();
  };
  inAttesa.set(id, { fai, t: setTimeout(fai, 9000) });
  di(testoAvviso, () => {
    clearTimeout(inAttesa.get(id) && inAttesa.get(id).t);
    inAttesa.delete(id);
    S.nascosti.delete(id);
    disegna();
  });
}
export const concludiCancellazioni = () => Promise.all([...inAttesa.values()].map(x => x.fai()));

/* ---------- Caricamento ---------- */
let giro = 0;
export function apriStoria(s) {
  if (!s) return;
  S.storia = s;
  const i = S.storie.findIndex(x => x.id === s.id);
  const scheda = { ...s, messages: s.messages.slice(-1), message_count: s.messages.length };
  if (i < 0) S.storie.unshift(scheda);
  else S.storie[i] = scheda;
}
export async function ricaricaStoria(id = S.storia && S.storia.id) {
  if (!id) return;
  const mio = ++giro, s = await ponte.getStory(id);
  if (mio === giro && S.storia && S.storia.id === id) apriStoria(s);
  disegna();
}
export async function ricaricaElenco() {
  S.storie = await ponte.listStories();
  disegna();
}
export async function caricaMotori() {
  const [i, r, m] = await Promise.all([
    ponte.getAppInfo(),
    ponte.getRuntimeStatus().catch(() => S.runtime),
    ponte.listModelsCatalog().catch(() => S.modelli)
  ]);
  S.info = i || S.info;
  S.runtime = r;
  S.modelli = m || [];
  disegna();
}
export async function caricaTutto() {
  const [info, migr, pref, ident, pers, luoghi, storie] = await Promise.all([
    ponte.getAppInfo(), ponte.getMigrationStatus(), ponte.getPreferences(),
    ponte.listPersonas(), ponte.listCharacters(), ponte.listScenarios(), ponte.listStories()
  ]);
  Object.assign(S, { info, migrazione: migr, pref: pref || S.pref, identita: ident, personaggi: pers, luoghi, storie });
  const voluta = S.pref.active_story_id, id = (storie.find(s => s.id === voluta) || storie[0] || {}).id;
  S.storia = id ? await ponte.getStory(id) : null;
  disegna();
  caricaMotori().catch(() => {});
  ponte.getLanStatus().then(l => { S.lan = l; S.porta = String(l.manual_port || 8780); disegna(); }).catch(() => {});
  ponte.getUpdatesStatus().then(a => { S.agg = a; disegna(); }).catch(() => {});
  caricaCopie().catch(() => {});
}
export async function caricaCopie() {
  S.copie = await ponte.listBackups();
  disegna();
}
export async function preferenze(p) {
  S.pref = { ...S.pref, ...p };
  disegna();
  S.pref = await ponte.updatePreferences(p);
  disegna();
}
export async function regola(patch, messaggio) {
  const s = await ponte.updateStorySettings(S.storia.id, patch);
  apriStoria(s);
  if (messaggio) di(messaggio);
  disegna();
}
export const versioneApp = () => versione(S.info && S.info.version);
