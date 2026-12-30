/* Le Quinte: motori, modelli, copie di sicurezza, telefono, lettura, aggiornamenti. */
import { $, h, se, si, grezzo, ponte, giga, versione, quando, quanti, attesa } from "./base.js";
import { S, dual, pronta, siSveglia, disegna, di, novita, caricaCopie, caricaMotori, caricaTutto, preferenze, versioneApp, concludiCancellazioni } from "./stato.js";
import { conferma } from "./finestre.js";
import { leva } from "./taccuino.js";
import { sveglia } from "./scena.js";

const barra = (p, nome) => h`<progress max="100" ${se(p != null, `value="${Math.round(Number(p) || 0)}"`)} aria-label="${nome}"></progress>`;
const scarico = (p, nome) => {
  const t = attesa(p.eta_seconds);
  return h`<div class="mis"><span><span>${p.total_mb ? `${giga(p.downloaded_mb)} di ${giga(p.total_mb)} GB` : p.message || "Preparo…"}</span><span>${t}</span></span>${barra(p.percent, nome)}</div>`;
};

/* ---------- Motori ---------- */
function motore(r) {
  const d = dual(), hw = (S.info && S.info.hardware) || {}, a = r === "actor", ok = pronta(r), su = siSveglia(r);
  const modello = d[r + "_model_name"], usata = a ? hw.vram_used_mb : hw.ram_used_mb, tutta = a ? hw.vram_total_mb : hw.ram_total_mb;
  const guasto = d[r + "_status"] === "error" && d[r + "_status_message"];
  return h`<section class="blocco"><h2>${a ? "L'Attore" : "Il Regista"}</h2><p class="nota">${a ? "Dà voce ai personaggi. Lavora sulla scheda video." : "Tiene il taccuino e controlla la coerenza. Lavora sulla memoria del PC."}</p>
    <p>${d[r + "_model_id"] ? modello : "Nessun modello scelto"}</p>
    ${tutta > 0 && h`<div class="mis"><span><span>${a ? "Memoria della scheda video" : "Memoria del PC"} in uso</span><span>${giga(usata)} di ${giga(tutta)} GB</span></span>${barra((usata / tutta) * 100, "Memoria in uso")}</div>`}
    ${guasto && h`<p class="errore">${guasto}</p>`}
    <div class="r"><span><span class="dot ${ok ? "" : su ? "wait" : "off"}"></span>${ok ? "Pronto" : su ? "Si prepara…" : "A riposo"}</span><span class="fila">${ok
      ? h`<button class="btn2" data-a="riavvia" data-v="${r}">Riavvia</button><button class="btn2" data-a="riposo" data-v="${r}">Metti a riposo</button>`
      : h`<button class="btn2" data-a="sveglia" data-v="${r}" ${se(su || !d[r + "_model_id"], "disabled")}>Sveglia</button>`}</span></div></section>`;
}
const RUOLI = [["actor", "Per l'Attore"], ["director", "Per il Regista"], ["vision", "Per guardare le immagini"]];
function modello(m) {
  const g = S.scarica[m.id], scende = g || m.status === "downloading", attivo = m.status === "active" || dual()[m.role + "_model_id"] === m.id, c = attivo || m.status === "installed", manca = c && m.needs_mmproj && !m.mmproj_path;
  const gb = v => Number(v).toLocaleString("it-IT", { maximumFractionDigits: 1 });
  return h`<li id="mo-${m.id}"><div><b>${m.name}</b> <small>${[m.badge, m.size_gb && `file da ${gb(m.size_gb)} GB`, m.mem_estimated_mb && `usa circa ${giga(m.mem_estimated_mb)} GB ${m.role === "director" ? "di memoria" : "di scheda video"}`].filter(Boolean).join(", ")}</small>${m.requirement && h`<p class="requisito">Richiede: ${m.requirement}</p>`}<p>${m.description}</p>${m.source_url && h`<button class="lnk chiara" data-a="modPagina" data-v="${m.id}" title="${m.source_url}">Pagina di download su Hugging Face</button>`}${scende && scarico(g || { percent: m.download_progress }, "Scaricamento di " + m.name)}</div>
    <div class="fila">${scende ? h`<button class="btn2" data-a="modFerma" data-v="${m.id}" data-j="${(g && g.job_id) || m.job_id || ""}">Annulla</button>`
      : !c || manca ? h`<button class="btn2" data-a="modScarica" data-v="${m.id}">${manca ? "Completa" : "Scarica"}</button>`
      : attivo ? h`<span class="ok">In uso</span>` : h`<button class="btn2" data-a="modUsa" data-v="${m.id}" data-r="${m.role}" ${se(!!S.attivo, "disabled")}>${S.attivo === m.id ? "Si prepara…" : "Usa questo"}</button>`}
      ${c && !scende && h`<button class="lnk chiara" data-a="modVia" data-v="${m.id}">Elimina</button>`}</div></li>`;
}
function modelli() {
  const r = S.runtime || {}, ok = r.cuda_ready && r.cpu_ready, inst = S.motore, f = S.file;
  return h`<section class="blocco largo"><h2>Motore e modelli</h2><p class="nota">Il motore fa funzionare le AI, i modelli sono le AI. Si scaricano una volta e restano sul PC. Se uno scaricamento si interrompe, riprende da dove era arrivato.</p>
    ${inst ? scarico(inst, "Installazione del motore") : h`<div class="r"><span><span class="dot ${ok ? "" : "off"}"></span>${ok ? "Motore installato" : r.cuda_ready || r.cpu_ready ? "Motore installato a metà" : "Motore da scaricare"}</span><span class="fila"><button class="${ok ? "btn2" : "chiaro"}" data-a="motInstalla">${ok ? "Aggiorna il motore" : "Scarica il motore"}</button>${(r.cuda_ready || r.cpu_ready) && h`<button class="lnk chiara" data-a="motVia">Togli</button>`}</span></div>`}
    ${RUOLI.map(([k, n]) => h`<details id="de-${k}" ${se(k !== "vision" && !dual()[k + "_model_id"], "open")}><summary>${n}<small>${(S.modelli.find(m => (m.status === "active" && m.role === k) || dual()[k + "_model_id"] === m.id) || {}).name || "Da scegliere"}</small></summary><ul class="modelli">${S.modelli.filter(m => m.role === k || m.role === "both").map(modello)}</ul></details>`)}
    <details id="de-file"><summary>Ho già un file .gguf<small>Si usa senza riscaricarlo</small></summary>
      <label for="f-p">File del modello</label><div class="fila piena"><input class="campo" id="f-p" data-i="file" name="percorso" value="${f.percorso}" placeholder="C:\\Modelli\\modello.gguf"><button class="btn2" data-a="fileScegli" data-v="percorso">Scegli</button></div>
      <label for="f-r">A che cosa serve</label><select id="f-r" data-c="file" name="ruolo">${RUOLI.map(([k, n]) => h`<option value="${k}" ${se(f.ruolo === k, "selected")}>${n}</option>`)}</select>
      ${f.ruolo === "vision" && h`<label for="f-v">File visivo (mmproj)</label><div class="fila piena"><input class="campo" id="f-v" data-i="file" name="visivo" value="${f.visivo}" placeholder="Se manca, lo cerco nella stessa cartella"><button class="btn2" data-a="fileScegli" data-v="visivo">Scegli</button></div>`}
      <label for="f-n">Nome, se vuoi</label><input class="campo" id="f-n" data-i="file" name="nome" value="${f.nome}">
      <div class="r"><button class="btn2" data-a="fileImporta" ${se(!f.percorso.trim(), "disabled")}>Aggiungi il modello</button></div></details></section>`;
}

