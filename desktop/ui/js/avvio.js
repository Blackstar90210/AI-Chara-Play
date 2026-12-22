/* Mette insieme il salotto: disegna la pagina, ascolta clic e tasti, carica la libreria. */
import { $, $$, h, se, si, grezzo, morfa, ponte, conSegni, fermo } from "./base.js";
import { atm, riempi } from "./arte.js";
import { S, affidaDisegno, disegna, avviso, guaio, pronti, siSveglia, penna, caricaTutto, novita, mettiProva, concludiCancellazioni } from "./stato.js";
import { finestraAperta, chiudi, preparaFinestre, sipario } from "./finestre.js";
import { vistaScena, dopoScena, azioniScena, cambiaModo, aggiornaCampo, MODI } from "./scena.js";
import { azioniTaccuino, cambiTaccuino } from "./taccuino.js";
import { vistaLibreria, azioniLibreria, cambiLibreria } from "./libreria.js";
import { azioniSchede, cambiSchede } from "./schede.js";
import { vistaQuinte, dopoQuinte, azioniQuinte, cambiQuinte } from "./quinte.js";
import { ascolta } from "./eventi.js";

const VISTE = { libreria: vistaLibreria, scena: vistaScena, quinte: vistaQuinte };
const LOGO = grezzo('<svg class="logo" viewBox="0 0 26 26" fill="none" stroke="var(--glow)" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true" data-tauri-drag-region><path d="M4 23C7 14 13 5 23 3c-1 9-7 15-15 17z"/><path d="M4 23 16 10"/></svg>');
const TENDA = grezzo('<svg width="19" height="19" viewBox="0 0 19 19" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path d="M1.5 2h16M3 2v15q5-4 5-15M16 2v15q-5-4-5-15"/></svg>');
const segno = d => grezzo(`<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" aria-hidden="true"><path d="${d}"/></svg>`);

function barra() {
  const ok = pronti(), su = siSveglia("actor") || siSveglia("director");
  return h`<header class="bar" data-tauri-drag-region>${LOGO}
    <nav aria-label="Luoghi del programma">${[["libreria", "Libreria"], ["scena", "Scena"], ["quinte", "Quinte"]].map(([k, n]) => h`<button data-a="vai" data-v="${k}" ${se(S.vista === k, 'aria-current="page"')}>${n}${k === "quinte" && novita() && h`<span class="nuovo-p" title="C'è un aggiornamento"></span>`}</button>`)}</nav>
    <span class="sp" data-tauri-drag-region></span>
    ${S.vista === "scena" && S.storia && h`<button class="apri" data-a="taccuino" aria-expanded="${si(S.taccuino)}">Taccuino</button>`}
    <button class="stato" data-a="vai" data-v="quinte" title="Stato dei motori"><span class="dot ${ok ? "" : su ? "wait" : "off"}"></span><span>${S.prova ? "Prova senza AI" : ok ? "Compagnia pronta" : su ? "Si preparano…" : "Compagnia a riposo"}</span></button>
    <button class="cala" data-a="cala" title="Copre tutto all'istante (F9)" aria-label="Cala il sipario">${TENDA}<span>Cala il sipario</span></button>
    <div class="win" role="group" aria-label="Finestra"><button data-a="winGiu" aria-label="Riduci a icona">${segno("M1 6h10")}</button><button data-a="winMax" aria-label="${S.vista_max ? "Ripristina" : "Ingrandisci"}">${segno(S.vista_max ? "M1.5 3.5h7v7h-7zM3.5 3.5v-2h7v7h-2" : "M1.5 1.5h9v9h-9z")}</button><button data-a="winVia" class="chiudi" aria-label="Chiudi il programma">${segno("m1.5 1.5 9 9m0-9-9 9")}</button></div></header>`;
}
function dipingi() {
  const app = $("#app"), p = S.pref, stile = S.storia ? atm(S.storia.settings.literary_style) : "gotico", luce = ["light", "dark"].includes(p.theme) ? p.theme : "auto";
  for (const n of [app, $("#dlg")]) {
    n.dataset.atm = stile;
    n.dataset.luce = luce;
    n.dataset.ff = p.font_family === "sans" ? "sans" : "serif";
  }
  document.documentElement.style.setProperty("--fs", (Number(p.font_size_px) || 18) + "px");
  if (S.sipario) return;
  morfa(app, h`${barra()}<div id="v-${S.vista}" class="vista">${VISTE[S.vista]()}</div>`);
  riempi(app);
  if (S.vista === "scena") dopoScena();
  if (S.vista === "quinte") dopoQuinte();
  const d = $("#dir");
  d.classList.toggle("su", !!avviso.testo);
  morfa(d, avviso.testo ? h`<span>${avviso.testo}</span>${avviso.annulla && h`<button data-a="annulla">Annulla</button>`}` : "");
  /* L'avviso deve stare sopra a un'eventuale finestra aperta. */
  const casa = finestraAperta() ? $("#dlg") : document.body;
  if (d.parentElement !== casa) casa.append(d);
}

