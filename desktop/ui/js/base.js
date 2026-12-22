/* Attrezzi comuni: testo sicuro, aggiornamento della pagina senza perdere fuoco e scorrimento. */

export const ponte = window.CharaTauri;
export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];
export const fermo = matchMedia("(prefers-reduced-motion: reduce)");

const SOST = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
class Html {
  constructor(s) { this.s = s; }
  toString() { return this.s; }
}
const pezzo = v =>
  v == null || v === false || v === true ? ""
    : v instanceof Html ? v.s
      : Array.isArray(v) ? v.map(pezzo).join("")
        : String(v).replace(/[&<>"']/g, c => SOST[c]);

/* Ogni valore inserito viene reso innocuo: solo `grezzo` passa HTML già pronto (disegni e QR del programma). */
export const h = (t, ...v) => new Html(t.reduce((a, x, i) => a + x + (i < v.length ? pezzo(v[i]) : ""), ""));
export const grezzo = s => new Html(String(s ?? ""));
export const se = (c, attr) => (c ? grezzo(attr) : "");
export const si = c => (c ? "true" : "false");

/* ---------- Aggiornamento della pagina ---------- */
function attributi(v, n) {
  for (const a of [...v.attributes]) {
    if (a.name === "open" && v.nodeName === "DETAILS") continue;
    if (!n.hasAttribute(a.name)) v.removeAttribute(a.name);
  }
  for (const a of n.attributes) if (v.getAttribute(a.name) !== a.value) v.setAttribute(a.name, a.value);
}
function nodo(v, n) {
  if (v.nodeType !== 1) {
    if (v.nodeValue !== n.nodeValue) v.nodeValue = n.nodeValue;
    return;
  }
  const disegnato = v.hasAttribute("data-f") || n.hasAttribute("data-f");
  attributi(v, n);
  if (disegnato) return;
  if (v.nodeName === "TEXTAREA") {
    if (v.value !== n.value) v.value = n.value;
    return;
  }
  figli(v, n);
  if (v.nodeName === "SELECT" && v.value !== n.value) v.value = n.value;
  if (v.nodeName === "INPUT" && v.type !== "file") {
    if (v.type === "checkbox" || v.type === "radio") v.checked = n.checked;
    else if (v.value !== n.value) v.value = n.value;
  }
}
function figli(a, b) {
  const noti = new Map();
  for (const n of a.children) if (n.id) noti.set(n.id, n);
  let c = a.firstChild;
  for (const n of [...b.childNodes]) {
    if (n.nodeType === 1 && n.id) {
      const v = noti.get(n.id);
      if (v && v.nodeName === n.nodeName) {
        if (v === c) c = c.nextSibling;
        else a.insertBefore(v, c);
        nodo(v, n);
      } else a.insertBefore(n, c);
      continue;
    }
    if (c && c.nodeName === n.nodeName && !c.id) {
      const v = c;
      c = c.nextSibling;
      nodo(v, n);
    } else a.insertBefore(n, c);
  }
  while (c) {
    const x = c;
    c = c.nextSibling;
    x.remove();
  }
}
export function morfa(dove, html) {
  const t = document.createElement("template");
  t.innerHTML = String(html);
  figli(dove, t.content);
}

/* ---------- Testo narrato ---------- */
/* Dove finisce il testo del pensiero e dove riprende la pagina. Stesse regole del programma
   (private_thought_end): nel dubbio nasconde, così quello che si vede come pensiero non parte mai. */
function finePensiero(t, da) {
  let i = da + 2, doppie = 1, singole = 0;
  while (i < t.length) {
    const c = t[i], due = t[i + 1] === c;
    if (c === "(" && due) { doppie++; i++; }
    else if (c === "(") singole++;
    else if (c === ")" && singole > 0) singole--;
    else if (c === ")" && due) { i++; if (!--doppie) return [i - 1, i + 1]; }
    i++;
  }
  const chiude = t.indexOf("))", da + 2), riga = t.indexOf("\n", da + 2);
  return chiude >= 0 ? [chiude, chiude + 2] : riga >= 0 ? [riga, riga] : [t.length, t.length];
}
/* Divide il testo in parti: "" normale, "*" azione, "((" pensiero privato. */
export function parti(raw, vivo = false) {
  const t = String(raw ?? ""), out = [];
  let i = 0, da = 0, ultimoA = t.lastIndexOf("*");
  const piano = a => { if (a > da) out.push(["", t.slice(da, a)]); };
  while (i < t.length) {
    if (t[i] === "(" && t[i + 1] === "(") {
      const [fine, dopo] = finePensiero(t, i), x = t.slice(i + 2, fine);
      piano(i);
      if (x.trim()) out.push(["((", x]);
      i = da = dopo;
      continue;
    } else if (t[i] === "*" && t[i + 1] !== "*" && t[i - 1] !== "*" && i < ultimoA) {
      const f = t.indexOf("*", i + 1);
      // Un'azione non può inghiottire l'inizio di un pensiero: il programma lo nasconderebbe comunque.
      if (f > i + 1 && t[f + 1] !== "*" && !t.slice(i + 1, f).includes("((")) {
        piano(i);
        out.push(["*", t.slice(i + 1, f)]);
        i = da = f + 1;
        continue;
      }
    }
    i++;
  }
  // Mentre la risposta arriva, un'azione aperta è già un'azione: l'asterisco non si deve vedere.
  const aperta = vivo ? t.indexOf("*", da) : -1;
  if (aperta >= 0 && t.indexOf("*", aperta + 1) < 0) {
    piano(aperta);
    if (t.length > aperta + 1) out.push(["*", t.slice(aperta + 1)]);
  } else piano(t.length);
  return out;
}
export function narrato(raw, vivo = false) {
  const righe = [[]];
  for (const [m, x] of parti(raw, vivo)) {
    if (m === "((") {
      if (righe.at(-1).length) righe.push([]);
      righe.at(-1).push(h`<span class="pens" data-m="(("><small>Pensiero, lo vedi solo tu</small>${x.trim()}</span>`);
      righe.push([]);
      continue;
    }
    x.split(/\n+/).forEach((r, i) => {
      if (i && righe.at(-1).length) righe.push([]);
      if (r && (r.trim() || righe.at(-1).length)) righe.at(-1).push(m ? h`<i data-m="*">${r}</i>` : r);
    });
  }
  return righe.filter(r => r.length).map(r => h`<p>${r}</p>`);
}
export const nudo = raw => parti(raw).filter(p => p[0] !== "((").map(p => p[1]).join("").replace(/\s+/g, " ").trim();

/* Il testo copiato conserva i segni *azione* e ((pensiero)), così si può rincollare nella penna. */
export function conSegni(frammento) {
  let out = "";
  const va = n => {
    if (n.nodeType === 3) { out += n.nodeValue; return; }
    if (n.nodeType === 1) {
      if (n.matches(".str,.chi,small,.taglio,button,svg")) return;
      const m = n.dataset.m;
      if (m) {
        out += m;
        n.childNodes.forEach(va);
        out += m === "((" ? "))" : m;
        return;
      }
    }
    n.childNodes.forEach(va);
    if (n.nodeName === "P") out += "\n";
    if (n.nodeName === "ARTICLE") out += "\n";
  };
  va(frammento);
  return out.replace(/\n{3,}/g, "\n\n").trim();
}

/* ---------- Parole e numeri ---------- */
export const errore = e =>
  (typeof e === "string" && e.trim()) || (e && typeof e.message === "string" && e.message.trim()) || "Operazione non riuscita.";
export const breve = n => String(n || "").trim().split(/\s+/)[0] || "Personaggio";
export const nomeCorto = n => {
  const p = String(n || "").trim().split(/\s+/);
  return /^(contessa?|barone(ssa)?|don(na)?|dott(or|\.)?(essa)?|suor|padre|fra|signor[ae]?|capitano|lord|lady|re|regina|principe(ssa)?)$/i.test(p[0]) && p[1] ? p[1] : breve(n);
};
export const quanti = (n, uno, tanti) => `${n} ${n === 1 ? uno : tanti}`;
export const giga = mb => (Number(mb || 0) / 1024).toLocaleString("it-IT", { maximumFractionDigits: 1 });
export const versione = v => String(v || "").trim().replace(/^v/i, "");
export const pulisciErrore = m => String(m || "").replace(/^[A-Z][A-Z_]{4,}:\s*/, "");
export function quando(iso) {
  const d = new Date(iso);
  if (!iso || isNaN(d)) return String(iso || "");
  const oggi = new Date(), ore = d.toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit" });
  const giorni = Math.round((new Date(oggi).setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 864e5);
  if (giorni === 0) return `Oggi, ${ore}`;
  if (giorni === 1) return `Ieri, ${ore}`;
  return d.toLocaleDateString("it-IT", { day: "numeric", month: "long", ...(d.getFullYear() === oggi.getFullYear() ? {} : { year: "numeric" }) }) + `, ${ore}`;
}
export function attesa(s) {
  if (s == null || !isFinite(s) || s <= 0) return "";
  if (s < 60) return "meno di un minuto";
  const m = Math.round(s / 60);
  return m < 60 ? `circa ${quanti(m, "minuto", "minuti")}` : `circa ${Math.floor(m / 60)} h ${m % 60} min`;
}