/* ---------- Copie, telefono, lettura, programma ---------- */
const MOTIVI = { giornaliera: "automatica", manuale: "fatta da te", aggiornamento: "prima di un aggiornamento", ripristino: "prima di un ripristino" };
function copie() {
  const c = S.copie || [];
  return h`<section class="blocco"><h2>Copie di sicurezza</h2><p class="nota">Una al giorno e una prima di ogni aggiornamento. Restano nella cartella del programma.</p>
    <ul class="cop2">${c.slice(0, S.copieTutte ? c.length : 6).map(x => h`<li><span>${quando(x.created_at)}<small>${MOTIVI[String(x.reason).toLowerCase()] || ""}${x.story_count != null && h`, ${quanti(x.story_count, "storia", "storie")}`}</small></span><button data-a="copRipristina" data-v="${x.file_name}">Ripristina</button></li>`)}${S.copie && !c.length && h`<li><span>Ancora nessuna copia.</span></li>`}</ul>
    <div class="r"><button class="btn2" data-a="copCrea">Crea una copia adesso</button>${c.length > 6 && !S.copieTutte && h`<button class="lnk chiara" data-a="copTutte">Mostra tutte (${c.length})</button>`}</div></section>`;
}
function telefono() {
  const l = S.lan;
  if (!l) return h`<section class="blocco"><h2>Telefono</h2><p class="nota">Controllo la rete…</p></section>`;
  return h`<section class="blocco"><h2>Telefono</h2><p class="nota">Continua la storia dal divano, sulla sola rete di casa. Tutto quello che passa è cifrato.</p>
    ${l.last_error && h`<p class="errore">${l.last_error}</p>`}
    ${l.running ? h`<div class="qr"><div data-f="qr" id="qr" role="img" aria-label="Codice QR per collegare il telefono"></div><div><p>Inquadra con l'app e scrivi</p>${l.pin_locked ? h`<p class="errore">Troppi PIN sbagliati: per collegare un telefono premi «Cambia PIN».</p>` : h`<p class="pin">${l.pin_display}</p>`}<button class="lnk chiara" data-a="pinNuovo">Cambia PIN</button></div></div>
      <details id="de-mano"><summary>Senza fotocamera<small>Indirizzo da scrivere a mano</small></summary><p>Nell'app scrivi <b class="scelto">${l.lan_url}</b></p>${l.security_code && h`<p>Poi controlla che il telefono mostri questo codice di sicurezza:</p><p class="codice">${l.security_code}</p>`}</details>` : h`<p>Collegamento spento.</p>`}
    ${(l.active_devices || []).length > 0 && h`<h3>Telefoni collegati</h3><ul class="cop2">${l.active_devices.map(d => h`<li><span>${d.device_name || "Telefono Android"}<small>Ultima volta: ${quando(d.last_seen_at)}</small></span><button data-a="telVia" data-v="${d.id}">Scollega</button></li>`)}</ul>${l.active_devices.length > 1 && h`<button class="lnk chiara" data-a="telViaTutti">Scollega tutti</button>`}`}
    <details id="de-rete"><summary>Impostazioni di rete<small>${l.port_mode === "manual" ? "Porta scelta da te" : "Automatiche"}</small></summary>
      ${leva("telAuto", l.auto_start, "Accendi insieme al programma", "Il telefono si ricollega da solo.")}
      ${(l.interfaces || []).length > 1 && h`<label for="t-i">Rete da usare</label><select id="t-i" data-c="telRete">${l.interfaces.map(i => h`<option value="${i.ip}" ${se(i.ip === l.selected_interface_ip, "selected")}>${i.name} (${i.ip})</option>`)}</select>`}
      <label for="t-p">Porta fissa, se il router la richiede</label><div class="fila piena"><input class="campo" id="t-p" inputmode="numeric" data-i="porta" value="${S.porta}"><button class="btn2" data-a="telPorta">Usa</button>${l.port_mode === "manual" && h`<button class="btn2" data-a="telPortaAuto">Automatica</button>`}</div>
      <label for="t-n">PIN scelto da te, sei cifre</label><div class="fila piena"><input class="campo" id="t-n" inputmode="numeric" maxlength="7" data-i="pin" value="${S.pin}" autocomplete="off"><button class="btn2" data-a="pinMio" ${se(S.pin.replace(/\D/g, "").length !== 6, "disabled")}>Usa</button></div>
      <p class="nota">Se Windows chiede il permesso, consenti solo le reti private.</p></details>
    <div class="r"><button class="btn2" data-a="telAccendi" data-v="${si(!l.enabled)}">${l.enabled ? "Spegni il collegamento" : "Accendi il collegamento"}</button></div></section>`;
}
function lettura() {
  const p = S.pref, seg = (k, o) => h`<div class="seg">${o.map(([v, n]) => h`<button data-a="pref" data-k="${k}" data-v="${v}" aria-pressed="${si(p[k] === v)}">${n}</button>`)}</div>`;
  return h`<section class="blocco"><h2>Lettura</h2><p class="nota">Come appare la pagina.</p><h3>Luce</h3>${seg("theme", [["auto", "Come il PC"], ["light", "Giorno"], ["dark", "Notte"]])}<h3>Carattere</h3>${seg("font_family", [["serif", "Da libro"], ["sans", "Lineare"]])}<label for="fs">Grandezza del testo: ${p.font_size_px}</label><input id="fs" type="range" min="15" max="22" data-i="corpo" data-c="corpo" value="${p.font_size_px}"></section>`;
}
const STATI = {
  up_to_date: "Hai l'ultima versione.", rate_limited: "GitHub chiede di aspettare: riprova tra un po'.",
  private_or_unavailable: "GitHub non risponde. Puoi usare un pacchetto .zip.", network_error: "Non c'è rete. Puoi usare un pacchetto .zip.", no_releases: "Nessuna versione pubblicata."
};
function programma() {
  const a = S.agg || {}, k = S.pacco, z = S.zip, i = S.info || {}, m = S.migrazione || {}, hw = i.hardware || {};
  const attivo = k && ["queued", "downloading", "verifying"].includes(k.status), storico = [...(a.remote_releases || [])];
  for (const r of a.local_history || []) if (!storico.some(x => versione(x.version) === versione(r.version))) storico.push(r);
  return h`<section class="blocco"><h2>Programma</h2><p>Versione ${versioneApp()}</p><p class="nota">${S.applica || (S.cercaAgg ? "Controllo su GitHub…" : novita() ? `È uscita la versione ${versione(a.latest_version)}.` : STATI[a.status] || "Aggiornamenti non ancora controllati.")}</p>
    ${attivo && scarico(k, "Scaricamento dell'aggiornamento")}
    <div class="r"><span class="fila">${k && k.status === "ready" ? h`<button class="chiaro" data-a="aggInstalla">Installa ${versione(k.version)} e riavvia</button>`
      : attivo ? h`<button class="btn2" data-a="aggFerma">Annulla</button>` : novita() ? h`<button class="chiaro" data-a="aggScarica">Scarica l'aggiornamento</button>` : h`<button class="btn2" data-a="aggCerca" ${se(S.cercaAgg, "disabled")}>Cerca aggiornamenti</button>`}
      <button class="btn2" data-a="zipScegli">Da un file .zip</button></span></div>
    ${z && h`<div class="zip"><p><b>${z.file_name}</b><br>Versione ${versione(z.version)}, ${z.comparison === "newer" ? "più recente della tua" : z.comparison === "same" ? "la stessa che hai" : z.comparison === "older" ? "più vecchia della tua" : "da verificare"}.</p>${z.warning && h`<p class="errore">${z.warning}</p>`}<div class="fila"><button class="btn2" data-a="zipInstalla">Installa e riavvia</button><button class="lnk chiara" data-a="zipVia">Lascia stare</button></div></div>`}
    ${leva("aggProva", a.include_prereleases, "Anche le versioni di prova", "Arrivano prima, ma possono avere difetti.")}
    ${storico.length > 0 && h`<details id="de-storico"><summary>Le versioni finora</summary><ul class="storico">${storico.slice(0, 20).map(r => h`<li><b>${versione(r.version)}</b> <small>${r.published_at && !/^\d\d\./.test(r.published_at) ? quando(r.published_at) : r.published_at}</small>${(r.highlights || []).slice(0, 4).map(x => h`<p>${x}</p>`)}${r.download_url && versione(r.version) !== versioneApp() && !attivo && h`<button class="lnk chiara" data-a="aggScarica" data-v="${r.tag}">Scarica questa</button>`}</li>`)}</ul></details>`}
    <details id="de-dove"><summary>Dove sono i miei dati</summary><p class="percorso">${i.portable_root}</p><div class="fila">${[["data", "Storie"], ["exports", "Esportazioni"], ["models", "Modelli"], ["runtime", "Motore"], ["root", "Programma"]].map(([v, n]) => h`<button class="btn2" data-a="cartella" data-v="${v}">${n}</button>`)}</div>
      <p class="nota">${[hw.gpu_name, hw.vram_total_mb && giga(hw.vram_total_mb) + " GB di scheda video", hw.ram_total_mb && giga(hw.ram_total_mb) + " GB di memoria", hw.os].filter(Boolean).join(", ")}</p>${m.message && h`<p class="nota">${m.message}</p>`}<p class="nota">Se un motore si guasta, il motivo è scritto in data/logs. Lì dentro non finisce mai il testo delle storie.</p></details>
    ${leva("provaLeva", S.prova, "Prova senza AI", "Risposte finte, per conoscere il programma senza modelli.")}</section>`;
}
export function vistaQuinte() {
  return h`<main class="quinte" id="quinte"><h1>Dietro le quinte</h1><p class="intro">Tutto ciò che fa funzionare lo spettacolo e che non serve vedere mentre scrivi. Resta sul tuo PC.</p>
    <div class="due">${motore("actor")}${motore("director")}</div>${modelli()}
    <div class="due"><div>${telefono()}${lettura()}</div><div>${copie()}${programma()}</div></div></main>`;
}
/* Il QR arriva già disegnato dal programma: si inserisce solo quando cambia. */
export function dopoQuinte() {
  const n = $("#qr");
  if (n && S.lan && n.qr !== S.lan.qr_svg) {
    n.qr = S.lan.qr_svg;
    n.innerHTML = String(grezzo(S.lan.qr_svg));
  }
}

/* ---------- Azioni ---------- */
const lan = async p => { S.lan = await p; disegna(); };
async function installa(chiedi, chiama) {
  if (!(await conferma("Installare e riavviare?", chiedi))) return;
  await concludiCancellazioni();
  S.applica = "Installo e riavvio…";
  disegna();
  try {
    const r = await chiama();
    S.applica = (r && r.message) || S.applica;
  } catch (e) { S.applica = ""; throw e; } finally { disegna(); }
}
export const azioniQuinte = {
  sveglia(b) { return sveglia([b.dataset.v]); },
  async riposo(b) { await ponte.stopAiRole(b.dataset.v); await caricaMotori(); },
  async riavvia(b) { await ponte.stopAiRole(b.dataset.v); await caricaMotori(); await sveglia([b.dataset.v]); },
  async motInstalla() { S.motore = { percent: 0, message: "Preparo…" }; disegna(); try { await ponte.installRuntime(true, true); } catch (e) { S.motore = null; throw e; } },
  async motVia() {
    if (!(await conferma("Togliere il motore?", "Attore e Regista non potranno più lavorare finché non lo riscarichi. Storie e modelli restano dove sono.", "Togli"))) return;
    await ponte.uninstallRuntime();
    await caricaMotori();
  },
  async modScarica(b) {
    const id = b.dataset.v;
    S.scarica[id] = { percent: 0 };
    disegna();
    try { const r = await ponte.downloadModel(id); if (r && S.scarica[id]) S.scarica[id].job_id = S.scarica[id].job_id || r.job_id; } catch (e) { delete S.scarica[id]; throw e; }
  },
  async modPagina(b) { await ponte.openModelPage(b.dataset.v); },
  async modFerma(b) { await ponte.cancelModelDownload(b.dataset.j); delete S.scarica[b.dataset.v]; await caricaMotori(); },
  async modUsa(b) {
    const r = b.dataset.r === "both" ? "actor" : b.dataset.r;
    S.attivo = b.dataset.v;
    if (r in S.avvio) S.avvio[r] = true;
    disegna();
    try {
      const x = await ponte.activateModel(b.dataset.v, r);
      if (x && x.status_message && x.instance_status !== "ready") di(x.status_message);
    } finally { S.attivo = ""; if (r in S.avvio) S.avvio[r] = false; await caricaMotori().catch(() => {}); }
  },
  async modVia(b) {
    const m = S.modelli.find(x => x.id === b.dataset.v);
    if (!(await conferma(`Eliminare ${m.name}?`, m.in_models_dir === false ? "Il modello sparisce dall'elenco; il file resta dov'è." : `Libera circa ${Math.round(m.size_gb || 0)} GB. Per riaverlo andrà riscaricato.`, "Elimina"))) return;
    await ponte.deleteModel(m.id);
    await caricaMotori();
  },
  async fileScegli(b) { const r = await ponte.browseGgufFile(), p = r && !r.cancelled && (r.file_path || r.path); if (p) { S.file[b.dataset.v] = p; disegna(); } },
  async fileImporta() {
    const f = S.file, m = await ponte.importLocalModel(f.percorso.trim(), f.ruolo, f.nome.trim() || null, f.ruolo === "vision" ? f.visivo.trim() || null : null);
    S.file = { percorso: "", visivo: "", ruolo: f.ruolo, nome: "" };
    await caricaMotori();
    di(`Modello aggiunto: ${(m && m.name) || "pronto"}.`);
  },
  copTutte() { S.copieTutte = true; disegna(); },
  async copCrea() { await ponte.createBackup(); await caricaCopie(); di("Copia creata."); },
  async copRipristina(b) {
    const c = S.copie.find(x => x.file_name === b.dataset.v);
    if (!(await conferma("Tornare a questa copia?", `Libreria, personaggi e ricordi torneranno a: ${quando(c.created_at)}. Prima metto al sicuro com'è adesso, così puoi tornare indietro.`, "Ripristina"))) return;
    await concludiCancellazioni();
    await ponte.restoreBackup(c.file_name);
    S.penne = {};
    await caricaTutto();
    di("La libreria è tornata a quella copia.");
  },
  telAccendi(b) { return lan(ponte.setLanEnabled(b.dataset.v === "true")); },
  telAuto() { return lan(ponte.setLanAutoStart(!S.lan.auto_start)); },
  telPorta() {
    const n = Number(S.porta);
    if (!Number.isInteger(n) || n < 1024 || n > 65535) throw new Error("La porta è un numero tra 1024 e 65535.");
    return lan(ponte.setLanPortConfig("manual", n));
  },
  telPortaAuto() { return lan(ponte.setLanPortConfig("auto", null)); },
  pinNuovo() { return lan(ponte.regenerateLanPin(null)); },
  async pinMio() { await lan(ponte.regenerateLanPin(S.pin.replace(/\D/g, ""))); S.pin = ""; disegna(); },
  telVia(b) { return lan(ponte.disconnectLanDevice(b.dataset.v)); },
  telViaTutti() { return lan(ponte.disconnectAllLanDevices()); },
  pref(b) { return preferenze({ [b.dataset.k]: b.dataset.v }); },
  async aggCerca() { S.cercaAgg = true; disegna(); try { S.agg = await ponte.checkGithubUpdates(); } finally { S.cercaAgg = false; disegna(); } },
  async aggScarica(b) {
    S.pacco = { status: "queued", percent: 0, message: "Preparo…" };
    disegna();
    try { S.pacco = { ...(await ponte.downloadGithubUpdate(b.dataset.v || null)), ...S.pacco }; } catch (e) { S.pacco = null; throw e; } finally { disegna(); }
  },
  async aggFerma() { await ponte.cancelGithubUpdate(S.pacco.job_id); S.pacco = null; disegna(); },
  aggInstalla() { return installa("Il programma si chiude, si aggiorna e si riapre. Storie, modelli e impostazioni non vengono toccati, e prima faccio una copia di sicurezza.", () => ponte.applyGithubUpdate(S.pacco.job_id, true)); },
  async aggProva() { S.agg = await ponte.setUpdateIncludePrereleases(!(S.agg && S.agg.include_prereleases)); disegna(); },
  async zipScegli() { const r = await ponte.browseUpdateZip(), p = r && !r.cancelled && (r.file_path || r.path); if (p) { S.zip = await ponte.inspectLocalUpdateZip(p); disegna(); } },
  zipInstalla() { return installa("Il programma si chiude, si aggiorna e si riapre. Storie, modelli e impostazioni non vengono toccati, e prima faccio una copia di sicurezza.", () => ponte.applyLocalUpdateZip(S.zip.file_path, true)); },
  zipVia() { S.zip = null; disegna(); },
  async cartella(b) {
    const r = await ponte.openPortableFolder(b.dataset.v);
    if (r && !r.ok) di(r.fallback ? "Le cartelle si aprono dal programma vero, non dall'anteprima." : r.error || "La cartella non si apre.");
  }
};
export const cambiQuinte = {
  file(v, n) { S.file[n.name] = v; disegna(); },
  porta(v) { S.porta = v; },
  pin(v) { S.pin = v; disegna(); },
  telRete: v => lan(ponte.setLanInterface(v)),
  corpo(v, n, tipo) {
    S.pref = { ...S.pref, font_size_px: +v };
    disegna();
    if (tipo === "change") return preferenze({ font_size_px: +v });
    return null;
  }
};
