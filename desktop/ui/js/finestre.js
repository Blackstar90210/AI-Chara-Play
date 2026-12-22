/* Finestre di dialogo e sipario. */
import { $, h, morfa } from "./base.js";
import { riempi } from "./arte.js";
import { S, disegna, guaio } from "./stato.js";

const dlg = () => $("#dlg");
let salva = null, chiudendo = null;
/* L'avviso può trovarsi dentro la finestra per restarle sopra: prima di svuotarla va riportato fuori. */
const svuota = d => { document.body.append($("#dir")); d.innerHTML = ""; };

/* Apre una finestra. `invio` riceve i campi del modulo; se fallisce, la finestra resta aperta con i dati dentro. */
export function finestra(contenuto, { invio, chiusa, larga } = {}) {
  const d = dlg();
  if (chiudendo) { const f = chiudendo; chiudendo = null; f(); }
  salva = invio || null;
  chiudendo = chiusa || null;
  d.className = "tema" + (larga ? " larga" : "");
  svuota(d);
  d.innerHTML = String(h`<form method="dialog" id="modulo" novalidate>${contenuto}</form>`);
  riempi(d);
  if (!d.open) d.showModal();
  const primo = $("[data-primo]", d);
  if (primo) primo.focus();
  disegna();
}
export function ridisegnaFinestra(contenuto) {
  const d = dlg();
  if (!d.open) return;
  morfa($("#modulo", d), contenuto);
  riempi(d);
}
export const finestraAperta = () => dlg().open;
export function chiudi() {
  if (dlg().open) dlg().close();
  finita();
}
function finita() {
  if (dlg().open || !$("#modulo")) return;
  const f = chiudendo;
  salva = chiudendo = null;
  svuota(dlg());
  disegna();
  if (f) f();
}
export function conferma(titolo, testo, ok = "Conferma") {
  return new Promise(fatto => {
    let esito = false;
    finestra(h`<h2>${titolo}</h2><p>${testo}</p><div class="pie"><button type="button" class="btn2" data-a="chiudi">Annulla</button><button class="btn" data-primo>${ok}</button></div>`, {
      invio: () => { esito = true; },
      chiusa: () => fatto(esito)
    });
  });
}
export function preparaFinestre() {
  const d = dlg();
  d.addEventListener("submit", async e => {
    e.preventDefault();
    if (!salva || d.dataset.occupata) return;
    d.dataset.occupata = "1";
    try {
      const resta = await salva(new FormData(e.target));
      if (resta !== true) chiudi();
    } catch (err) { guaio(err); } finally { delete d.dataset.occupata; }
  });
  d.addEventListener("close", finita);
  const sip = $("#sip");
  sip.addEventListener("cancel", e => e.preventDefault());
  sip.addEventListener("click", () => sipario(false));
}

/* Il sipario copre tutto all'istante: la pagina sparisce prima ancora che la tenda si muova. */
export function sipario(giu = !S.sipario) {
  const sip = $("#sip");
  if (giu === S.sipario) return;
  S.sipario = giu;
  document.body.classList.toggle("coperto", giu);
  if (giu) {
    sip.showModal();
    requestAnimationFrame(() => sip.classList.add("giu"));
  } else {
    sip.classList.remove("giu");
    sip.close();
    disegna();
  }
}