const AZIONI = {
  ...azioniScena, ...azioniTaccuino, ...azioniLibreria, ...azioniSchede, ...azioniQuinte,
  cala() { sipario(); },
  chiudi() { chiudi(); },
  annulla() { const f = avviso.annulla; avviso.testo = ""; avviso.annulla = null; disegna(); return f && f(); },
  provaLeva() { mettiProva(!S.prova); disegna(); },
  winGiu() { return ponte.windowMinimize(); },
  async winMax() { S.vista_max = !!(await ponte.windowToggleMaximize()); disegna(); },
  async winVia() { await concludiCancellazioni(); await ponte.windowClose(); }
};
const CAMBI = { ...cambiTaccuino, ...cambiLibreria, ...cambiSchede, ...cambiQuinte };
async function fai(nome, b) {
  const chiave = nome + "|" + (b.dataset.v || b.dataset.m || "");
  if (S.occupato.has(chiave)) return;
  S.occupato.add(chiave);
  try { await AZIONI[nome](b); } catch (e) { guaio(e); } finally { S.occupato.delete(chiave); }
}

document.addEventListener("click", e => {
  const b = e.target.closest("[data-a]");
  if (b && !b.disabled) {
    e.preventDefault();
    fai(b.dataset.a, b);
    return;
  }
  const t = e.target.closest("[data-tocca]");
  if (t && !e.target.closest("textarea") && getSelection().isCollapsed) {
    $$(".turno.on").forEach(n => n !== t && n.classList.remove("on"));
    t.classList.toggle("on");
  }
});
document.addEventListener("input", e => {
  const n = e.target;
  if (n.id === "scr") { penna().bozza = n.value; aggiornaCampo(n); }
  else if (n.id === "ed" && S.ed) S.ed.testo = n.value;
  else if (n.id === "stileMio") S.stileMio = n.value;
  else if (n.dataset.i && CAMBI[n.dataset.i]) CAMBI[n.dataset.i](n.value, n, "input");
});
document.addEventListener("change", async e => {
  const n = e.target;
  if (n.dataset.c && CAMBI[n.dataset.c]) try { await CAMBI[n.dataset.c](n.value, n, "change"); } catch (x) { guaio(x); }
});
document.addEventListener("keydown", e => {
  if (e.key === "F9") {
    e.preventDefault();
    sipario();
    return;
  }
  if (S.sipario) {
    if (e.key === "Enter" || e.key === " ") return;
    e.preventDefault();
    return;
  }
  if (e.target.id === "scr") {
    const m = Object.keys(MODI)[+e.key - 1];
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      fai("invia", e.target);
    } else if (e.ctrlKey && m) {
      e.preventDefault();
      cambiaModo(m);
    }
  }
  if (e.target.id === "ed" && e.key === "Enter" && e.ctrlKey) fai("edSi", e.target);
  if (e.key === "Escape" && !finestraAperta()) {
    if (S.ed) { S.ed = null; disegna(); } else if (S.taccuino) { S.taccuino = false; disegna(); }
  }
});
document.addEventListener("copy", e => {
  const s = getSelection();
  if (s.isCollapsed || !s.rangeCount || e.target.closest?.("textarea,input")) return;
  const r = s.getRangeAt(0), dentro = n => (n.nodeType === 1 ? n : n.parentElement)?.closest(".carta");
  if (!dentro(r.startContainer) && !dentro(r.endContainer)) return;
  const solo = (r.commonAncestorContainer.nodeType === 1 ? r.commonAncestorContainer : r.commonAncestorContainer.parentElement).closest("[data-m]");
  const f = document.createElement("div");
  f.append(r.cloneContents());
  if (solo && solo.closest(".txt")) {
    const w = document.createElement("span");
    w.dataset.m = solo.dataset.m;
    w.append(...f.childNodes);
    f.append(w);
  }
  e.clipboardData.setData("text/plain", conSegni(f));
  e.preventDefault();
});
window.addEventListener("pagehide", () => { concludiCancellazioni(); });

async function avvia() {
  affidaDisegno(dipingi);
  preparaFinestre();
  document.body.classList.toggle("fermo", fermo.matches);
  disegna(true);
  const max = async () => { S.vista_max = !!(await ponte.windowIsMaximized()); disegna(); };
  ponte.onWindowResized(max);
  try {
    await ascolta();
    await caricaTutto();
    await max();
  } catch (e) {
    guaio(e);
  }
  /* La memoria usata cambia di continuo: si rilegge solo mentre la si guarda. */
  setInterval(() => {
    if (S.vista === "quinte" && !document.hidden && !S.sipario) ponte.getAppInfo().then(i => { S.info = i; disegna(); }).catch(() => {});
  }, 5000);
}
avvia();
