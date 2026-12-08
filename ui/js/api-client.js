/* ==========================================================================
   AI Chara-Play — Client API Locale (Live FastAPI + Fallback Mock)
   - Quando aperto via http://127.0.0.1:8765 (o LAN Wi-Fi): usa le API reali e SQLite
   - Quando aperto via doppio clic su file://: usa automaticamente la modalità dimostrativa
   ========================================================================== */

(function () {
  window.ProjectMaster = window.ProjectMaster || {};

  function clone(obj) {
    return JSON.parse(JSON.stringify(obj));
  }

  function nowTime() {
    const d = new Date();
    return d.toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit" });
  }

  function formatPin(raw) {
    const clean = String(raw || "").replace(/\D/g, "").slice(0, 6);
    if (clean.length <= 3) return clean;
    return clean.slice(0, 3) + "-" + clean.slice(3);
  }

  function generateRandomPin() {
    let out = "";
    for (let i = 0; i < 6; i++) {
      out += Math.floor(Math.random() * 10);
    }
    return out;
  }

  /* Fallback QR SVG locale per la sola modalità dimostrativa file:// (in live arriva qr_svg reale dal backend) */
  function buildMockQrSvg(seedText) {
    const size = 21;
    const grid = Array.from({ length: size }, () => Array(size).fill(false));
    function drawFinder(ox, oy) {
      for (let y = 0; y < 7; y++) {
        for (let x = 0; x < 7; x++) {
          const border = x === 0 || x === 6 || y === 0 || y === 6;
          const center = x >= 2 && x <= 4 && y >= 2 && y <= 4;
          grid[oy + y][ox + x] = border || center;
        }
      }
    }
    drawFinder(0, 0);
    drawFinder(size - 7, 0);
    drawFinder(0, size - 7);
    let hash = 2166136261;
    for (let i = 0; i < seedText.length; i++) {
      hash ^= seedText.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if ((x < 8 && y < 8) || (x >= size - 8 && y < 8) || (x < 8 && y >= size - 8)) continue;
        if (x === 6 || y === 6) {
          grid[y][x] = (x + y) % 2 === 0;
          continue;
        }
        hash ^= (x * 31 + y * 17);
        hash = Math.imul(hash, 16777619);
        grid[y][x] = ((hash >>> 0) % 100) < 48;
      }
    }
    let rects = "";
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if (grid[y][x]) {
          rects += `<rect x="${x + 1}" y="${y + 1}" width="1" height="1" fill="#121114"/>`;
        }
      }
    }
    return `<svg viewBox="0 0 ${size + 2} ${size + 2}" width="172" height="172" role="img" aria-label="QR Code anteprima">${rects}</svg>`;
  }

  /* Motore simulato per la sola modalità dimostrativa file:// */
  function buildSimulatedReply(story, speaker, userText, variantSeed) {
    const style = story.settings.literary_style;
    const explicitOn = story.settings.explicit_mode;
    const shortSnippet = (userText || "").replace(/\*[^*]*\*/g, "").trim().slice(0, 65);

    const styleOpeners = {
      classico: `*${speaker.name} indugiò un istante prima di rispondere, lasciando che il silenzio della stanza conferisse peso a ogni parola.*`,
      gotico: `*Un lampo remoto illuminò le vetrate umide, proiettando un'ombra lunga sul volto composto di ${speaker.name}.*`,
      noir: `*${speaker.name} inclinò appena il capo, lo sguardo fermo e privo di illusioni, mentre fuori la pioggia non accennava a calare.*`,
      fantasy_epico: `*Come custode di un patto più antico delle mura stesse, ${speaker.name} sollevò lo sguardo con calma solenne.*`,
      intimista: `*${speaker.name} accorciò di un passo la distanza, lasciando che lo sguardo dicesse ciò che la voce ancora tratteneva.*`,
      contemporaneo: `*${speaker.name} espirò piano e si sporse in avanti, cercando i tuoi occhi con sincerità diretta.*`,
      personalizzato: `*${speaker.name} raccolse il filo del momento seguendo il tono personale che hai impostato nella regia.*`
    };
    const opener = styleOpeners[style] || styleOpeners.gotico;

    if (explicitOn) {
      const explicitVariants = [
        `${opener} «Adesso che abbiamo tolto di mezzo le mezze verità, non serve più restare così distanti.» *Con un gesto lento e sicuro ti sfiorò il polso, lasciando che la tensione trattenuta fino a quel momento prendesse finalmente spazio tra di voi (Modalità Esplicita attiva).* «Dimmi esattamente che cosa desideri da questa notte — senza più filtri.»`,
        `${opener} *La voce si abbassò di un tono, calda e vicinissima, mentre lo sguardo scendeva con calma deliberata prima di tornare nei tuoi occhi.* «Quando si chiude quella porta, le regole del salotto restano fuori.» *Ti lasciò il tempo di rispondere e di guidare il passo successivo, senza mai agire al tuo posto.* «Vuoi continuare a parlare... o preferisci mostrarmelo?»`
      ];
      return explicitVariants[variantSeed % explicitVariants.length];
    }

    const sfwVariants = [
      `${opener} «Ho ascoltato bene ogni parola${shortSnippet ? " — soprattutto quel dettaglio che hai appena sollevato" : ""}. Se davvero qualcuno ci ha preceduto, significa che non possiamo più muoverci alla cieca.» *Poggiò le dita sul tavolo e ti osservò con attenzione misurata.* «Qual è la tua prossima mossa? Decidi tu da dove vogliamo ricominciare.»`,
      `${opener} «È un'ipotesi che non mi piace affatto, e proprio per questo temo sia vera.» *Si avvicinò quel tanto che bastava per parlare a voce più bassa, rispettando la tua iniziativa nella scena.* «Se hai notato qualcos'altro prima di arrivare qui, questo è il momento giusto per dirmelo.»`
    ];
    return sfwVariants[variantSeed % sfwVariants.length];
  }

  /* Parser SSE pulito per fetch ReadableStream (event: ... / data: ...) */
  async function readSseStream(response, onEvent) {
    const reader = response.body.getReader();
    const decoder = new TextDecoder("utf-8");
    let buffer = "";

    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      buffer += decoder.decode(value, { stream: true });

      const parts = buffer.split("\n\n");
      buffer = parts.pop() || "";

      for (const block of parts) {
        if (!block.trim()) continue;
        let eventName = "message";
        const dataLines = [];
        for (const line of block.split("\n")) {
          if (line.startsWith("event:")) {
            eventName = line.slice(6).trim();
          } else if (line.startsWith("data:")) {
            dataLines.push(line.slice(5).trim());
          }
        }
        if (!dataLines.length) continue;
        try {
          onEvent(eventName, JSON.parse(dataLines.join("\n")));
        } catch (_err) {
          onEvent(eventName, { raw: dataLines.join("\n") });
        }
      }
    }
  }

  class LocalApiClient {
    constructor() {
      this.mode = "mock";
      this.isLocalhost = true;
      this.state = clone(window.ProjectMaster.INITIAL_DATA);
      this.activeStreamCancel = null;
      this._activeStoryIdForStop = null;
    }

    isLive() {
      return this.mode === "live";
    }

    getStateSnapshot() {
      return this.state;
    }

    formatPin(raw) {
      return formatPin(raw);
    }

    buildQrSvg(url) {
      if (this.mode === "live" && this.state.remote && this.state.remote.qr_svg) {
        return this.state.remote.qr_svg;
      }
      return buildMockQrSvg(url || (this.state.remote && this.state.remote.lan_url) || "http://127.0.0.1:8765/");
    }

    async _requestJson(path, options) {
      const opts = Object.assign(
        {
          credentials: "same-origin",
          headers: { "Content-Type": "application/json" }
        },
        options || {}
      );
      const res = await fetch(path, opts);
      let data = null;
      try {
        data = await res.json();
      } catch (_e) {
        data = null;
      }
      if (!res.ok) {
        const err = new Error((data && data.error && data.error.message) || `Errore HTTP ${res.status}`);
        err.status = res.status;
        err.code = (data && data.error && data.error.code) || "HTTP_ERROR";
        throw err;
      }
      return data;
    }

    /* Avvio: rileva automaticamente se siamo serviti dal backend FastAPI locale o in file:// mock */
    async init() {
      const isHttp = window.location.protocol === "http:" || window.location.protocol === "https:";
      if (!isHttp) {
        this.mode = "mock";
        this.isLocalhost = true;
        return { ok: true, mode: "mock" };
      }

      try {
        const res = await fetch("/api/v1/bootstrap", { credentials: "same-origin" });
        if (res.status === 401 || res.status === 403) {
          this.mode = "live";
          this.isLocalhost = false;
          let body = null;
          try { body = await res.json(); } catch (_e) { body = null; }
          return {
            ok: false,
            mode: "live",
            authRequired: true,
            code: (body && body.error && body.error.code) || (res.status === 403 ? "LAN_DISABLED" : "PIN_REQUIRED"),
            message: (body && body.error && body.error.message) || "Inserisci il PIN mostrato sul computer."
          };
        }
        if (!res.ok) {
          throw new Error("Bootstrap non disponibile");
        }
        const data = await res.json();
        this.mode = "live";
        this.isLocalhost = Boolean(data.is_localhost);
        this.state = {
          preferences: data.preferences,
          system: data.system,
          remote: data.remote || { enabled: false, lan_url: "", pin_display: "", qr_svg: "" },
          models: data.models || [],
          personas: data.personas || [],
          characters: data.characters || [],
          scenarios: data.scenarios || [],
          stories: data.stories || [],
          runtime: data.runtime || { status: "missing", cuda_ready: false, cpu_ready: false, message: "" },
          updates: data.updates || null
        };
        return { ok: true, mode: "live" };
      } catch (_err) {
        // Fallback pulito in modalità dimostrativa se non è presente il backend FastAPI
        this.mode = "mock";
        this.isLocalhost = true;
        return { ok: true, mode: "mock" };
      }
    }

    async refreshSystemStatus() {
      if (!this.isLive()) return this.state.system;
      this.state.system = await this._requestJson("/api/v1/system/status");
      return this.state.system;
    }

    async refreshModels() {
      if (!this.isLive()) return this.state.models;
      this.state.models = await this._requestJson("/api/v1/models/catalog");
      return this.state.models;
    }

    async refreshRuntimeStatus() {
      if (!this.isLive()) {
        this.state.runtime = this.state.runtime || {
          status: "ready",
          cuda_ready: true,
          cpu_ready: true,
          message: "Modalità dimostrativa (motore simulato).",
          install_percent: 100
        };
        return this.state.runtime;
      }
      this.state.runtime = await this._requestJson("/api/v1/runtime/status");
      return this.state.runtime;
    }

    async refreshUpdatesStatus() {
      if (!this.isLive()) {
        this.state.updates = this.state.updates || {
          app_name: "AI Chara-Play",
          current_version: (this.state.system && this.state.system.app_version) || "1.1.0-rc.1",
          github_repo: "Blackstar90210/AI-Chara-Play",
          releases_url: "https://github.com/Blackstar90210/AI-Chara-Play/releases",
          status: "never_checked",
          checked_at: null,
          message: "Modalità dimostrativa: avvia AI Chara-Play tramite il lanciatore locale per controllare GitHub Releases.",
          update_available: false,
          latest_version: "1.1.0-rc.1",
          latest_release: null,
          remote_releases: [],
          local_history: []
        };
        return this.state.updates;
      }
      this.state.updates = await this._requestJson("/api/v1/updates/status");
      return this.state.updates;
    }

    async checkForUpdates() {
      if (!this.isLive()) {
        return this.refreshUpdatesStatus();
      }
      this.state.updates = await this._requestJson("/api/v1/updates/check", {
        method: "POST",
        body: JSON.stringify({})
      });
      return this.state.updates;
    }

    async browseLocalUpdateZip() {
      if (!this.isLive() || !this.isLocalhost) return { cancelled: true, file_path: null };
      return this._requestJson("/api/v1/updates/browse", { method: "POST" });
    }

    async inspectLocalUpdateZip(filePath) {
      if (!this.isLive() || !this.isLocalhost) {
        throw new Error("L'aggiornamento da file ZIP locale è disponibile solo dal programma avviato sul PC.");
      }
      return this._requestJson("/api/v1/updates/inspect-zip", {
        method: "POST",
        body: JSON.stringify({ file_path: filePath })
      });
    }

    async applyLocalUpdateZip(filePath) {
      if (!this.isLive() || !this.isLocalhost) {
        throw new Error("L'aggiornamento locale è disponibile solo dal PC principale.");
      }
      return this._requestJson("/api/v1/updates/apply-local", {
        method: "POST",
        body: JSON.stringify({ file_path: filePath })
      });
    }

    async downloadGithubUpdate(tag, onProgress, onReady, onError) {
      if (!this.isLive() || !this.isLocalhost) {
        if (onError) onError("L'aggiornamento online è disponibile solo dal PC principale.");
        return;
      }
      try {
        const started = await this._requestJson("/api/v1/updates/download-github", {
          method: "POST",
          body: JSON.stringify({ tag: tag || null })
        });
        if (onProgress) onProgress(started);

        const resp = await fetch(`/api/v1/updates/jobs/${encodeURIComponent(started.job_id)}/stream`, {
          credentials: "same-origin"
        });
        if (!resp.ok || !resp.body) throw new Error("Impossibile seguire il download dell'aggiornamento.");

        await readSseStream(resp, async (evt, data) => {
          if (evt === "progress") {
            if (onProgress) onProgress(data);
          } else if (evt === "done") {
            if (onReady) onReady(data);
          } else if (evt === "error") {
            if (onError) onError((data && (data.error || data.message)) || "Download aggiornamento non riuscito.");
          }
        });
      } catch (err) {
        if (onError) onError((err && err.message) || "Download aggiornamento non riuscito.");
      }
    }

    async applyGithubUpdate(jobId) {
      if (!this.isLive() || !this.isLocalhost) {
        throw new Error("L'applicazione dell'aggiornamento è disponibile solo dal PC principale.");
      }
      return this._requestJson("/api/v1/updates/apply-github", {
        method: "POST",
        body: JSON.stringify({ job_id: jobId })
      });
    }

    async cancelGithubUpdate(jobId) {
      if (!this.isLive() || !this.isLocalhost || !jobId) return { cancelled: false };
      return this._requestJson(`/api/v1/updates/jobs/${encodeURIComponent(jobId)}`, {
        method: "DELETE"
      });
    }

    async installRuntime(onProgress, onDone, onError) {
      if (!this.isLive()) {
        if (onDone) onDone({ message: "In modalità dimostrativa il motore è già simulato." });
        return;
      }
      try {
        const started = await this._requestJson("/api/v1/runtime/install", {
          method: "POST",
          body: JSON.stringify({ include_cuda: true, include_cpu: true })
        });
        this.state.runtime = {
          ...(this.state.runtime || {}),
          status: "installing",
          install_percent: 5,
          message: started.message || "Avvio preparazione motore AI..."
        };
        if (onProgress) onProgress(this.state.runtime);

        const resp = await fetch(`/api/v1/runtime/install/${encodeURIComponent(started.job_id)}/stream`, {
          credentials: "same-origin"
        });
        if (!resp.ok || !resp.body) throw new Error("Impossibile seguire l'installazione del motore.");

        await readSseStream(resp, async (evt, data) => {
          if (evt === "progress") {
            this.state.runtime = {
              ...(this.state.runtime || {}),
              status: "installing",
              install_percent: data.percent || 0,
              message: data.message || "Preparazione in corso..."
            };
            if (onProgress) onProgress(this.state.runtime);
          } else if (evt === "completed") {
            await this.refreshRuntimeStatus();
            await this.refreshSystemStatus();
            if (onDone) onDone(data);
          } else if (evt === "error") {
            await this.refreshRuntimeStatus();
            if (onError) onError(data.message || "Installazione motore non riuscita.");
          }
        });
      } catch (err) {
        await this.refreshRuntimeStatus();
        if (onError) onError((err && err.message) || "Installazione motore non riuscita.");
      }
    }

    async browseLocalGguf() {
      if (!this.isLive() || !this.isLocalhost) return { cancelled: true, file_path: null };
      return this._requestJson("/api/v1/models/browse", { method: "POST" });
    }

    async logoutRemoteSession() {
      if (this.isLive()) {
        await this._requestJson("/api/v1/remote/logout", { method: "POST" });
      }
    }

    async refreshStory(storyId) {
      if (!this.isLive()) return this.getStory(storyId);
      const updated = await this._requestJson(`/api/v1/stories/${encodeURIComponent(storyId)}`);
      this._replaceStoryInCache(updated);
      return updated;
    }

    _replaceStoryInCache(story) {
      const idx = this.state.stories.findIndex((s) => s.id === story.id);
      if (idx >= 0) this.state.stories[idx] = story;
      else this.state.stories.unshift(story);
    }

    getDefaultPersona() {
      return this.state.personas.find((p) => p.is_default) || this.state.personas[0];
    }

    getPersona(personaId) {
      return this.state.personas.find((p) => p.id === personaId) || this.getDefaultPersona();
    }

    getStory(storyId) {
      return this.state.stories.find((s) => s.id === storyId);
    }

    async updatePreferences(patch) {
      if (this.isLive()) {
        this.state.preferences = await this._requestJson("/api/v1/system/preferences", {
          method: "PATCH",
          body: JSON.stringify(patch)
        });
        return clone(this.state.preferences);
      }
      Object.assign(this.state.preferences, patch);
      return clone(this.state.preferences);
    }

    async toggleDirectorGlobal(enabled) {
      if (this.isLive()) {
        const dir = await this._requestJson("/api/v1/system/director", {
          method: "PATCH",
          body: JSON.stringify({ enabled: Boolean(enabled) })
        });
        this.state.system.director = dir;
        await this.refreshSystemStatus();
        return clone(this.state.system);
      }
      this.state.system.director.enabled = Boolean(enabled);
      this.state.system.director.status = enabled ? "idle" : "disabled";
      this.state.system.hardware_profile.ram_used_mb = enabled ? this.state.system.director.ram_estimated_mb : 420;
      return clone(this.state.system);
    }

    async toggleRemoteAccess(enabled) {
      if (this.isLive()) {
        this.state.remote = await this._requestJson("/api/v1/remote/toggle", {
          method: "POST",
          body: JSON.stringify({ enabled: Boolean(enabled) })
        });
        return clone(this.state.remote);
      }
      this.state.remote.enabled = Boolean(enabled);
      if (!enabled) this.state.remote.active_sessions = 0;
      return clone(this.state.remote);
    }

    async regenerateRemotePin(customPin) {
      if (this.isLive()) {
        this.state.remote = await this._requestJson("/api/v1/remote/pin/regenerate", {
          method: "POST",
          body: JSON.stringify({ custom_pin: customPin || null, revoke_existing: true })
        });
        return clone(this.state.remote);
      }
      const cleaned = customPin ? String(customPin).replace(/\D/g, "") : "";
      if (cleaned && cleaned.length >= 6) {
        this.state.remote.pin_raw = cleaned.slice(0, 6);
        this.state.remote.pin_mode = "custom";
      } else {
        this.state.remote.pin_raw = generateRandomPin();
        this.state.remote.pin_mode = "temporary";
      }
      this.state.remote.active_sessions = 0;
      return clone(this.state.remote);
    }

    async verifyRemotePin(pinInput) {
      if (this.isLive()) {
        try {
          await this._requestJson("/api/v1/remote/auth", {
            method: "POST",
            body: JSON.stringify({ pin: String(pinInput || "") })
          });
          return { ok: true };
        } catch (err) {
          return { ok: false, message: err.message || "PIN non corretto." };
        }
      }
      const clean = String(pinInput || "").replace(/\D/g, "");
      if (!this.state.remote.enabled) {
        return { ok: false, message: "L'accesso da smartphone è attualmente disattivato sul PC." };
      }
      if (clean === this.state.remote.pin_raw) {
        this.state.remote.active_sessions = Math.max(1, this.state.remote.active_sessions + 1);
        return { ok: true };
      }
      return { ok: false, message: "PIN non corretto. Controlla il codice mostrato sul PC." };
    }

    async activateModel(modelId) {
      const target = this.state.models.find((m) => m.id === modelId);
      if (!target) return null;
      if (this.isLive()) {
        const res = await this._requestJson("/api/v1/models/activate", {
          method: "POST",
          body: JSON.stringify({ model_id: modelId, role: target.role })
        });
        await this.refreshModels();
        await this.refreshSystemStatus();
        return res;
      }
      if (target.status !== "installed" && target.status !== "active") return null;
      this.state.models.forEach((m) => {
        if (m.role === target.role && m.status === "active") m.status = "installed";
      });
      target.status = "active";
      if (target.role === "actor") {
        this.state.system.actor.model_id = target.id;
        this.state.system.actor.model_name = target.name;
        this.state.system.actor.vram_estimated_mb = target.mem_estimated_mb;
        this.state.system.hardware_profile.vram_used_mb = target.mem_estimated_mb;
      } else {
        this.state.system.director.model_id = target.id;
        this.state.system.director.model_name = target.name;
        this.state.system.director.ram_estimated_mb = target.mem_estimated_mb;
        if (this.state.system.director.enabled) {
          this.state.system.hardware_profile.ram_used_mb = target.mem_estimated_mb;
        }
      }
      return { instance_status: "ready", status_message: "Modello attivato (simulazione)." };
    }

    async deleteModel(modelId) {
      if (this.isLive()) {
        const res = await this._requestJson(`/api/v1/models/${encodeURIComponent(modelId)}`, {
          method: "DELETE"
        });
        await this.refreshModels();
        await this.refreshSystemStatus();
        return res;
      }
      const idx = this.state.models.findIndex((m) => m.id === modelId);
      if (idx < 0) return { deleted: false, message: "Modello non trovato." };
      const target = this.state.models[idx];
      const wasActive = target.status === "active";
      if (String(target.id).startsWith("local_")) {
        this.state.models.splice(idx, 1);
      } else {
        target.status = "not_installed";
      }
      if (wasActive) {
        if (target.role === "actor") {
          this.state.system.actor.model_id = null;
          this.state.system.actor.model_name = "Nessun modello attivo";
          this.state.system.actor.status = "missing_model";
          this.state.system.hardware_profile.vram_used_mb = 0;
        } else {
          this.state.system.director.model_id = null;
          this.state.system.director.model_name = "Nessun modello attivo";
          this.state.system.director.status = "missing_model";
          this.state.system.hardware_profile.ram_used_mb = 420;
        }
      }
      return { deleted: true, id: modelId, file_deleted: true, message: `Modello «${target.name}» eliminato (simulazione).` };
    }

    async downloadModel(modelId, onProgress, onDone, onError) {
      const target = this.state.models.find((m) => m.id === modelId);
      if (!target) return;

      if (this.isLive()) {
        try {
          const started = await this._requestJson("/api/v1/models/download", {
            method: "POST",
            body: JSON.stringify({ model_id: modelId })
          });
          target.status = "downloading";
          target.download_progress = 0;
          if (onProgress) onProgress(0, target);

          const resp = await fetch(`/api/v1/models/download/${encodeURIComponent(started.job_id)}/stream`, {
            credentials: "same-origin"
          });
          if (!resp.ok || !resp.body) throw new Error("Impossibile seguire l'avanzamento del download.");

          await readSseStream(resp, async (evt, data) => {
            if (evt === "progress") {
              target.download_progress = data.percent || 0;
              target.speed_mb_s = data.speed_mb_s || 0;
              if (onProgress) onProgress(target.download_progress, target);
            } else if (evt === "completed") {
              await this.refreshModels();
              if (onDone) onDone(target);
            } else if (evt === "error") {
              await this.refreshModels();
              if (onError) onError(data.message || "Download non riuscito.");
            }
          });
        } catch (err) {
          await this.refreshModels();
          if (onError) onError(err.message || "Download non riuscito.");
        }
        return;
      }

      target.status = "downloading";
      target.download_progress = 0;
      let pct = 0;
      const timer = setInterval(() => {
        pct = Math.min(100, pct + 16 + Math.floor(Math.random() * 10));
        target.download_progress = pct;
        if (onProgress) onProgress(pct, target);
        if (pct >= 100) {
          clearInterval(timer);
          target.status = "installed";
          delete target.download_progress;
          if (onDone) onDone(target);
        }
      }, 240);
    }

    async importLocalModel(filePathOrName, role, displayName) {
      if (this.isLive()) {
        const res = await this._requestJson("/api/v1/models/import", {
          method: "POST",
          body: JSON.stringify({
            file_path: filePathOrName,
            role: role || "actor",
            display_name: displayName || null
          })
        });
        await this.refreshModels();
        return res;
      }
      const entry = {
        id: "local_" + Date.now(),
        role: role || "actor",
        name: displayName || filePathOrName || "Modello locale (.gguf)",
        badge: "Importato dal PC",
        size_gb: 8.5,
        mem_estimated_mb: 9180,
        description: "File .gguf locale importato dal tuo computer (simulazione).",
        status: "installed"
      };
      this.state.models.push(entry);
      return clone(entry);
    }

    async createStory({ title, scenarioId, userPersonaId, characterIds }) {
      if (this.isLive()) {
        const created = await this._requestJson("/api/v1/stories", {
          method: "POST",
          body: JSON.stringify({
            title: title || "",
            scenario_id: scenarioId || null,
            user_persona_id: userPersonaId || null,
            active_character_ids: characterIds || []
          })
        });
        this.state.stories.unshift(created);
        return created;
      }
      const scen = this.state.scenarios.find((s) => s.id === scenarioId) || this.state.scenarios[0];
      const chosenPersona = this.getPersona(userPersonaId);
      const activeIds = (characterIds && characterIds.length)
        ? characterIds
        : (scen && scen.recommended_character_ids && scen.recommended_character_ids.length
          ? scen.recommended_character_ids.slice()
          : [this.state.characters[0].id]);
      const firstChar = this.state.characters.find((c) => c.id === activeIds[0]) || this.state.characters[0];
      const story = {
        id: "story_" + Date.now(),
        title: title && title.trim() ? title.trim() : (scen ? scen.title : "Nuova Storia"),
        updated_at: new Date().toISOString(),
        scenario_id: scen ? scen.id : null,
        user_persona_id: chosenPersona.id,
        active_character_ids: activeIds,
        settings: {
          explicit_mode: scen ? Boolean(scen.default_explicit) : false,
          literary_style: scen ? scen.default_style : "gotico",
          custom_style_prompt: "",
          pov: "third_person",
          response_length: "medium",
          creativity: "balanced",
          director_enabled: this.state.system.director.enabled
        },
        memory: {
          summary: scen ? scen.opening_premise : "La storia è appena iniziata.",
          director_notes: "Seguire con precisione la voce dei personaggi e rispettare sempre i paletti impostati.",
          locked_by_user: false,
          updated_at: new Date().toISOString()
        },
        lorebook: [],
        messages: [
          {
            id: "msg_" + Date.now(),
            role: "assistant",
            speaker_id: firstChar.id,
            speaker_name: firstChar.name,
            avatar_initials: firstChar.avatar_initials,
            avatar_accent: firstChar.avatar_accent,
            active_variant: 0,
            variants: [firstChar.opening_message || "*Ti osserva in silenzio, in attesa che inizi il dialogo.*"],
            timestamp: nowTime()
          }
        ]
      };
      this.state.stories.unshift(story);
      return story;
    }

    async deleteStory(storyId) {
      if (this.state.stories.length <= 1) {
        return { ok: false, message: "Mantieni almeno una storia aperta oppure creane prima una nuova." };
      }
      if (this.isLive()) {
        await this._requestJson(`/api/v1/stories/${encodeURIComponent(storyId)}`, { method: "DELETE" });
      }
      this.state.stories = this.state.stories.filter((s) => s.id !== storyId);
      return { ok: true };
    }

    async updateStorySettings(storyId, patch) {
      if (this.isLive()) {
        const updated = await this._requestJson(`/api/v1/stories/${encodeURIComponent(storyId)}/settings`, {
          method: "PATCH",
          body: JSON.stringify(patch)
        });
        this._replaceStoryInCache(updated);
        return updated;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      if (patch.user_persona_id) story.user_persona_id = patch.user_persona_id;
      if (patch.active_character_ids) story.active_character_ids = patch.active_character_ids;
      Object.assign(story.settings, patch);
      return story;
    }

    async toggleCharacterInStory(storyId, charId) {
      const story = this.getStory(storyId);
      if (!story) return null;
      const next = story.active_character_ids.slice();
      const idx = next.indexOf(charId);
      if (idx >= 0) {
        if (next.length > 1) next.splice(idx, 1);
      } else {
        next.push(charId);
      }
      return this.updateStorySettings(storyId, { active_character_ids: next });
    }

    async setStoryUserPersona(storyId, personaId) {
      return this.updateStorySettings(storyId, { user_persona_id: personaId });
    }

    async saveCharacter(charData) {
      if (this.isLive()) {
        const isEdit = Boolean(charData.id);
        const url = isEdit ? `/api/v1/characters/${encodeURIComponent(charData.id)}` : "/api/v1/characters";
        const saved = await this._requestJson(url, {
          method: isEdit ? "PUT" : "POST",
          body: JSON.stringify(charData)
        });
        const idx = this.state.characters.findIndex((c) => c.id === saved.id);
        if (idx >= 0) this.state.characters[idx] = saved;
        else this.state.characters.push(saved);
        return saved;
      }
      if (charData.id) {
        const existing = this.state.characters.find((c) => c.id === charData.id);
        if (existing) {
          Object.assign(existing, charData);
          return existing;
        }
      }
      const words = (charData.name || "P").trim().split(/\s+/);
      const initials = ((words[0] || "P")[0] + (words[1] ? words[1][0] : "")).toUpperCase();
      const created = {
        id: "char_" + Date.now(),
        avatar_initials: initials,
        avatar_accent: charData.avatar_accent || "#D4A359",
        tags: charData.tags || ["Personale"],
        ...charData
      };
      this.state.characters.push(created);
      return created;
    }

    async savePersona(personaData) {
      if (this.isLive()) {
        const isEdit = Boolean(personaData.id);
        const url = isEdit ? `/api/v1/personas/${encodeURIComponent(personaData.id)}` : "/api/v1/personas";
        const saved = await this._requestJson(url, {
          method: isEdit ? "PUT" : "POST",
          body: JSON.stringify(personaData)
        });
        this.state.personas = await this._requestJson("/api/v1/personas");
        return saved;
      }
      const words = (personaData.name || "TU").trim().split(/\s+/);
      const initials = ((words[0] || "T")[0] + (words[1] ? words[1][0] : (words[0][1] || ""))).toUpperCase();
      if (personaData.id) {
        const existing = this.state.personas.find((p) => p.id === personaData.id);
        if (existing) {
          Object.assign(existing, personaData, { avatar_initials: initials });
          if (personaData.is_default) await this.setDefaultPersona(existing.id);
          return existing;
        }
      }
      const palette = ["#8E8578", "#A88B6E", "#7B8FA1", "#9C7A8E", "#7F9B82"];
      const created = {
        id: "persona_" + Date.now(),
        avatar_initials: initials,
        avatar_accent: personaData.avatar_accent || palette[this.state.personas.length % palette.length],
        notes: personaData.notes || "L'AI non deve mai parlare o agire al posto di questo personaggio.",
        is_default: Boolean(personaData.is_default),
        ...personaData
      };
      this.state.personas.push(created);
      if (created.is_default) await this.setDefaultPersona(created.id);
      return created;
    }

    async setDefaultPersona(personaId) {
      if (this.isLive()) {
        await this._requestJson(`/api/v1/personas/${encodeURIComponent(personaId)}/default`, { method: "POST" });
        this.state.personas = await this._requestJson("/api/v1/personas");
        return this.getPersona(personaId);
      }
      const target = this.state.personas.find((p) => p.id === personaId);
      if (!target) return null;
      this.state.personas.forEach((p) => { p.is_default = (p.id === personaId); });
      return target;
    }

    async deletePersona(personaId) {
      if (this.isLive()) {
        try {
          await this._requestJson(`/api/v1/personas/${encodeURIComponent(personaId)}`, { method: "DELETE" });
          this.state.personas = await this._requestJson("/api/v1/personas");
          this.state.stories = await this._requestJson("/api/v1/stories");
          return { ok: true };
        } catch (err) {
          return { ok: false, message: err.message };
        }
      }
      if (this.state.personas.length <= 1) {
        return { ok: false, message: "Devi mantenere almeno un personaggio utente." };
      }
      const idx = this.state.personas.findIndex((p) => p.id === personaId);
      if (idx < 0) return { ok: false, message: "Personaggio non trovato." };
      const wasDefault = this.state.personas[idx].is_default;
      this.state.personas.splice(idx, 1);
      if (wasDefault) this.state.personas[0].is_default = true;
      const fallbackId = this.getDefaultPersona().id;
      this.state.stories.forEach((s) => {
        if (s.user_persona_id === personaId) s.user_persona_id = fallbackId;
      });
      return { ok: true };
    }

    async saveScenario(scenData) {
      if (this.isLive()) {
        const isEdit = Boolean(scenData.id);
        const url = isEdit ? `/api/v1/scenarios/${encodeURIComponent(scenData.id)}` : "/api/v1/scenarios";
        const saved = await this._requestJson(url, {
          method: isEdit ? "PUT" : "POST",
          body: JSON.stringify(scenData)
        });
        const idx = this.state.scenarios.findIndex((s) => s.id === saved.id);
        if (idx >= 0) this.state.scenarios[idx] = saved;
        else this.state.scenarios.push(saved);
        return saved;
      }
      if (scenData.id) {
        const existing = this.state.scenarios.find((s) => s.id === scenData.id);
        if (existing) {
          Object.assign(existing, scenData);
          return existing;
        }
      }
      const created = {
        id: "scen_" + Date.now(),
        recommended_character_ids: [this.state.characters[0].id],
        default_explicit: false,
        ...scenData
      };
      this.state.scenarios.push(created);
      return created;
    }

    async saveMemory(storyId, summary, directorNotes, lockedByUser) {
      if (this.isLive()) {
        const mem = await this._requestJson(`/api/v1/stories/${encodeURIComponent(storyId)}/memory`, {
          method: "PUT",
          body: JSON.stringify({
            summary,
            director_notes: directorNotes,
            locked_by_user: Boolean(lockedByUser)
          })
        });
        const story = this.getStory(storyId);
        if (story) story.memory = mem;
        return mem;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      story.memory.summary = summary;
      story.memory.director_notes = directorNotes;
      story.memory.locked_by_user = Boolean(lockedByUser);
      story.memory.updated_at = new Date().toISOString();
      return story.memory;
    }

    async saveLoreEntry(storyId, entry) {
      if (this.isLive()) {
        const isEdit = Boolean(entry.id);
        const base = `/api/v1/stories/${encodeURIComponent(storyId)}/lorebook`;
        const url = isEdit ? `${base}/${encodeURIComponent(entry.id)}` : base;
        const saved = await this._requestJson(url, {
          method: isEdit ? "PUT" : "POST",
          body: JSON.stringify(entry)
        });
        const story = this.getStory(storyId);
        if (story) {
          const idx = story.lorebook.findIndex((e) => e.id === saved.id);
          if (idx >= 0) story.lorebook[idx] = saved;
          else story.lorebook.push(saved);
        }
        return saved;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      if (entry.id) {
        const existing = story.lorebook.find((e) => e.id === entry.id);
        if (existing) {
          Object.assign(existing, entry);
          return existing;
        }
      }
      const created = { id: "lore_" + Date.now(), enabled: true, always_active: false, ...entry };
      story.lorebook.push(created);
      return created;
    }

    async toggleLoreEntry(storyId, entryId) {
      const story = this.getStory(storyId);
      if (!story) return null;
      const entry = story.lorebook.find((e) => e.id === entryId);
      if (!entry) return null;
      const updatedPayload = { ...entry, enabled: !entry.enabled };
      return this.saveLoreEntry(storyId, updatedPayload);
    }

    async deleteLoreEntry(storyId, entryId) {
      if (this.isLive()) {
        await this._requestJson(
          `/api/v1/stories/${encodeURIComponent(storyId)}/lorebook/${encodeURIComponent(entryId)}`,
          { method: "DELETE" }
        );
      }
      const story = this.getStory(storyId);
      if (story) story.lorebook = story.lorebook.filter((e) => e.id !== entryId);
      return true;
    }

    async editMessage(storyId, msgId, newText) {
      if (this.isLive()) {
        const updated = await this._requestJson(
          `/api/v1/stories/${encodeURIComponent(storyId)}/messages/${encodeURIComponent(msgId)}`,
          { method: "PATCH", body: JSON.stringify({ content: newText }) }
        );
        const story = this.getStory(storyId);
        if (story) {
          const idx = story.messages.findIndex((m) => m.id === msgId);
          if (idx >= 0) story.messages[idx] = updated;
        }
        return updated;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      const msg = story.messages.find((m) => m.id === msgId);
      if (!msg) return null;
      msg.variants[msg.active_variant] = newText;
      return msg;
    }

    async setMessageVariant(storyId, msgId, variantIndex) {
      if (this.isLive()) {
        const updated = await this._requestJson(
          `/api/v1/stories/${encodeURIComponent(storyId)}/messages/${encodeURIComponent(msgId)}/variants/${variantIndex}`,
          { method: "POST" }
        );
        const story = this.getStory(storyId);
        if (story) {
          const idx = story.messages.findIndex((m) => m.id === msgId);
          if (idx >= 0) story.messages[idx] = updated;
        }
        return updated;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      const msg = story.messages.find((m) => m.id === msgId);
      if (!msg) return null;
      if (variantIndex >= 0 && variantIndex < msg.variants.length) msg.active_variant = variantIndex;
      return msg;
    }

    async rewindStory(storyId, toMsgId) {
      if (this.isLive()) {
        const updated = await this._requestJson(`/api/v1/stories/${encodeURIComponent(storyId)}/rewind`, {
          method: "POST",
          body: JSON.stringify({ to_message_id: toMsgId })
        });
        this._replaceStoryInCache(updated);
        return updated;
      }
      const story = this.getStory(storyId);
      if (!story) return null;
      const idx = story.messages.findIndex((m) => m.id === toMsgId);
      if (idx >= 0) story.messages = story.messages.slice(0, idx + 1);
      return story;
    }

    async stopStreaming() {
      if (this.isLive() && this._activeStoryIdForStop) {
        try {
          await fetch(`/api/v1/stories/${encodeURIComponent(this._activeStoryIdForStop)}/stop`, {
            method: "POST",
            credentials: "same-origin"
          });
        } catch (_e) {
          // ignore
        }
      }
      if (this.activeStreamCancel) {
        this.activeStreamCancel();
        this.activeStreamCancel = null;
      }
    }

    async streamUserMessage(storyId, content, targetCharId, userPersonaId, callbacks) {
      const story = this.getStory(storyId);
      if (!story) return;

      if (this.isLive()) {
        const controller = new AbortController();
        this._activeStoryIdForStop = storyId;
        this.activeStreamCancel = () => controller.abort();

        try {
          const resp = await fetch(`/api/v1/stories/${encodeURIComponent(storyId)}/messages/stream`, {
            method: "POST",
            credentials: "same-origin",
            headers: { "Content-Type": "application/json" },
            signal: controller.signal,
            body: JSON.stringify({
              content,
              user_persona_id: userPersonaId || story.user_persona_id,
              target_character_id: targetCharId || null
            })
          });

          if (!resp.ok) {
            let errData = null;
            try { errData = await resp.json(); } catch (_e) { errData = null; }
            const code = (errData && errData.error && errData.error.code) || "HTTP_ERROR";
            const msg = (errData && errData.error && errData.error.message) || `Errore ${resp.status}`;
            if (callbacks.onError) callbacks.onError(code, msg);
            return;
          }

          // Inserisce subito il messaggio utente e il segnaposto AI nella cache locale
          const persona = this.getPersona(userPersonaId || story.user_persona_id);
          story.messages.push({
            id: "temp_u_" + Date.now(),
            role: "user",
            speaker_id: persona.id,
            speaker_name: persona.name,
            avatar_initials: persona.avatar_initials || "TU",
            avatar_accent: persona.avatar_accent || "#8E8578",
            active_variant: 0,
            variants: [content],
            timestamp: nowTime()
          });

          let liveAiMsg = null;
          await readSseStream(resp, async (evt, data) => {
            if (evt === "message_start") {
              const ch = this.state.characters.find((c) => c.id === data.speaker_id);
              liveAiMsg = {
                id: data.message_id,
                role: "assistant",
                speaker_id: data.speaker_id,
                speaker_name: data.speaker_name,
                avatar_initials: ch ? ch.avatar_initials : "AI",
                avatar_accent: ch ? ch.avatar_accent : "#D4A359",
                active_variant: data.variant_index || 0,
                variants: [""],
                timestamp: nowTime()
              };
              story.messages.push(liveAiMsg);
              if (callbacks.onStart) callbacks.onStart(liveAiMsg);
            } else if (evt === "token" && liveAiMsg) {
              liveAiMsg.variants[liveAiMsg.active_variant] += data.delta || "";
              if (callbacks.onToken) callbacks.onToken(liveAiMsg);
            } else if (evt === "message_done") {
              await this.refreshStory(storyId);
              if (callbacks.onDone) callbacks.onDone(liveAiMsg, false);
            } else if (evt === "director_status") {
              this.state.system.director.status = data.status === "updating" ? "updating" : "idle";
              if (data.status === "ready") await this.refreshStory(storyId);
              if (callbacks.onDirectorStatus) callbacks.onDirectorStatus(data.status);
            } else if (evt === "error") {
              if (callbacks.onError) callbacks.onError(data.code || "STREAM_ERROR", data.message || "Errore durante lo streaming.");
            }
          });
        } catch (err) {
          if (err && err.name === "AbortError") {
            await this.refreshStory(storyId);
            if (callbacks.onDone) callbacks.onDone(null, true);
          } else if (callbacks.onError) {
            callbacks.onError("NETWORK_ERROR", (err && err.message) || "Connessione al motore locale interrotta.");
          }
        } finally {
          this.activeStreamCancel = null;
          this._activeStoryIdForStop = null;
        }
        return;
      }

      // Modalità dimostrativa (file://)
      const persona = this.getPersona(userPersonaId || story.user_persona_id);
      story.messages.push({
        id: "msg_u_" + Date.now(),
        role: "user",
        speaker_id: persona.id,
        speaker_name: persona.name,
        avatar_initials: persona.avatar_initials || (persona.name || "TU").slice(0, 2).toUpperCase(),
        avatar_accent: persona.avatar_accent || "#8E8578",
        active_variant: 0,
        variants: [content],
        timestamp: nowTime()
      });

      const speaker = this._pickSpeaker(story, targetCharId);
      const aiMsg = {
        id: "msg_a_" + (Date.now() + 1),
        role: "assistant",
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        avatar_initials: speaker.avatar_initials,
        avatar_accent: speaker.avatar_accent,
        active_variant: 0,
        variants: [""],
        timestamp: nowTime()
      };
      story.messages.push(aiMsg);
      const fullReply = buildSimulatedReply(story, speaker, content, story.messages.length);
      this._runSimulatedStream(story, aiMsg, 0, fullReply, content, callbacks);
    }

    async regenerateMessage(storyId, msgId, callbacks) {
      const story = this.getStory(storyId);
      if (!story) return;

      if (this.isLive()) {
        const controller = new AbortController();
        this._activeStoryIdForStop = storyId;
        this.activeStreamCancel = () => controller.abort();
        try {
          const resp = await fetch(
            `/api/v1/stories/${encodeURIComponent(storyId)}/messages/${encodeURIComponent(msgId)}/regenerate`,
            { method: "POST", credentials: "same-origin", signal: controller.signal }
          );
          if (!resp.ok) {
            let errData = null;
            try { errData = await resp.json(); } catch (_e) { errData = null; }
            const code = (errData && errData.error && errData.error.code) || "HTTP_ERROR";
            const msg = (errData && errData.error && errData.error.message) || `Errore ${resp.status}`;
            if (callbacks.onError) callbacks.onError(code, msg);
            return;
          }
          const targetMsg = story.messages.find((m) => m.id === msgId);
          await readSseStream(resp, async (evt, data) => {
            if (evt === "message_start" && targetMsg) {
              targetMsg.variants.push("");
              targetMsg.active_variant = targetMsg.variants.length - 1;
              if (callbacks.onStart) callbacks.onStart(targetMsg);
            } else if (evt === "token" && targetMsg) {
              targetMsg.variants[targetMsg.active_variant] += data.delta || "";
              if (callbacks.onToken) callbacks.onToken(targetMsg);
            } else if (evt === "message_done") {
              await this.refreshStory(storyId);
              if (callbacks.onDone) callbacks.onDone(targetMsg, false);
            }
          });
        } catch (err) {
          if (err && err.name === "AbortError") {
            await this.refreshStory(storyId);
            if (callbacks.onDone) callbacks.onDone(null, true);
          } else if (callbacks.onError) {
            callbacks.onError("NETWORK_ERROR", (err && err.message) || "Errore durante la rigenerazione.");
          }
        } finally {
          this.activeStreamCancel = null;
          this._activeStoryIdForStop = null;
        }
        return;
      }

      const idx = story.messages.findIndex((m) => m.id === msgId);
      if (idx < 0) return;
      const msg = story.messages[idx];
      if (msg.role !== "assistant") return;
      const prevUser = story.messages.slice(0, idx).reverse().find((m) => m.role === "user");
      const speaker = this.state.characters.find((c) => c.id === msg.speaker_id) || this.state.characters[0];
      const newVariantIdx = msg.variants.length;
      msg.variants.push("");
      msg.active_variant = newVariantIdx;
      const fullReply = buildSimulatedReply(
        story,
        speaker,
        prevUser ? prevUser.variants[prevUser.active_variant] : "",
        newVariantIdx + 1
      );
      this._runSimulatedStream(story, msg, newVariantIdx, fullReply, "", callbacks);
    }

    _pickSpeaker(story, targetCharId) {
      if (targetCharId) {
        const chosen = this.state.characters.find((c) => c.id === targetCharId);
        if (chosen) return chosen;
      }
      const activeChars = story.active_character_ids
        .map((id) => this.state.characters.find((c) => c.id === id))
        .filter(Boolean);
      if (!activeChars.length) return this.state.characters[0];
      if (activeChars.length === 1) return activeChars[0];
      const lastAi = story.messages.slice().reverse().find((m) => m.role === "assistant");
      if (lastAi) {
        const alt = activeChars.find((c) => c.id !== lastAi.speaker_id);
        if (alt) return alt;
      }
      return activeChars[0];
    }

    _runSimulatedStream(story, msg, variantIdx, fullText, userContent, callbacks) {
      if (this.activeStreamCancel) {
        this.activeStreamCancel();
        this.activeStreamCancel = null;
      }
      const tokens = fullText.split(/(\s+)/);
      let cursor = 0;
      let cancelled = false;
      if (callbacks.onStart) callbacks.onStart(msg);

      const interval = setInterval(() => {
        if (cancelled) {
          clearInterval(interval);
          return;
        }
        const chunk = tokens.slice(cursor, cursor + 3).join("");
        cursor += 3;
        msg.variants[variantIdx] += chunk;
        if (callbacks.onToken) callbacks.onToken(msg);
        if (cursor >= tokens.length) {
          clearInterval(interval);
          this.activeStreamCancel = null;
          if (callbacks.onDone) callbacks.onDone(msg, false);
          this._runSimulatedDirector(story, userContent, callbacks);
        }
      }, 45);

      this.activeStreamCancel = () => {
        cancelled = true;
        clearInterval(interval);
        if (callbacks.onDone) callbacks.onDone(msg, true);
      };
    }

    _runSimulatedDirector(story, userContent, callbacks) {
      if (!this.state.system.director.enabled || !story.settings.director_enabled) return;
      this.state.system.director.status = "updating";
      if (callbacks.onDirectorStatus) callbacks.onDirectorStatus("updating");
      setTimeout(() => {
        this.state.system.director.status = "idle";
        if (!story.memory.locked_by_user && userContent) {
          const clean = userContent.replace(/\*[^*]*\*/g, "").trim();
          if (clean) {
            const snippet = clean.slice(0, 90);
            if (!story.memory.summary.includes(snippet)) {
              story.memory.summary = story.memory.summary.trim() + ` Ultimo sviluppo: «${snippet}${clean.length > 90 ? "…" : ""}».`;
            }
          }
        }
        story.memory.updated_at = new Date().toISOString();
        if (callbacks.onDirectorStatus) callbacks.onDirectorStatus("ready");
      }, 1100);
    }

    getExportUrl(storyId, format) {
      return `/api/v1/stories/${encodeURIComponent(storyId)}/export?format=${encodeURIComponent(format)}`;
    }

    buildExportContent(storyId, format) {
      const story = this.getStory(storyId);
      if (!story) return null;
      const styleObj = window.ProjectMaster.LITERARY_STYLES.find((s) => s.id === story.settings.literary_style);
      const styleLabel = styleObj ? styleObj.label : story.settings.literary_style;
      const safeSlug = story.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "storia";

      if (format === "txt") {
        const lines = [
          story.title.toUpperCase(),
          `Stile: ${styleLabel} | Esplicito: ${story.settings.explicit_mode ? "ON" : "OFF"}`,
          "=".repeat(60),
          ""
        ];
        story.messages.forEach((m) => {
          lines.push(`[${m.speaker_name} — ${m.timestamp}]`);
          lines.push(m.variants[m.active_variant]);
          lines.push("");
        });
        return { filename: `${safeSlug}.txt`, mime: "text/plain;charset=utf-8", content: lines.join("\n") };
      }

      if (format === "html") {
        const esc = (v) => String(v == null ? "" : v)
          .replace(/&/g, "&amp;")
          .replace(/</g, "&lt;")
          .replace(/>/g, "&gt;")
          .replace(/"/g, "&quot;");
        const blocks = story.messages.map((m) => {
          const escaped = esc(m.variants[m.active_variant]).replace(/\*([^*]+)\*/g, "<em>$1</em>");
          return `<article class="turn"><h3>${esc(m.speaker_name)}</h3><p>${escaped}</p></article>`;
        }).join("\n");
        const html = `<!DOCTYPE html>
<html lang="it">
<head>
<meta charset="utf-8">
<title>${esc(story.title)} — AI Chara-Play</title>
<style>
  body { font-family: Georgia, serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #222; line-height: 1.75; }
  h1 { border-bottom: 1px solid #ccc; padding-bottom: 10px; }
  .meta { color: #666; font-family: sans-serif; font-size: 13px; margin-bottom: 28px; }
  .turn { margin-bottom: 22px; }
  .turn h3 { font-family: sans-serif; font-size: 14px; margin: 0 0 6px; color: #6e4e1f; }
  .turn p { margin: 0; white-space: pre-wrap; }
  em { color: #555; }
</style>
</head>
<body>
  <h1>${esc(story.title)}</h1>
  <div class="meta">Stile letterario: ${esc(styleLabel)} · Modalità Esplicita: ${story.settings.explicit_mode ? "Attiva" : "Disattiva"} · Esportato da AI Chara-Play</div>
  ${blocks}
</body>
</html>`;
        return { filename: `${safeSlug}.html`, mime: "text/html;charset=utf-8", content: html };
      }

      const md = [
        `# ${story.title}`,
        "",
        `> **Stile letterario:** ${styleLabel}  `,
        `> **Modalità Esplicita:** ${story.settings.explicit_mode ? "ON" : "OFF"}`,
        "",
        "---",
        ""
      ];
      story.messages.forEach((m) => {
        md.push(`### ${m.speaker_name}`);
        md.push("");
        md.push(m.variants[m.active_variant]);
        md.push("");
      });
      return { filename: `${safeSlug}.md`, mime: "text/markdown;charset=utf-8", content: md.join("\n") };
    }
  }

  window.ProjectMaster.api = new LocalApiClient();
})();
