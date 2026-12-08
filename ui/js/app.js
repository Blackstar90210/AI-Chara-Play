/* ==========================================================================
   AI Chara-Play — Controller Interfaccia "Salotto Letterario" (Live + Mock)
   Autore: Viola (viola-ui-roleplay)
   ========================================================================== */

(function () {
  const api = window.ProjectMaster.api;
  const LITERARY_STYLES = window.ProjectMaster.LITERARY_STYLES;

  const ui = {
    activeStoryId: null,
    leftTab: "stories",
    rightTab: "regia",
    editingMsgId: null,
    isStreaming: false,
    streamingMsgId: null,
    mobilePreview: false,
    editorSubmitHandler: null
  };

  function escapeHtml(str) {
    return String(str == null ? "" : str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function formatNarrativeHtml(rawText) {
    const safe = escapeHtml(rawText);
    return safe
      .replace(/\*([^*]+)\*/g, '<span class="narrative-action">$1</span>')
      .replace(/(«[^»]+»)/g, '<span class="narrative-dialogue">$1</span>');
  }

  function showToast(message) {
    const container = document.getElementById("toastContainer");
    const el = document.createElement("div");
    el.className = "toast";
    el.textContent = message;
    container.appendChild(el);
    setTimeout(() => { el.remove(); }, 3400);
  }

  function isCompactViewport() {
    return ui.mobilePreview || window.innerWidth <= 960;
  }

  function closeDrawers() {
    document.getElementById("sidebarLeft").classList.remove("drawer-open");
    document.getElementById("sidebarRight").classList.remove("drawer-open");
    document.getElementById("drawerBackdrop").classList.remove("open");
  }

  function openModal(id) {
    document.getElementById(id).classList.add("open");
  }

  function closeModal(id) {
    document.getElementById(id).classList.remove("open");
  }

  function closeAllModals() {
    document.querySelectorAll(".modal-backdrop.open").forEach((m) => m.classList.remove("open"));
  }

  function ensureActiveStory() {
    const stories = api.getStateSnapshot().stories || [];
    if (!stories.length) {
      ui.activeStoryId = null;
      return null;
    }
    if (!ui.activeStoryId || !stories.some((s) => s.id === ui.activeStoryId)) {
      ui.activeStoryId = stories[0].id;
    }
    return api.getStory(ui.activeStoryId);
  }

  function applyVisualPreferences() {
    const state = api.getStateSnapshot();
    const story = ensureActiveStory();
    document.body.dataset.theme = state.preferences.theme || "dark";
    document.body.dataset.font = state.preferences.font_family || "serif";
    document.body.dataset.explicit = story && story.settings.explicit_mode ? "true" : "false";
    document.documentElement.style.setProperty("--reader-font-size", (state.preferences.font_size_px || 17) + "px");
    document.documentElement.style.setProperty("--reader-line-height", String(state.preferences.line_height || 1.75));

    const brandSub = document.getElementById("brandModeSub");
    if (brandSub) {
      brandSub.textContent = api.isLive()
        ? "Salotto Letterario · Motore Locale (SQLite)"
        : "Salotto Letterario · Modalità Dimostrativa";
    }

    // Nasconde "Collega Smartphone" sui dispositivi remoti e mostra "Disconnetti" sullo smartphone
    const btnRemote = document.getElementById("btnOpenRemote");
    if (btnRemote) {
      btnRemote.style.display = api.isLocalhost ? "" : "none";
    }
    const btnLogout = document.getElementById("btnRemoteLogout");
    if (btnLogout) {
      btnLogout.style.display = (api.isLive() && !api.isLocalhost) ? "inline-flex" : "none";
    }
    const btnImport = document.getElementById("btnImportLocalGguf");
    if (btnImport) {
      btnImport.style.display = api.isLocalhost ? "" : "none";
    }
    renderUpdateBadge();
  }

  function renderUpdateBadge() {
    const state = api.getStateSnapshot();
    const upd = state.updates;
    const version = (upd && upd.current_version) || (state.system && state.system.app_version) || "1.0.0";
    const lbl = document.getElementById("btnUpdatesLabel");
    if (lbl) {
      lbl.textContent = (upd && upd.update_available) ? `Aggiorna v${upd.latest_version}` : `v${version}`;
    }
    const dot = document.getElementById("btnUpdatesDot");
    if (dot) {
      dot.style.display = (upd && upd.update_available) ? "inline-block" : "none";
    }
    const btnCheck = document.getElementById("btnCheckUpdatesNow");
    if (btnCheck) {
      btnCheck.style.display = api.isLocalhost ? "" : "none";
    }
    const btnPickZip = document.getElementById("btnPickLocalUpdateZip");
    if (btnPickZip) {
      btnPickZip.style.display = api.isLocalhost ? "" : "none";
    }
  }

  function describeInstanceStatus(status) {
    switch (status) {
      case "ready": return "Pronto";
      case "idle": return "Pronto (background)";
      case "updating": return "Aggiornamento in corso...";
      case "starting": return "Avvio in corso...";
      case "disabled": return "Disattivato";
      case "missing_model": return "Nessun modello selezionato";
      case "missing_runtime": return "Motore llama-server da preparare";
      case "error": return "Errore avvio";
      default: return "Fermo";
    }
  }

  /* ========================================================================
     Colonna Sinistra (Storie, Personaggi Utente/AI, Scenari)
     ======================================================================== */
  function renderLeftPanel() {
    const state = api.getStateSnapshot();
    const container = document.getElementById("leftPanelContent");
    const story = ensureActiveStory();

    document.querySelectorAll("[data-left-tab]").forEach((btn) => {
      const active = btn.dataset.leftTab === ui.leftTab;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", active ? "true" : "false");
    });

    if (ui.leftTab === "stories") {
      const itemsHtml = state.stories.map((s) => {
        const active = s.id === ui.activeStoryId ? "active" : "";
        const userPersona = api.getPersona(s.user_persona_id);
        const charNames = (s.active_character_ids || [])
          .map((id) => {
            const c = state.characters.find((x) => x.id === id);
            return c ? c.name.split(" ")[0] : "";
          })
          .filter(Boolean)
          .join(", ");
        const expTag = s.settings.explicit_mode ? " · Esplicito ON" : "";
        return `
          <div class="list-item ${active}" style="gap:6px;">
            <div class="list-item-row">
              <button data-select-story="${escapeHtml(s.id)}" type="button" style="background:none;border:none;padding:0;text-align:left;flex:1;min-width:0;">
                <span class="list-item-title">${escapeHtml(s.title)}</span>
              </button>
              <div style="display:flex;align-items:center;gap:6px;">
                ${s.settings.explicit_mode ? '<span class="dot dot-explicit" title="Modalità Esplicita attiva"></span>' : ""}
                ${state.stories.length > 1
                  ? `<button class="btn btn-xs btn-ghost" data-delete-story="${escapeHtml(s.id)}" type="button" title="Elimina storia">✕</button>`
                  : ""}
              </div>
            </div>
            <button data-select-story="${escapeHtml(s.id)}" type="button" style="background:none;border:none;padding:0;text-align:left;">
              <span class="list-item-sub">Tu: ${escapeHtml(userPersona ? userPersona.name.split(" ")[0] : "Utente")} · AI: ${escapeHtml(charNames)} · ${s.messages.length} turni${expTag}</span>
            </button>
          </div>
        `;
      }).join("");

      const actorInstalled = (state.models || []).filter((m) => m.role === "actor" && (m.status === "installed" || m.status === "active"));
      const directorInstalled = (state.models || []).filter((m) => m.role === "director" && (m.status === "installed" || m.status === "active"));

      container.innerHTML = `
        <button class="btn btn-primary btn-block" id="btnNewStory" type="button">+ Nuova Storia</button>
        <div class="list-stack">${itemsHtml}</div>
        <div class="panel-card" style="margin-top:auto;">
          <div class="panel-heading">
            <h3 class="panel-title">Strumenti Rapidi</h3>
          </div>
          <button class="btn btn-sm btn-block" id="btnLeftModels" type="button">Gestore Modelli AI (.gguf)</button>
          ${api.isLocalhost ? '<button class="btn btn-sm btn-soft btn-block" id="btnLeftRemote" type="button">Collega Smartphone (QR + PIN)</button>' : ""}
        </div>
      `;

      container.querySelector("#btnNewStory").addEventListener("click", openNewStoryModal);
      container.querySelector("#btnLeftModels").addEventListener("click", () => { closeDrawers(); openModelsModal(); });
      const leftRemote = container.querySelector("#btnLeftRemote");
      if (leftRemote) leftRemote.addEventListener("click", () => { closeDrawers(); openRemoteModal(); });

      container.querySelectorAll("[data-select-story]").forEach((btn) => {
        btn.addEventListener("click", () => {
          ui.activeStoryId = btn.dataset.selectStory;
          ui.editingMsgId = null;
          closeDrawers();
          renderAll();
        });
      });

      container.querySelectorAll("[data-delete-story]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          const target = api.getStory(btn.dataset.deleteStory);
          if (!target) return;
          if (!window.confirm(`Vuoi eliminare definitivamente la storia «${target.title}»?`)) return;
          const res = await api.deleteStory(target.id);
          if (!res.ok) {
            showToast(res.message);
          } else {
            ensureActiveStory();
            renderAll();
            showToast("Storia eliminata.");
          }
        });
      });
      return;
    }

    if (ui.leftTab === "characters") {
      const activeUserPersonaId = story ? story.user_persona_id : (api.getDefaultPersona() && api.getDefaultPersona().id);
      const personasHtml = state.personas.map((p) => {
        const isUsedHere = p.id === activeUserPersonaId;
        const initials = p.avatar_initials || (p.name || "TU").slice(0, 2).toUpperCase();
        return `
          <div class="panel-card ${isUsedHere ? "panel-card-explicit" : ""}" style="gap:8px;">
            <div class="list-item-row">
              <div style="display:flex;align-items:center;gap:9px;min-width:0;">
                <div class="avatar" style="background:${escapeHtml(p.avatar_accent || "#8E8578")};">${escapeHtml(initials)}</div>
                <div style="min-width:0;">
                  <div class="list-item-title">${escapeHtml(p.name)}</div>
                  <div class="list-item-sub">${escapeHtml(p.role_summary)}</div>
                </div>
              </div>
            </div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center;">
              ${isUsedHere
                ? `<span class="pill pill-accent" style="font-size:11px;padding:2px 8px;">✓ In uso qui</span>`
                : `<button class="btn btn-xs btn-soft" data-use-persona="${escapeHtml(p.id)}" type="button">Usa in questa storia</button>`}
              ${p.is_default
                ? `<span class="pill" style="font-size:11px;padding:2px 8px;">Predefinito</span>`
                : `<button class="btn btn-xs btn-ghost" data-default-persona="${escapeHtml(p.id)}" type="button">Imposta predefinito</button>`}
              <button class="btn btn-xs btn-ghost" data-edit-persona="${escapeHtml(p.id)}" type="button">Modifica</button>
              ${state.personas.length > 1
                ? `<button class="btn btn-xs btn-ghost" data-delete-persona="${escapeHtml(p.id)}" type="button" title="Elimina personaggio utente">Elimina</button>`
                : ""}
            </div>
          </div>
        `;
      }).join("");

      const charsHtml = state.characters.map((c) => {
        const inScene = story && story.active_character_ids.includes(c.id);
        return `
          <div class="panel-card" style="gap:8px;">
            <div class="list-item-row">
              <div style="display:flex;align-items:center;gap:9px;min-width:0;">
                <div class="avatar" style="background:${escapeHtml(c.avatar_accent)};">${escapeHtml(c.avatar_initials)}</div>
                <div style="min-width:0;">
                  <div class="list-item-title">${escapeHtml(c.name)}</div>
                  <div class="list-item-sub">${escapeHtml(c.subtitle)}</div>
                </div>
              </div>
            </div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;">
              <button class="btn btn-xs ${inScene ? "btn-soft" : ""}" data-toggle-char-scene="${escapeHtml(c.id)}" type="button">
                ${inScene ? "✓ In scena" : "+ Metti in scena"}
              </button>
              <button class="btn btn-xs btn-ghost" data-edit-char="${escapeHtml(c.id)}" type="button">Modifica scheda</button>
            </div>
          </div>
        `;
      }).join("");

      const actorInstalled = (state.models || []).filter((m) => m.role === "actor" && (m.status === "installed" || m.status === "active"));
      const directorInstalled = (state.models || []).filter((m) => m.role === "director" && (m.status === "installed" || m.status === "active"));

      container.innerHTML = `
        <div class="panel-heading">
          <h3 class="panel-title">I Tuoi Personaggi (Utente)</h3>
          <button class="btn btn-xs btn-primary" id="btnAddPersona" type="button">+ Nuovo</button>
        </div>
        <p class="help-note">Puoi creare più identità tue e scegliere chi interpretare in ogni storia o singolo turno.</p>
        <div class="list-stack">${personasHtml}</div>

        <div class="panel-heading" style="margin-top:6px;">
          <h3 class="panel-title">Personaggi AI</h3>
          <button class="btn btn-xs btn-primary" id="btnAddChar" type="button">+ Nuovo</button>
        </div>
        <div class="list-stack">${charsHtml}</div>
      `;

      container.querySelector("#btnAddPersona").addEventListener("click", () => openPersonaModal(null));
      container.querySelectorAll("[data-use-persona]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          await api.setStoryUserPersona(ui.activeStoryId, btn.dataset.usePersona);
          renderAll();
          showToast("Personaggio utente della storia cambiato.");
        });
      });
      container.querySelectorAll("[data-default-persona]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          await api.setDefaultPersona(btn.dataset.defaultPersona);
          renderAll();
          showToast("Personaggio predefinito aggiornato.");
        });
      });
      container.querySelectorAll("[data-edit-persona]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const p = state.personas.find((x) => x.id === btn.dataset.editPersona);
          openPersonaModal(p);
        });
      });
      container.querySelectorAll("[data-delete-persona]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          const p = state.personas.find((x) => x.id === btn.dataset.deletePersona);
          if (!p) return;
          if (!window.confirm(`Vuoi eliminare il tuo personaggio «${p.name}»?`)) return;
          const res = await api.deletePersona(p.id);
          if (!res.ok) showToast(res.message);
          else {
            renderAll();
            showToast(`Personaggio «${p.name}» eliminato.`);
          }
        });
      });
      container.querySelector("#btnAddChar").addEventListener("click", () => openCharacterModal(null));
      container.querySelectorAll("[data-toggle-char-scene]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          await api.toggleCharacterInStory(ui.activeStoryId, btn.dataset.toggleCharScene);
          renderAll();
          showToast("Personaggi AI in scena aggiornati.");
        });
      });
      container.querySelectorAll("[data-edit-char]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const ch = state.characters.find((c) => c.id === btn.dataset.editChar);
          openCharacterModal(ch);
        });
      });
      return;
    }

    if (ui.leftTab === "scenarios") {
      const scensHtml = state.scenarios.map((sc) => `
        <div class="panel-card" style="gap:8px;">
          <div class="list-item-title">${escapeHtml(sc.title)}</div>
          <div class="list-item-sub">${escapeHtml(sc.setting)}</div>
          <p class="help-note">${escapeHtml(sc.opening_premise)}</p>
          <div style="display:flex;gap:6px;">
            <button class="btn btn-xs btn-soft" data-start-scenario="${escapeHtml(sc.id)}" type="button">Avvia storia qui</button>
            <button class="btn btn-xs btn-ghost" data-edit-scenario="${escapeHtml(sc.id)}" type="button">Modifica</button>
          </div>
        </div>
      `).join("");

      const actorInstalled = (state.models || []).filter((m) => m.role === "actor" && (m.status === "installed" || m.status === "active"));
      const directorInstalled = (state.models || []).filter((m) => m.role === "director" && (m.status === "installed" || m.status === "active"));

      container.innerHTML = `
        <button class="btn btn-primary btn-block" id="btnAddScenario" type="button">+ Nuovo Scenario</button>
        <div class="list-stack">${scensHtml}</div>
      `;

      container.querySelector("#btnAddScenario").addEventListener("click", () => openScenarioModal(null));
      container.querySelectorAll("[data-start-scenario]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          const sc = state.scenarios.find((s) => s.id === btn.dataset.startScenario);
          if (!sc) return;
          const created = await api.createStory({
            title: sc.title,
            scenarioId: sc.id,
            userPersonaId: api.getDefaultPersona() && api.getDefaultPersona().id,
            characterIds: sc.recommended_character_ids
          });
          ui.activeStoryId = created.id;
          closeDrawers();
          renderAll();
          showToast(`Nuova storia avviata in «${sc.title}».`);
        });
      });
      container.querySelectorAll("[data-edit-scenario]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const sc = state.scenarios.find((s) => s.id === btn.dataset.editScenario);
          openScenarioModal(sc);
        });
      });
    }
  }

  /* ========================================================================
     Colonna Centrale (Area Narrativa & Controlli Chat)
     ======================================================================== */
  function renderCenterStage() {
    const state = api.getStateSnapshot();
    const story = ensureActiveStory();
    if (!story) return;

    const scenario = state.scenarios.find((s) => s.id === story.scenario_id);
    const styleObj = LITERARY_STYLES.find((s) => s.id === story.settings.literary_style);
    const activeChars = (story.active_character_ids || [])
      .map((id) => state.characters.find((c) => c.id === id))
      .filter(Boolean);
    const userPersona = api.getPersona(story.user_persona_id);

    document.getElementById("storyTitle").textContent = story.title;
    document.getElementById("storyMeta").innerHTML = `
      <span>Tu: <strong>${escapeHtml(userPersona ? userPersona.name : "Utente")}</strong></span>
      <span>·</span>
      <span>Stile: <strong>${escapeHtml(styleObj ? styleObj.label : story.settings.literary_style)}</strong></span>
      <span>·</span>
      <span>AI: ${escapeHtml(activeChars.map((c) => c.name.split(" ")[0]).join(", "))}</span>
    `;

    const expPill = document.getElementById("headerExplicitPill");
    const expDot = document.getElementById("headerExplicitDot");
    const expText = document.getElementById("headerExplicitText");
    expPill.classList.toggle("pill-explicit-on", Boolean(story.settings.explicit_mode));
    expDot.className = story.settings.explicit_mode ? "dot dot-explicit" : "dot";
    expText.textContent = story.settings.explicit_mode ? "Esplicito ON" : "Esplicito OFF";

    const userPersonaSelect = document.getElementById("userPersonaSelect");
    userPersonaSelect.innerHTML = state.personas.map((p) =>
      `<option value="${escapeHtml(p.id)}" ${userPersona && p.id === userPersona.id ? "selected" : ""}>${escapeHtml(p.name)}</option>`
    ).join("");

    const targetWrap = document.getElementById("speakerTargetWrap");
    const targetSelect = document.getElementById("speakerTargetSelect");
    if (activeChars.length > 1) {
      targetWrap.style.display = "flex";
      const prevVal = targetSelect.value;
      targetSelect.innerHTML = `<option value="">Naturale (scena)</option>` +
        activeChars.map((c) => `<option value="${escapeHtml(c.id)}">${escapeHtml(c.name)}</option>`).join("");
      if (activeChars.some((c) => c.id === prevVal)) targetSelect.value = prevVal;
    } else {
      targetWrap.style.display = "none";
      targetSelect.innerHTML = "";
    }

    const dirLabel = document.getElementById("directorLiveLabel");
    if (!state.system.director.enabled || !story.settings.director_enabled) {
      dirLabel.textContent = "Regista (RAM): disattivato";
    } else {
      dirLabel.textContent = `Regista (RAM): ${describeInstanceStatus(state.system.director.status)}`;
    }
    const actorStatusTxt = describeInstanceStatus(state.system.actor.status);
    const vramUsedGb = (state.system.hardware_profile.vram_used_mb / 1024).toFixed(1);
    const vramTotalGb = (state.system.hardware_profile.vram_total_mb / 1024).toFixed(0);
    document.getElementById("actorLiveLabel").textContent =
      `Attore (VRAM): ${actorStatusTxt} · ${vramUsedGb}/${vramTotalGb} GB`;

    const container = document.getElementById("narrativeContainer");
    const bannerHtml = scenario ? `
      <div class="scene-banner">
        <strong>Scenario:</strong> ${escapeHtml(scenario.setting)} ${escapeHtml(scenario.atmosphere)}
      </div>
    ` : "";

    const msgsHtml = story.messages.map((m) => {
      const isUser = m.role === "user";
      const isEditing = ui.editingMsgId === m.id;
      const isStreamingThis = ui.isStreaming && ui.streamingMsgId === m.id;
      const currentText = m.variants[m.active_variant] || "";
      const hasMultipleVariants = m.variants.length > 1;

      const bodyHtml = isEditing
        ? `
          <textarea class="msg-edit-box" id="editBox_${escapeHtml(m.id)}">${escapeHtml(currentText)}</textarea>
          <div style="display:flex;gap:8px;margin-top:8px;">
            <button class="btn btn-xs btn-primary" data-save-edit="${escapeHtml(m.id)}" type="button">Salva modifica</button>
            <button class="btn btn-xs" data-cancel-edit="true" type="button">Annulla</button>
          </div>
        `
        : `<div class="msg-body">${formatNarrativeHtml(currentText)}${isStreamingThis ? '<span class="streaming-cursor"></span>' : ""}</div>`;

      const variantPagerHtml = (!isUser && hasMultipleVariants) ? `
        <span class="variant-pager" title="Naviga tra le varianti generate">
          <button data-variant-prev="${escapeHtml(m.id)}" ${m.active_variant === 0 ? "disabled" : ""} type="button">‹</button>
          <span>${m.active_variant + 1} / ${m.variants.length}</span>
          <button data-variant-next="${escapeHtml(m.id)}" ${m.active_variant === m.variants.length - 1 ? "disabled" : ""} type="button">›</button>
        </span>
      ` : "";

      return `
        <article class="msg ${isUser ? "msg-user" : "msg-ai"}" data-msg-id="${escapeHtml(m.id)}">
          <div class="msg-header">
            <div class="msg-speaker">
              <div class="avatar avatar-sm" style="background:${escapeHtml(m.avatar_accent)};">${escapeHtml(m.avatar_initials)}</div>
              <div>
                <span class="msg-name">${escapeHtml(m.speaker_name)}</span>
                <span class="msg-role-tag">· ${isUser ? "Tu" : "AI Attore"} · ${escapeHtml(m.timestamp)}</span>
              </div>
            </div>
            ${variantPagerHtml}
          </div>
          ${bodyHtml}
          ${!isEditing ? `
            <div class="msg-footer">
              <div class="msg-actions">
                ${!isUser ? `<button class="btn btn-xs btn-ghost" data-regen-msg="${escapeHtml(m.id)}" ${ui.isStreaming ? "disabled" : ""} type="button">↻ Rigenera</button>` : ""}
                <button class="btn btn-xs btn-ghost" data-edit-msg="${escapeHtml(m.id)}" ${ui.isStreaming ? "disabled" : ""} type="button">✎ Modifica</button>
                <button class="btn btn-xs btn-ghost" data-rewind-msg="${escapeHtml(m.id)}" ${ui.isStreaming ? "disabled" : ""} type="button">↩ Torna a questo punto</button>
              </div>
            </div>
          ` : ""}
        </article>
      `;
    }).join("");

    container.innerHTML = bannerHtml + msgsHtml;

    container.querySelectorAll("[data-edit-msg]").forEach((btn) => {
      btn.addEventListener("click", () => {
        ui.editingMsgId = btn.dataset.editMsg;
        renderCenterStage();
      });
    });

    container.querySelectorAll("[data-cancel-edit]").forEach((btn) => {
      btn.addEventListener("click", () => {
        ui.editingMsgId = null;
        renderCenterStage();
      });
    });

    container.querySelectorAll("[data-save-edit]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const msgId = btn.dataset.saveEdit;
        const box = document.getElementById("editBox_" + msgId);
        if (box) {
          await api.editMessage(ui.activeStoryId, msgId, box.value);
          ui.editingMsgId = null;
          renderCenterStage();
          showToast("Messaggio modificato e salvato.");
        }
      });
    });

    container.querySelectorAll("[data-variant-prev]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const msg = story.messages.find((x) => x.id === btn.dataset.variantPrev);
        if (msg) {
          await api.setMessageVariant(ui.activeStoryId, msg.id, msg.active_variant - 1);
          renderCenterStage();
        }
      });
    });

    container.querySelectorAll("[data-variant-next]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const msg = story.messages.find((x) => x.id === btn.dataset.variantNext);
        if (msg) {
          await api.setMessageVariant(ui.activeStoryId, msg.id, msg.active_variant + 1);
          renderCenterStage();
        }
      });
    });

    container.querySelectorAll("[data-regen-msg]").forEach((btn) => {
      btn.addEventListener("click", () => {
        triggerRegenerate(btn.dataset.regenMsg);
      });
    });

    container.querySelectorAll("[data-rewind-msg]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const msgId = btn.dataset.rewindMsg;
        const idx = story.messages.findIndex((m) => m.id === msgId);
        const toRemove = story.messages.length - 1 - idx;
        if (toRemove <= 0) {
          showToast("Questo è già l'ultimo messaggio della storia.");
          return;
        }
        if (window.confirm(`Vuoi tornare a questo punto della storia? Verranno rimossi gli ultimi ${toRemove} messaggi successivi.`)) {
          await api.rewindStory(ui.activeStoryId, msgId);
          renderAll();
          showToast("Storia riportata al punto scelto.");
        }
      });
    });
  }

  /* ========================================================================
     Colonna Destra (Regia & Paletti / Memoria & Lorebook)
     ======================================================================== */
  function renderRightPanel() {
    const state = api.getStateSnapshot();
    const story = ensureActiveStory();
    if (!story) return;

    document.querySelectorAll("[data-right-tab]").forEach((btn) => {
      const active = btn.dataset.rightTab === ui.rightTab;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", active ? "true" : "false");
    });

    const container = document.getElementById("rightPanelContent");

    if (ui.rightTab === "regia") {
      const activeStyle = LITERARY_STYLES.find((s) => s.id === story.settings.literary_style);
      const styleChipsHtml = LITERARY_STYLES.map((st) => `
        <button class="chip ${story.settings.literary_style === st.id ? "active" : ""}" data-pick-style="${escapeHtml(st.id)}" type="button">
          ${escapeHtml(st.label)}
        </button>
      `).join("");

      const multiCharsHtml = state.characters.map((c) => {
        const on = story.active_character_ids.includes(c.id);
        return `
          <button class="chip ${on ? "active" : ""}" data-scene-char="${escapeHtml(c.id)}" type="button">
            ${on ? "✓ " : "+ "}${escapeHtml(c.name.split(" ")[0])}
          </button>
        `;
      }).join("");

      const vramTotal = Math.max(1, state.system.hardware_profile.vram_total_mb);
      const ramTotal = Math.max(1, state.system.hardware_profile.ram_total_mb);
      const vramPct = Math.min(100, Math.round((state.system.hardware_profile.vram_used_mb / vramTotal) * 100));
      const ramPct = Math.min(100, Math.round((state.system.hardware_profile.ram_used_mb / ramTotal) * 100));
      const actorDotClass = state.system.actor.status === "ready" ? "dot-ok" : "dot-warn";
      const dirDotClass = !state.system.director.enabled
        ? ""
        : (state.system.director.status === "updating" ? "dot-warn" : (state.system.director.status === "idle" || state.system.director.status === "ready" ? "dot-ok" : "dot-warn"));

      const actorInstalled = (state.models || []).filter((m) => m.role === "actor" && (m.status === "installed" || m.status === "active"));
      const directorInstalled = (state.models || []).filter((m) => m.role === "director" && (m.status === "installed" || m.status === "active"));

      container.innerHTML = `
        <div class="panel-card ${story.settings.explicit_mode ? "panel-card-explicit" : ""}">
          <div class="switch-row">
            <div>
              <div class="list-item-title">Modalità Esplicita</div>
              <p class="help-note" style="margin-top:2px;">
                ${story.settings.explicit_mode
                  ? "Attiva: contenuti espliciti consensuali tra adulti con cura stilistica."
                  : "Disattiva: tono narrativo, romantico o drammatico senza scene esplicite."}
              </p>
            </div>
            <label class="switch" title="Attiva o disattiva la Modalità Esplicita">
              <input type="checkbox" id="switchExplicit" ${story.settings.explicit_mode ? "checked" : ""}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="panel-card">
          <div class="panel-heading">
            <h3 class="panel-title">Stile Letterario</h3>
          </div>
          <div class="chip-grid">${styleChipsHtml}</div>
          <p class="help-note">${escapeHtml(activeStyle ? activeStyle.hint : "")}</p>
          ${story.settings.literary_style === "personalizzato" ? `
            <div class="field">
              <label for="customStyleInput">Istruzione di stile personale</label>
              <textarea class="textarea" id="customStyleInput" placeholder="Es. Prosa asciutta come un romanzo poliziesco italiano anni '70...">${escapeHtml(story.settings.custom_style_prompt || "")}</textarea>
            </div>
          ` : ""}
        </div>

        <div class="panel-card">
          <div class="panel-heading">
            <h3 class="panel-title">Tu Interpreti (Utente)</h3>
          </div>
          <div class="field">
            <select class="select" id="selectStoryUserPersona">
              ${state.personas.map((p) => `<option value="${escapeHtml(p.id)}" ${p.id === story.user_persona_id ? "selected" : ""}>${escapeHtml(p.name)}</option>`).join("")}
            </select>
          </div>
          <p class="help-note">L'AI non scriverà mai azioni o parole al posto del tuo personaggio.</p>
        </div>

        <div class="panel-card">
          <div class="panel-heading">
            <h3 class="panel-title">Personaggi AI in Scena</h3>
            <span class="help-note">${story.active_character_ids.length} attivi</span>
          </div>
          <div class="chip-grid">${multiCharsHtml}</div>
          <p class="help-note">Puoi avere uno o più personaggi AI nella stessa storia.</p>
        </div>

        <div class="panel-card">
          <div class="panel-heading">
            <h3 class="panel-title">Ritmo &amp; Narrazione</h3>
          </div>
          <div class="field">
            <label for="selectPov">Punto di vista</label>
            <select class="select" id="selectPov">
              <option value="third_person" ${story.settings.pov === "third_person" ? "selected" : ""}>Terza persona (romanzo)</option>
              <option value="first_person" ${story.settings.pov === "first_person" ? "selected" : ""}>Prima persona (io narrante)</option>
            </select>
          </div>
          <div class="field">
            <label for="selectLength">Lunghezza risposte</label>
            <select class="select" id="selectLength">
              <option value="short" ${story.settings.response_length === "short" ? "selected" : ""}>Breve e scattante</option>
              <option value="medium" ${story.settings.response_length === "medium" ? "selected" : ""}>Equilibrata</option>
              <option value="long" ${story.settings.response_length === "long" ? "selected" : ""}>Estesa / Letteraria</option>
            </select>
          </div>
          <div class="field">
            <label for="selectCreativity">Creatività</label>
            <select class="select" id="selectCreativity">
              <option value="precise" ${story.settings.creativity === "precise" ? "selected" : ""}>Coerente e fedele</option>
              <option value="balanced" ${story.settings.creativity === "balanced" ? "selected" : ""}>Equilibrata</option>
              <option value="vivid" ${story.settings.creativity === "vivid" ? "selected" : ""}>Vivida e creativa</option>
            </select>
          </div>
        </div>

        <div class="panel-card">
          <div class="panel-heading">
            <h3 class="panel-title">Stato Doppia AI Locale</h3>
            <button class="btn btn-xs btn-ghost" id="btnRightModels" type="button">Modelli</button>
          </div>

          <div class="meter-group">
            <div class="meter-label">
              <span><span class="dot ${actorDotClass}" style="display:inline-block;margin-right:5px;"></span><strong>Attore</strong> (VRAM)</span>
              <span>${(state.system.hardware_profile.vram_used_mb / 1024).toFixed(1)} / ${(vramTotal / 1024).toFixed(0)} GB</span>
            </div>
            <div class="meter-track"><div class="meter-fill" style="width:${vramPct}%"></div></div>
            ${actorInstalled.length
              ? `<select class="select" id="quickSelectActorModel" style="margin-top:4px;font-size:12px;padding:6px 8px;">
                  ${!state.system.actor.model_id ? `<option value="" selected>— Seleziona modello Attore —</option>` : ""}
                  ${actorInstalled.map((m) => `<option value="${escapeHtml(m.id)}" ${m.status === "active" ? "selected" : ""}>${escapeHtml(m.name)}</option>`).join("")}
                </select>`
              : `<span class="help-note">${escapeHtml(describeInstanceStatus(state.system.actor.status))} · ${escapeHtml(state.system.actor.model_name)}</span>`}
          </div>

          <div class="meter-group" style="margin-top:4px;">
            <div class="switch-row">
              <div class="meter-label" style="flex:1;">
                <span><span class="dot ${dirDotClass}" style="display:inline-block;margin-right:5px;"></span><strong>Regista</strong> (RAM)</span>
                <span>${(state.system.hardware_profile.ram_used_mb / 1024).toFixed(1)} / ${(ramTotal / 1024).toFixed(0)} GB</span>
              </div>
              <label class="switch" style="transform:scale(0.84);" title="Attiva o disattiva l'AI Regista in RAM">
                <input type="checkbox" id="switchDirectorGlobal" ${state.system.director.enabled ? "checked" : ""}>
                <span class="switch-track"></span>
              </label>
            </div>
            <div class="meter-track"><div class="meter-fill meter-fill-ram" style="width:${ramPct}%"></div></div>
            ${(state.system.director.enabled && directorInstalled.length)
              ? `<select class="select" id="quickSelectDirectorModel" style="margin-top:4px;font-size:12px;padding:6px 8px;">
                  ${!state.system.director.model_id ? `<option value="" selected>— Seleziona modello Regista —</option>` : ""}
                  ${directorInstalled.map((m) => `<option value="${escapeHtml(m.id)}" ${m.status === "active" ? "selected" : ""}>${escapeHtml(m.name)}</option>`).join("")}
                </select>`
              : `<span class="help-note">${escapeHtml(describeInstanceStatus(state.system.director.status))} · ${escapeHtml(state.system.director.model_name)}</span>`}
          </div>
        </div>
      `;

      container.querySelector("#switchExplicit").addEventListener("change", async (e) => {
        await api.updateStorySettings(ui.activeStoryId, { explicit_mode: e.target.checked });
        renderAll();
        showToast(e.target.checked ? "Modalità Esplicita attivata." : "Modalità Esplicita disattivata.");
      });

      container.querySelectorAll("[data-pick-style]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          await api.updateStorySettings(ui.activeStoryId, { literary_style: btn.dataset.pickStyle });
          renderAll();
        });
      });

      const customStyleInput = container.querySelector("#customStyleInput");
      if (customStyleInput) {
        customStyleInput.addEventListener("change", async () => {
          await api.updateStorySettings(ui.activeStoryId, { custom_style_prompt: customStyleInput.value });
          showToast("Stile personalizzato salvato.");
        });
      }

      container.querySelector("#selectStoryUserPersona").addEventListener("change", async (e) => {
        await api.setStoryUserPersona(ui.activeStoryId, e.target.value);
        renderAll();
        showToast("Personaggio utente attivo aggiornato.");
      });

      container.querySelectorAll("[data-scene-char]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          await api.toggleCharacterInStory(ui.activeStoryId, btn.dataset.sceneChar);
          renderAll();
        });
      });

      container.querySelector("#selectPov").addEventListener("change", (e) => {
        api.updateStorySettings(ui.activeStoryId, { pov: e.target.value });
      });
      container.querySelector("#selectLength").addEventListener("change", (e) => {
        api.updateStorySettings(ui.activeStoryId, { response_length: e.target.value });
      });
      container.querySelector("#selectCreativity").addEventListener("change", (e) => {
        api.updateStorySettings(ui.activeStoryId, { creativity: e.target.value });
      });

      container.querySelector("#switchDirectorGlobal").addEventListener("change", async (e) => {
        await api.toggleDirectorGlobal(e.target.checked);
        await api.updateStorySettings(ui.activeStoryId, { director_enabled: e.target.checked });
        renderAll();
        showToast(e.target.checked ? "AI Regista in RAM attivata." : "AI Regista in RAM disattivata (solo Attore in VRAM).");
      });

      container.querySelector("#btnRightModels").addEventListener("click", () => {
        closeDrawers();
        openModelsModal();
      });

      const quickActor = container.querySelector("#quickSelectActorModel");
      if (quickActor) {
        quickActor.addEventListener("change", async (e) => {
          if (!e.target.value) return;
          try {
            const res = await api.activateModel(e.target.value);
            renderRightPanel();
            renderCenterStage();
            showToast((res && res.status_message) || "Modello Attore selezionato.");
          } catch (err) {
            showToast(err.message || "Impossibile cambiare modello Attore.");
          }
        });
      }

      const quickDir = container.querySelector("#quickSelectDirectorModel");
      if (quickDir) {
        quickDir.addEventListener("change", async (e) => {
          if (!e.target.value) return;
          try {
            const res = await api.activateModel(e.target.value);
            renderRightPanel();
            renderCenterStage();
            showToast((res && res.status_message) || "Modello Regista selezionato.");
          } catch (err) {
            showToast(err.message || "Impossibile cambiare modello Regista.");
          }
        });
      }
      return;
    }

    const loreHtml = story.lorebook.length
      ? story.lorebook.map((entry) => `
          <div class="panel-card" style="gap:6px;">
            <div class="list-item-row">
              <span class="list-item-title">${escapeHtml(entry.title)}</span>
              <label class="switch" style="transform:scale(0.8);">
                <input type="checkbox" data-toggle-lore="${escapeHtml(entry.id)}" ${entry.enabled ? "checked" : ""}>
                <span class="switch-track"></span>
              </label>
            </div>
            <div class="chip-grid">
              ${(entry.keywords || []).map((k) => `<span class="pill" style="font-size:10.5px;padding:2px 7px;">${escapeHtml(k)}</span>`).join("")}
            </div>
            <p class="help-note">${escapeHtml(entry.content)}</p>
            <div style="display:flex;gap:6px;">
              <button class="btn btn-xs btn-ghost" data-edit-lore="${escapeHtml(entry.id)}" type="button">Modifica</button>
              <button class="btn btn-xs btn-ghost" data-delete-lore="${escapeHtml(entry.id)}" type="button">Elimina</button>
            </div>
          </div>
        `).join("")
      : `<p class="help-note">Nessuna voce nel Lorebook per questa storia. Aggiungi luoghi, oggetti o segreti importanti.</p>`;

    container.innerHTML = `
      <div class="panel-card">
        <div class="panel-heading">
          <h3 class="panel-title">Memoria Automatica (Regista)</h3>
        </div>
        <p class="help-note">L'AI Regista aggiorna questo riassunto in background dopo ogni turno. Puoi correggerlo a mano in qualsiasi momento.</p>
        <div class="field">
          <label for="memorySummaryInput">Riassunto degli eventi</label>
          <textarea class="textarea" id="memorySummaryInput" rows="4">${escapeHtml(story.memory.summary || "")}</textarea>
        </div>
        <div class="field">
          <label for="memoryNotesInput">Appunti di regia</label>
          <textarea class="textarea" id="memoryNotesInput" rows="2">${escapeHtml(story.memory.director_notes || "")}</textarea>
        </div>
        <label style="display:flex;align-items:center;gap:8px;font-size:12px;color:var(--text-secondary);">
          <input type="checkbox" id="memoryLockCheck" ${story.memory.locked_by_user ? "checked" : ""}>
          Blocca modifiche automatiche del Regista
        </label>
        <button class="btn btn-sm btn-primary" id="btnSaveMemory" type="button">Salva Memoria</button>
      </div>

      <div class="panel-heading">
        <h3 class="panel-title">Lorebook (Mondo &amp; Oggetti)</h3>
        <button class="btn btn-xs btn-primary" id="btnAddLore" type="button">+ Voce</button>
      </div>
      <div class="list-stack">${loreHtml}</div>
    `;

    container.querySelector("#btnSaveMemory").addEventListener("click", async () => {
      await api.saveMemory(
        ui.activeStoryId,
        document.getElementById("memorySummaryInput").value,
        document.getElementById("memoryNotesInput").value,
        document.getElementById("memoryLockCheck").checked
      );
      showToast("Memoria e appunti di regia salvati.");
    });

    container.querySelector("#btnAddLore").addEventListener("click", () => openLoreModal(null));
    container.querySelectorAll("[data-toggle-lore]").forEach((cb) => {
      cb.addEventListener("change", () => {
        api.toggleLoreEntry(ui.activeStoryId, cb.dataset.toggleLore);
      });
    });
    container.querySelectorAll("[data-edit-lore]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const entry = story.lorebook.find((e) => e.id === btn.dataset.editLore);
        openLoreModal(entry);
      });
    });
    container.querySelectorAll("[data-delete-lore]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        await api.deleteLoreEntry(ui.activeStoryId, btn.dataset.deleteLore);
        renderRightPanel();
        showToast("Voce Lorebook eliminata.");
      });
    });
  }

  /* ========================================================================
     Invio messaggi & Streaming (Live SSE o Mock)
     ======================================================================== */
  function scrollNarrativeToBottom() {
    const scroller = document.getElementById("narrativeScroll");
    scroller.scrollTop = scroller.scrollHeight;
  }

  function setStreamingUi(active, msgId) {
    ui.isStreaming = active;
    ui.streamingMsgId = active ? msgId : null;
    document.getElementById("btnSend").style.display = active ? "none" : "inline-flex";
    document.getElementById("btnStop").style.display = active ? "inline-flex" : "none";
  }

  async function handleSendMessage() {
    if (ui.isStreaming) return;
    const input = document.getElementById("composerInput");
    const text = input.value.trim();
    if (!text) return;

    const targetSelect = document.getElementById("speakerTargetSelect");
    const targetCharId = targetSelect && targetSelect.value ? targetSelect.value : null;
    const userPersonaSelect = document.getElementById("userPersonaSelect");
    const userPersonaId = userPersonaSelect && userPersonaSelect.value ? userPersonaSelect.value : null;

    const originalText = input.value;
    input.value = "";
    input.style.height = "auto";

    await api.streamUserMessage(ui.activeStoryId, text, targetCharId, userPersonaId, {
      onStart(msg) {
        setStreamingUi(true, msg.id);
        renderCenterStage();
        renderLeftPanel();
        scrollNarrativeToBottom();
      },
      onToken() {
        renderCenterStage();
        scrollNarrativeToBottom();
      },
      onDone(_msg, stopped) {
        setStreamingUi(false, null);
        renderCenterStage();
        renderLeftPanel();
        if (stopped) showToast("Generazione interrotta.");
      },
      onDirectorStatus(status) {
        renderCenterStage();
        renderRightPanel();
        if (status === "ready") {
          showToast("Regista (RAM): memoria aggiornata in background.");
        }
      },
      onError(code, msg) {
        setStreamingUi(false, null);
        // Ripristina il testo scritto dall'utente se l'invio non è partito
        if (code === "ACTOR_NOT_READY") {
          input.value = originalText;
          showToast(msg);
          openModelsModal();
        } else {
          showToast(msg || "Errore durante la generazione.");
        }
      }
    });
  }

  async function triggerRegenerate(msgId) {
    if (ui.isStreaming) return;
    await api.regenerateMessage(ui.activeStoryId, msgId, {
      onStart(msg) {
        setStreamingUi(true, msg.id);
        renderCenterStage();
      },
      onToken() {
        renderCenterStage();
      },
      onDone() {
        setStreamingUi(false, null);
        renderCenterStage();
        showToast("Nuova variante salvata: puoi scorrere tra le versioni con ‹ ›.");
      },
      onDirectorStatus() {
        renderCenterStage();
        renderRightPanel();
      },
      onError(code, msg) {
        setStreamingUi(false, null);
        showToast(msg || "Impossibile rigenerare.");
        if (code === "ACTOR_NOT_READY") openModelsModal();
      }
    });
  }

  /* ========================================================================
     Modale: Gestore Modelli AI (.gguf)
     ======================================================================== */
  async function openModelsModal() {
    if (api.isLive()) {
      await api.refreshRuntimeStatus();
      await api.refreshModels();
      await api.refreshSystemStatus();
    }
    renderModelsModalBody();
    openModal("modalModels");
  }

  function renderModelsModalBody() {
    const state = api.getStateSnapshot();
    const actorModels = state.models.filter((m) => m.role === "actor");
    const directorModels = state.models.filter((m) => m.role === "director");
    const rt = state.runtime || { status: "ready", cuda_ready: true, cpu_ready: true, message: "Pronto", install_percent: 100 };

    const runtimeBanner = api.isLive()
      ? `
        <div class="panel-card ${rt.status !== "ready" ? "panel-card-explicit" : ""}">
          <div class="list-item-row" style="align-items:flex-start;">
            <div>
              <div class="list-item-title">Motore AI Locale (llama-server CUDA + CPU)</div>
              <p class="help-note" style="margin-top:3px;">${escapeHtml(rt.message || "")}</p>
              <div class="model-meta-row" style="margin-top:6px;">
                <span class="pill" style="font-size:11px;padding:2px 8px;">GPU CUDA (Attore): ${rt.cuda_ready ? "✓ Pronto" : "Da preparare"}</span>
                <span class="pill" style="font-size:11px;padding:2px 8px;">CPU RAM (Regista): ${rt.cpu_ready ? "✓ Pronto" : "Da preparare"}</span>
              </div>
            </div>
            ${rt.status === "ready"
              ? `<span class="pill pill-accent">✓ Motore pronto</span>`
              : rt.status === "installing"
                ? `<span class="pill">Preparazione ${rt.install_percent || 0}%...</span>`
                : (api.isLocalhost
                  ? `<button class="btn btn-sm btn-primary" id="btnInstallRuntime" type="button">Prepara motore AI</button>`
                  : `<span class="pill">Configura dal PC</span>`)}
          </div>
          ${rt.status === "installing" ? `<div class="progress-bar"><div class="progress-bar-fill" style="width:${rt.install_percent || 0}%"></div></div>` : ""}
        </div>
      `
      : "";

    const installedModels = state.models.filter((m) => m.status === "installed" || m.status === "active");
    const totalInstalledGb = installedModels.reduce((acc, m) => acc + (Number(m.size_gb) || 0), 0);

    const installedSection = `
      <div class="panel-card">
        <div class="panel-heading">
          <h3 class="panel-title">Modelli Scaricati e Pronti sul PC (${installedModels.length})</h3>
          <span class="help-note">Spazio totale: <strong>${totalInstalledGb.toFixed(2)} GB</strong></span>
        </div>
        ${installedModels.length
          ? `<div class="list-stack">
              ${installedModels.map((m) => {
                const isActive = m.status === "active";
                const roleLabel = m.role === "actor" ? "Attore (VRAM)" : "Regista (RAM)";
                return `
                  <div class="list-item-row" style="padding:8px 10px;border-radius:var(--radius-sm);background:var(--bg-input);border:1px solid ${isActive ? "var(--accent-border)" : "var(--border-subtle)"};gap:10px;flex-wrap:wrap;">
                    <div style="min-width:0;flex:1;">
                      <div class="list-item-title" style="font-size:13px;">${escapeHtml(m.name)}</div>
                      <div class="help-note">${escapeHtml(roleLabel)} · ${m.size_gb} GB</div>
                    </div>
                    <div style="display:flex;gap:6px;align-items:center;flex-shrink:0;">
                      ${isActive
                        ? `<span class="pill pill-accent" style="font-size:11px;">✓ In uso</span>`
                        : `<button class="btn btn-xs btn-primary" data-activate-model="${escapeHtml(m.id)}" type="button">Seleziona</button>`}
                      ${api.isLocalhost
                        ? `<button class="btn btn-xs btn-danger" data-delete-model="${escapeHtml(m.id)}" type="button" title="Elimina modello scaricato">Elimina</button>`
                        : ""}
                    </div>
                  </div>
                `;
              }).join("")}
            </div>`
          : `<p class="help-note">Nessun modello scaricato al momento. Scegli un modello consigliato qui sotto oppure importa un file <code>.gguf</code> dal PC.</p>`}
      </div>
    `;

    function renderGroup(title, subtitle, list) {
      return `
        <div>
          <h3 style="margin:0 0 4px;font-family:var(--font-serif);font-size:17px;">${escapeHtml(title)}</h3>
          <p class="help-note" style="margin-bottom:10px;">${escapeHtml(subtitle)}</p>
          <div class="list-stack">
            ${list.map((m) => {
              const isActive = m.status === "active";
              const isInstalled = m.status === "installed";
              const isDownloading = m.status === "downloading";
              const speedTxt = m.speed_mb_s ? ` (${m.speed_mb_s} MB/s)` : "";
              const deleteBtn = (api.isLocalhost && (isActive || isInstalled))
                ? `<button class="btn btn-sm btn-danger" data-delete-model="${escapeHtml(m.id)}" type="button" title="Elimina modello">Elimina</button>`
                : "";
              const actionBtn = isActive
                ? `<div style="display:flex;gap:6px;align-items:center;"><span class="pill pill-accent">✓ In uso adesso</span>${deleteBtn}</div>`
                : isDownloading
                  ? `<span class="pill">Scaricamento ${m.download_progress || 0}%${speedTxt}</span>`
                  : isInstalled
                    ? `<div style="display:flex;gap:6px;align-items:center;"><button class="btn btn-sm btn-primary" data-activate-model="${escapeHtml(m.id)}" type="button">Usa questo modello</button>${deleteBtn}</div>`
                    : `<button class="btn btn-sm btn-soft" data-download-model="${escapeHtml(m.id)}" type="button">Scarica (${m.size_gb} GB)</button>`;
              return `
                <div class="model-card ${isActive ? "active" : ""}">
                  <div class="list-item-row" style="align-items:flex-start;">
                    <div>
                      <div class="list-item-title">${escapeHtml(m.name)}</div>
                      <div class="model-meta-row" style="margin-top:4px;">
                        <span class="pill" style="font-size:11px;padding:2px 8px;">${escapeHtml(m.badge)}</span>
                        <span>Peso file: <strong>${m.size_gb} GB</strong></span>
                        <span>Memoria stimata: <strong>${(m.mem_estimated_mb / 1024).toFixed(1)} GB</strong></span>
                      </div>
                    </div>
                    ${actionBtn}
                  </div>
                  <p class="help-note">${escapeHtml(m.description)}</p>
                  ${isDownloading ? `<div class="progress-bar"><div class="progress-bar-fill" style="width:${m.download_progress || 0}%"></div></div>` : ""}
                </div>
              `;
            }).join("")}
          </div>
        </div>
      `;
    }

    const body = document.getElementById("modalModelsBody");
    body.innerHTML =
      runtimeBanner +
      installedSection +
      renderGroup(
        "AI Attore — Scheda Video (RTX 5070 Ti · 16 GB VRAM)",
        "Scrive i dialoghi e le descrizioni in italiano. Resta fissa sulla scheda video per risposte fluide.",
        actorModels
      ) +
      renderGroup(
        "AI Regista — Memoria del PC (32 GB RAM + CPU)",
        "Lavora in silenzio dopo ogni turno per tenere ordinata la memoria e il Lorebook. Disattivabile in qualsiasi momento.",
        directorModels
      );

    const btnInstallRt = body.querySelector("#btnInstallRuntime");
    if (btnInstallRt) {
      btnInstallRt.addEventListener("click", () => {
        api.installRuntime(
          () => renderModelsModalBody(),
          (done) => {
            renderModelsModalBody();
            renderRightPanel();
            renderCenterStage();
            showToast((done && done.message) || "Motore AI pronto!");
          },
          (errMsg) => {
            renderModelsModalBody();
            showToast(errMsg);
          }
        );
      });
    }

    body.querySelectorAll("[data-activate-model]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          const res = await api.activateModel(btn.dataset.activateModel);
          renderModelsModalBody();
          renderRightPanel();
          renderCenterStage();
          showToast((res && res.status_message) || "Modello AI attivato.");
        } catch (err) {
          showToast(err.message || "Impossibile attivare il modello.");
        }
      });
    });

    body.querySelectorAll("[data-delete-model]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const id = btn.dataset.deleteModel;
        const m = state.models.find((x) => x.id === id);
        if (!m) return;
        const confirmMsg = m.in_models_dir !== false
          ? `Vuoi eliminare il modello «${m.name}» (${m.size_gb} GB)? Il file verrà rimosso dalla cartella models/ per liberare spazio su disco.`
          : `Vuoi rimuovere «${m.name}» dall'elenco di AI Chara-Play? (Il file originale sul tuo PC non verrà cancellato.)`;
        if (!window.confirm(confirmMsg)) return;
        try {
          const res = await api.deleteModel(id);
          renderModelsModalBody();
          renderRightPanel();
          renderCenterStage();
          showToast((res && res.message) || "Modello eliminato.");
        } catch (err) {
          showToast(err.message || "Impossibile eliminare il modello.");
        }
      });
    });

    body.querySelectorAll("[data-download-model]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const id = btn.dataset.downloadModel;
        api.downloadModel(
          id,
          () => renderModelsModalBody(),
          (doneModel) => {
            renderModelsModalBody();
            showToast(`Modello «${doneModel.name}» pronto all'uso.`);
          },
          (errMsg) => {
            renderModelsModalBody();
            showToast(errMsg);
          }
        );
      });
    });
  }

  /* ========================================================================
     Modale: Collega Smartphone (QR Code + PIN)
     ======================================================================== */
  function openRemoteModal() {
    renderRemoteModalBody();
    openModal("modalRemote");
  }

  function renderRemoteModalBody() {
    const remote = api.getStateSnapshot().remote;
    const body = document.getElementById("modalRemoteBody");
    const qrSvg = api.buildQrSvg(remote.lan_url);
    const pinFormatted = remote.pin_display || api.formatPin(remote.pin_raw);

    body.innerHTML = `
      <div class="panel-card">
        <div class="switch-row">
          <div>
            <div class="list-item-title">Accesso da Smartphone sulla rete Wi-Fi locale</div>
            <p class="help-note">Quando è spento, AI Chara-Play risponde soltanto su questo PC.</p>
          </div>
          <label class="switch">
            <input type="checkbox" id="switchRemoteEnabled" ${remote.enabled ? "checked" : ""}>
            <span class="switch-track"></span>
          </label>
        </div>
      </div>

      ${remote.enabled ? `
        <div class="qr-layout">
          <div class="qr-box">${qrSvg}</div>
          <div style="display:flex;flex-direction:column;gap:12px;">
            <div>
              <span class="panel-title">Indirizzo Wi-Fi Locale</span>
              <div style="font-family:var(--font-mono);font-size:13.5px;margin-top:4px;color:var(--text-primary);">${escapeHtml(remote.lan_url)}</div>
            </div>
            <div>
              <span class="panel-title">PIN di Sicurezza (non incluso nel QR)</span>
              <div class="pin-display" style="margin-top:6px;">${escapeHtml(pinFormatted)}</div>
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button class="btn btn-sm" id="btnRegenPin" type="button">↻ Genera nuovo PIN</button>
              <button class="btn btn-sm btn-ghost" id="btnCustomPin" type="button">Imposta PIN personale</button>
            </div>
          </div>
        </div>
        <div class="panel-card">
          <div class="panel-title">Come collegarti in 3 passi</div>
          <p class="help-note">
            1. Controlla che lo smartphone sia collegato allo <strong>stesso Wi-Fi di casa</strong> del PC.<br>
            2. Inquadra il <strong>QR Code</strong> qui sopra con la fotocamera del telefono.<br>
            3. Inserisci il <strong>PIN a 6 cifre</strong>: puoi anche aggiungerlo alla schermata Home come un'app a schermo intero.
          </p>
        </div>
      ` : `
        <div class="panel-card">
          <p class="help-note">L'accesso Wi-Fi è disattivato. Attiva l'interruttore qui sopra per mostrare il QR Code e collegare il tuo smartphone.</p>
        </div>
      `}
    `;

    body.querySelector("#switchRemoteEnabled").addEventListener("change", async (e) => {
      await api.toggleRemoteAccess(e.target.checked);
      renderRemoteModalBody();
      showToast(e.target.checked ? "Accesso Wi-Fi locale attivato." : "Accesso Wi-Fi locale disattivato.");
    });

    const btnRegen = body.querySelector("#btnRegenPin");
    if (btnRegen) {
      btnRegen.addEventListener("click", async () => {
        await api.regenerateRemotePin(null);
        renderRemoteModalBody();
        showToast("Nuovo PIN generato. Eventuali sessioni precedenti disconnesse.");
      });
    }

    const btnCustom = body.querySelector("#btnCustomPin");
    if (btnCustom) {
      btnCustom.addEventListener("click", async () => {
        const entered = window.prompt("Inserisci un PIN numerico di 6 cifre:", "");
        if (entered && /^\d{6}$/.test(entered.trim())) {
          await api.regenerateRemotePin(entered.trim());
          renderRemoteModalBody();
          showToast("PIN personale aggiornato.");
        } else if (entered !== null) {
          showToast("Il PIN deve contenere esattamente 6 cifre.");
        }
      });
    }
  }

  /* ========================================================================
     Modale: Aspetto & Lettura
     ======================================================================== */
  function openAppearanceModal() {
    const prefs = api.getStateSnapshot().preferences;
    const body = document.getElementById("modalAppearanceBody");
    body.innerHTML = `
      <div class="field">
        <label>Tema dell'interfaccia</label>
        <div class="chip-grid">
          <button class="chip ${prefs.theme === "dark" ? "active" : ""}" data-set-theme="dark" type="button">Salotto Scuro (Predefinito)</button>
          <button class="chip ${prefs.theme === "light" ? "active" : ""}" data-set-theme="light" type="button">Carta Avorio (Chiaro)</button>
        </div>
      </div>

      <div class="field">
        <label>Carattere della storia (100% locale)</label>
        <div class="chip-grid">
          <button class="chip ${prefs.font_family === "serif" ? "active" : ""}" data-set-font="serif" type="button">Serif Letterario</button>
          <button class="chip ${prefs.font_family === "sans" ? "active" : ""}" data-set-font="sans" type="button">Sans-Serif Pulito</button>
        </div>
      </div>

      <div class="field">
        <label for="rangeFontSize">Grandezza testo: <strong id="valFontSize">${prefs.font_size_px} px</strong></label>
        <input id="rangeFontSize" type="range" min="14" max="22" step="1" value="${prefs.font_size_px}">
      </div>

      <div class="field">
        <label for="rangeLineHeight">Interlinea: <strong id="valLineHeight">${prefs.line_height}</strong></label>
        <input id="rangeLineHeight" type="range" min="1.45" max="2.05" step="0.05" value="${prefs.line_height}">
      </div>
    `;

    body.querySelectorAll("[data-set-theme]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        await api.updatePreferences({ theme: btn.dataset.setTheme });
        applyVisualPreferences();
        openAppearanceModal();
      });
    });

    body.querySelectorAll("[data-set-font]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        await api.updatePreferences({ font_family: btn.dataset.setFont });
        applyVisualPreferences();
        openAppearanceModal();
      });
    });

    body.querySelector("#rangeFontSize").addEventListener("input", (e) => {
      const val = Number(e.target.value);
      document.getElementById("valFontSize").textContent = val + " px";
      api.updatePreferences({ font_size_px: val });
      applyVisualPreferences();
    });

    body.querySelector("#rangeLineHeight").addEventListener("input", (e) => {
      const val = Number(e.target.value);
      document.getElementById("valLineHeight").textContent = val.toFixed(2);
      api.updatePreferences({ line_height: val });
      applyVisualPreferences();
    });

    openModal("modalAppearance");
  }

  /* ========================================================================
     Modale: Aggiornamenti e Cronologia Versioni (GitHub Releases + ZIP locale)
     ======================================================================== */
  const updateFlowState = {
    isChecking: false,
    localInspection: null,
    localError: "",
    githubJob: null,
    githubError: "",
    isApplying: false,
    applyingMessage: ""
  };

  async function openUpdatesModal() {
    openModal("modalUpdates");
    try {
      await api.refreshUpdatesStatus();
    } catch (_err) {
      // Usa l'ultimo stato disponibile in memoria
    }
    renderUpdateBadge();
    renderUpdatesModalBody(false);
  }

  function _safeGithubUrl(url) {
    if (typeof url !== "string" || !url || url.includes("\\")) return "";
    try {
      const parsed = new URL(url);
      if (parsed.origin !== "https://github.com") return "";
      if (parsed.username || parsed.password) return "";
      const decodedPath = decodeURIComponent(parsed.pathname);
      if (decodedPath.includes("..") || decodedPath.includes("\\") || decodedPath.includes("\0")) return "";
      if (!decodedPath.startsWith("/Blackstar90210/AI-Chara-Play/")) return "";
      return parsed.href;
    } catch (_err) {
      return "";
    }
  }

  function _formatUpdateDate(raw) {
    if (!raw) return "Mai controllato";
    const d = new Date(raw);
    if (Number.isNaN(d.getTime())) return String(raw);
    return d.toLocaleString("it-IT", { dateStyle: "short", timeStyle: "short" });
  }

  async function handleStartGithubDownload(tag) {
    if (updateFlowState.isApplying) return;
    updateFlowState.githubError = "";
    updateFlowState.githubJob = {
      status: "downloading",
      progress_percent: 2,
      message: "Avvio download da GitHub Releases..."
    };
    renderUpdatesModalBody(false);

    await api.downloadGithubUpdate(
      tag,
      (prog) => {
        updateFlowState.githubJob = prog;
        renderUpdatesModalBody(false);
      },
      (readyData) => {
        updateFlowState.githubJob = readyData;
        renderUpdatesModalBody(false);
        showToast(readyData.message || "Aggiornamento scaricato e verificato.");
      },
      (errMsg) => {
        updateFlowState.githubJob = null;
        updateFlowState.githubError = errMsg || "Download da GitHub non riuscito.";
        renderUpdatesModalBody(false);
        showToast(updateFlowState.githubError);
      }
    );
  }

  async function handleConfirmApplyGithub(jobId) {
    if (updateFlowState.isApplying || !jobId) return;
    const job = updateFlowState.githubJob;
    const targetVer = (job && job.version) || "nuova";
    const ok = window.confirm(
      `Vuoi installare AI Chara-Play v${targetVer} adesso?\n\n` +
      "Il programma si chiuderà per qualche secondo e si riavvierà automaticamente.\n" +
      "Le tue storie (data/), i modelli AI (models/) e il motore (runtime/) resteranno intatti."
    );
    if (!ok) return;
    updateFlowState.isApplying = true;
    updateFlowState.applyingMessage = `Installazione di AI Chara-Play v${targetVer} in corso... il programma si riavvierà tra pochi secondi.`;
    renderUpdatesModalBody(false);
    try {
      const res = await api.applyGithubUpdate(jobId);
      updateFlowState.applyingMessage = res.message || updateFlowState.applyingMessage;
      renderUpdatesModalBody(false);
      showToast(updateFlowState.applyingMessage);
    } catch (err) {
      updateFlowState.isApplying = false;
      updateFlowState.applyingMessage = "";
      updateFlowState.githubError = (err && err.message) || "Impossibile applicare l'aggiornamento.";
      renderUpdatesModalBody(false);
      showToast(updateFlowState.githubError);
    }
  }

  async function handlePickLocalUpdateZip() {
    if (updateFlowState.isApplying) return;
    updateFlowState.localError = "";
    try {
      if (!api.isLive() || !api.isLocalhost) {
        showToast("L'aggiornamento da file ZIP locale è disponibile solo dal PC principale.");
        return;
      }
      const picked = await api.browseLocalUpdateZip();
      if (picked.cancelled || !picked.file_path) return;
      const summary = await api.inspectLocalUpdateZip(picked.file_path);
      updateFlowState.localInspection = summary;
      renderUpdatesModalBody(false);
      showToast(`Pacchetto verificato: AI Chara-Play v${summary.version}`);
    } catch (err) {
      updateFlowState.localInspection = null;
      updateFlowState.localError = (err && err.message) || "Pacchetto ZIP non valido.";
      renderUpdatesModalBody(false);
      showToast(updateFlowState.localError);
    }
  }

  async function handleConfirmApplyLocalZip() {
    const info = updateFlowState.localInspection;
    if (updateFlowState.isApplying || !info || !info.file_path) return;
    const ok = window.confirm(
      `Vuoi installare AI Chara-Play v${info.version} dal file «${info.file_name}»?\n\n` +
      "Il programma si chiuderà per qualche secondo e si riavvierà automaticamente.\n" +
      "Le tue storie (data/), i modelli AI (models/) e il motore (runtime/) resteranno intatti."
    );
    if (!ok) return;
    updateFlowState.isApplying = true;
    updateFlowState.applyingMessage = `Installazione di AI Chara-Play v${info.version} da ZIP locale in corso... il programma si riavvierà tra pochi secondi.`;
    renderUpdatesModalBody(false);
    try {
      const res = await api.applyLocalUpdateZip(info.file_path);
      updateFlowState.applyingMessage = res.message || updateFlowState.applyingMessage;
      renderUpdatesModalBody(false);
      showToast(updateFlowState.applyingMessage);
    } catch (err) {
      updateFlowState.isApplying = false;
      updateFlowState.applyingMessage = "";
      updateFlowState.localError = (err && err.message) || "Impossibile applicare il pacchetto ZIP.";
      renderUpdatesModalBody(false);
      showToast(updateFlowState.localError);
    }
  }

  function renderUpdatesModalBody(isChecking) {
    updateFlowState.isChecking = Boolean(isChecking);
    const body = document.getElementById("modalUpdatesBody");
    const upd = api.getStateSnapshot().updates || {
      app_name: "AI Chara-Play",
      current_version: "1.1.0-rc.1",
      github_repo: "Blackstar90210/AI-Chara-Play",
      releases_url: "https://github.com/Blackstar90210/AI-Chara-Play/releases",
      status: "never_checked",
      checked_at: null,
      message: "Clicca «Controlla su GitHub» oppure scegli un pacchetto .zip locale.",
      update_available: false,
      latest_version: "1.1.0-rc.1",
      latest_release: null,
      remote_releases: [],
      local_history: []
    };

    const statusBadge = isChecking
      ? '<span class="pill">Controllo su GitHub in corso...</span>'
      : upd.update_available
        ? `<span class="pill" style="border-color:var(--status-ok);color:var(--status-ok);">Nuova versione v${escapeHtml(upd.latest_version)} disponibile</span>`
        : upd.status === "up_to_date"
          ? '<span class="pill" style="border-color:var(--status-ok);color:var(--status-ok);">Aggiornato</span>'
          : upd.status === "private_or_unavailable"
            ? '<span class="pill">Repository privata</span>'
            : upd.status === "network_error"
              ? '<span class="pill">Errore di rete</span>'
              : upd.status === "no_releases"
                ? '<span class="pill">Nessuna release</span>'
                : upd.status === "error"
                  ? '<span class="pill">Errore controllo</span>'
                  : '<span class="pill">In attesa di controllo</span>';

    const latest = upd.latest_release;
    const downloadUrl = latest ? _safeGithubUrl(latest.download_url) : "";
    const releasePageUrl = latest ? _safeGithubUrl(latest.url) : _safeGithubUrl(upd.releases_url);

    const applyingBannerHtml = updateFlowState.isApplying ? `
      <div class="panel-card" style="border-color:var(--accent-primary);">
        <div class="panel-heading">
          <h3 class="panel-title">Applicazione aggiornamento in corso...</h3>
          <span class="badge">Riavvio automatico</span>
        </div>
        <p class="help-note">${escapeHtml(updateFlowState.applyingMessage)}</p>
      </div>
    ` : "";

    const ghJob = updateFlowState.githubJob;
    let ghActionBlock = "";
    if (ghJob && (ghJob.status === "queued" || ghJob.status === "downloading" || ghJob.status === "verifying")) {
      const pct = Math.max(0, Math.min(100, Number(ghJob.progress_percent || 0)));
      ghActionBlock = `
        <div style="margin-top:8px;">
          <div style="font-size:12.5px;color:var(--text-secondary);margin-bottom:6px;">
            ${escapeHtml(ghJob.message || "Scaricamento in corso...")} (${pct.toFixed(0)}%)
          </div>
          <div class="progress-bar"><div class="progress-fill" style="width:${pct}%;"></div></div>
        </div>
      `;
    } else if (ghJob && ghJob.status === "ready") {
      ghActionBlock = `
        <div style="margin-top:10px;padding:10px 12px;border-radius:10px;border:1px solid var(--status-ok);background:var(--bg-elevated);">
          <p class="help-note" style="margin:0 0 8px 0;color:var(--text-primary);">
            <strong>Pacchetto v${escapeHtml(ghJob.version)} pronto</strong> ${ghJob.sha256_verified ? "· Integrità SHA-256 confermata" : "· Struttura verificata"}.
          </p>
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button class="btn btn-primary btn-sm" id="btnConfirmApplyGithubUpdate" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Installa e riavvia AI Chara-Play</button>
            <button class="btn btn-xs btn-ghost" id="btnCancelGithubUpdate" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Annulla</button>
          </div>
        </div>
      `;
    }

    const updateBannerHtml = upd.update_available && latest ? `
      <div class="panel-card" style="border-color:var(--status-ok);">
        <div class="panel-heading">
          <h3 class="panel-title">Aggiornamento online pronto: ${escapeHtml(latest.name || ("v" + latest.version))}</h3>
          <span class="badge">${escapeHtml(latest.published_at || "")}</span>
        </div>
        <p class="help-note">
          Puoi scaricare e installare l'aggiornamento direttamente da qui: le cartelle <code>data/</code>, <code>models/</code> e <code>runtime/</code> restano sempre protette.
        </p>
        <div style="display:flex;gap:8px;flex-wrap:wrap;">
          ${api.isLocalhost && downloadUrl ? `<button class="btn btn-primary btn-sm" id="btnStartGithubInstall" data-tag="${escapeHtml(latest.tag || "")}" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Scarica e installa da GitHub${latest.download_size_mb ? ` (${escapeHtml(latest.download_size_mb)} MB)` : ""}</button>` : ""}
          ${downloadUrl ? `<a class="btn btn-sm" href="${escapeHtml(downloadUrl)}" target="_blank" rel="noopener noreferrer">Scarica ZIP manuale</a>` : ""}
          ${releasePageUrl ? `<a class="btn btn-sm btn-ghost" href="${escapeHtml(releasePageUrl)}" target="_blank" rel="noopener noreferrer">Apri su GitHub</a>` : ""}
        </div>
        ${ghActionBlock}
        ${updateFlowState.githubError ? `<p class="help-note" style="color:var(--status-danger);margin-top:8px;">${escapeHtml(updateFlowState.githubError)}</p>` : ""}
      </div>
    ` : (updateFlowState.githubError ? `
      <div class="panel-card" style="border-color:var(--status-danger);">
        <p class="help-note" style="color:var(--status-danger);margin:0;">${escapeHtml(updateFlowState.githubError)}</p>
      </div>
    ` : "");

    const loc = updateFlowState.localInspection;
    const localZipCardHtml = api.isLocalhost ? `
      <div class="panel-card">
        <div class="panel-heading">
          <h3 class="panel-title">Aggiornamento locale da file ZIP</h3>
          <span class="badge">Offline · Dati protetti</span>
        </div>
        <p class="help-note">
          Se hai già scaricato sul PC un pacchetto <code>AI-Chara-Play-vX.Y.Z.zip</code>, selezionalo qui: verranno aggiornati solo i file del programma, lasciando intatte le tue storie (<code>data/</code>), i modelli (<code>models/</code>) e il motore (<code>runtime/</code>).
        </p>
        ${loc ? `
          <div style="margin-top:8px;padding:10px 12px;border-radius:10px;border:1px solid var(--border-medium);background:var(--bg-elevated);">
            <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;">
              <strong>${escapeHtml(loc.file_name)}</strong>
              <span class="pill" style="border-color:var(--status-ok);color:var(--status-ok);">Versione v${escapeHtml(loc.version)} (${escapeHtml(loc.size_mb)} MB)</span>
            </div>
            <p class="help-note" style="margin:6px 0 8px 0;">
              File app verificati: ${escapeHtml(loc.file_count)} · Cartelle protette: <code>${escapeHtml((loc.protected_dirs || []).join(", "))}</code>
            </p>
            ${loc.warning ? `<p class="help-note" style="color:var(--accent-primary);margin:0 0 8px 0;">${escapeHtml(loc.warning)}</p>` : ""}
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button class="btn btn-primary btn-sm" id="btnConfirmApplyLocalZip" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Installa v${escapeHtml(loc.version)} e riavvia</button>
              <button class="btn btn-xs btn-ghost" id="btnCancelLocalZip" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Scegli un altro file</button>
            </div>
          </div>
        ` : `
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button class="btn btn-soft btn-sm" id="btnPickLocalUpdateZipCard" type="button" ${updateFlowState.isApplying ? "disabled" : ""}>Scegli pacchetto .zip dal PC</button>
          </div>
        `}
        ${updateFlowState.localError ? `<p class="help-note" style="color:var(--status-danger);margin-top:8px;">${escapeHtml(updateFlowState.localError)}</p>` : ""}
      </div>
    ` : "";

    const historyItems = (upd.remote_releases && upd.remote_releases.length)
      ? upd.remote_releases
      : (upd.local_history || []);
    const historySourceLabel = (upd.remote_releases && upd.remote_releases.length)
      ? "Da GitHub Releases"
      : "Cronologia locale integrata (CHANGELOG.md)";

    const historyHtml = historyItems.length
      ? historyItems.map((rel) => {
          const isCurrent = rel.version === upd.current_version;
          const relUrl = _safeGithubUrl(rel.url);
          const relDl = _safeGithubUrl(rel.download_url);
          const highlightsHtml = (rel.highlights && rel.highlights.length)
            ? `<ul style="margin:6px 0 0 18px;padding:0;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                ${rel.highlights.map((h) => `<li>${escapeHtml(h)}</li>`).join("")}
               </ul>`
            : `<p class="help-note" style="margin-top:4px;">${escapeHtml((rel.notes || "Nessuna nota dettagliata.").slice(0, 240))}</p>`;
          return `
            <div class="list-item" style="cursor:default;">
              <div class="list-item-row">
                <span class="list-item-title">${escapeHtml(rel.name || ("v" + rel.version))} ${isCurrent ? '<span class="badge" style="margin-left:6px;border-color:var(--accent-primary);color:var(--accent-primary);">Installata</span>' : ""}</span>
                <span class="list-item-sub">${escapeHtml(rel.published_at || "")}</span>
              </div>
              ${highlightsHtml}
              ${(relUrl || relDl) ? `
                <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:8px;">
                  ${relDl ? `<a class="btn btn-xs btn-soft" href="${escapeHtml(relDl)}" target="_blank" rel="noopener noreferrer">Scarica ZIP</a>` : ""}
                  ${relUrl ? `<a class="btn btn-xs btn-ghost" href="${escapeHtml(relUrl)}" target="_blank" rel="noopener noreferrer">Dettagli su GitHub</a>` : ""}
                </div>
              ` : ""}
            </div>
          `;
        }).join("")
      : '<p class="help-note">Nessuna voce di cronologia disponibile al momento.</p>';

    body.innerHTML = `
      ${applyingBannerHtml}

      <div class="panel-card">
        <div class="panel-heading">
          <h3 class="panel-title">Versione installata: AI Chara-Play v${escapeHtml(upd.current_version)}</h3>
          ${statusBadge}
        </div>
        <p class="help-note">${escapeHtml(upd.message || "")}</p>
        <div style="display:flex;justify-content:space-between;flex-wrap:wrap;gap:8px;font-size:12px;color:var(--text-muted);">
          <span>Repository: <code>${escapeHtml(upd.github_repo)}</code></span>
          <span>Ultimo controllo: ${escapeHtml(_formatUpdateDate(upd.checked_at))}</span>
        </div>
      </div>

      ${updateBannerHtml}
      ${localZipCardHtml}

      <div class="panel-card">
        <div class="panel-heading">
          <h3 class="panel-title">Cronologia degli aggiornamenti</h3>
          <span class="badge">${escapeHtml(historySourceLabel)}</span>
        </div>
        <div class="list-stack">
          ${historyHtml}
        </div>
      </div>
    `;

    const btnStartGh = document.getElementById("btnStartGithubInstall");
    if (btnStartGh) {
      btnStartGh.addEventListener("click", () => handleStartGithubDownload(btnStartGh.dataset.tag || ""));
    }
    const btnConfirmGh = document.getElementById("btnConfirmApplyGithubUpdate");
    if (btnConfirmGh && ghJob && ghJob.job_id) {
      btnConfirmGh.addEventListener("click", () => handleConfirmApplyGithub(ghJob.job_id));
    }
    const btnCancelGh = document.getElementById("btnCancelGithubUpdate");
    if (btnCancelGh) {
      btnCancelGh.addEventListener("click", async () => {
        const jid = ghJob && ghJob.job_id;
        updateFlowState.githubJob = null;
        renderUpdatesModalBody(false);
        if (jid) {
          try { await api.cancelGithubUpdate(jid); } catch (_err) {}
        }
      });
    }
    const btnPickCard = document.getElementById("btnPickLocalUpdateZipCard");
    if (btnPickCard) {
      btnPickCard.addEventListener("click", handlePickLocalUpdateZip);
    }
    const btnConfirmLocal = document.getElementById("btnConfirmApplyLocalZip");
    if (btnConfirmLocal) {
      btnConfirmLocal.addEventListener("click", handleConfirmApplyLocalZip);
    }
    const btnCancelLocal = document.getElementById("btnCancelLocalZip");
    if (btnCancelLocal) {
      btnCancelLocal.addEventListener("click", () => {
        updateFlowState.localInspection = null;
        updateFlowState.localError = "";
        renderUpdatesModalBody(false);
      });
    }

    const btnCheck = document.getElementById("btnCheckUpdatesNow");
    if (btnCheck) {
      btnCheck.disabled = Boolean(isChecking || updateFlowState.isApplying);
      btnCheck.textContent = isChecking ? "Controllo in corso..." : "Controlla su GitHub";
    }
    const btnPickFooter = document.getElementById("btnPickLocalUpdateZip");
    if (btnPickFooter) {
      btnPickFooter.disabled = Boolean(updateFlowState.isApplying);
    }
  }

  /* ========================================================================
     Modale Editor Dinamico
     ======================================================================== */
  function openDynamicEditor(title, html, onSubmit) {
    document.getElementById("modalEditorTitle").textContent = title;
    document.getElementById("modalEditorBody").innerHTML = html;
    ui.editorSubmitHandler = onSubmit;
    openModal("modalEditor");
  }

  function openNewStoryModal() {
    const state = api.getStateSnapshot();
    const defaultPersona = api.getDefaultPersona();
    openDynamicEditor(
      "Nuova Storia",
      `
        <div class="field">
          <label for="fStoryTitle">Titolo della storia</label>
          <input class="input" id="fStoryTitle" required placeholder="Es. Lettere dal Faro di Trieste">
        </div>
        <div class="field">
          <label for="fStoryUserPersona">Chi interpreti tu (Tuo Personaggio)</label>
          <select class="select" id="fStoryUserPersona">
            ${state.personas.map((p) => `<option value="${escapeHtml(p.id)}" ${defaultPersona && p.id === defaultPersona.id ? "selected" : ""}>${escapeHtml(p.name)} — ${escapeHtml(p.role_summary)}</option>`).join("")}
          </select>
        </div>
        <div class="field">
          <label for="fStoryScenario">Scenario iniziale</label>
          <select class="select" id="fStoryScenario">
            ${state.scenarios.map((s) => `<option value="${escapeHtml(s.id)}">${escapeHtml(s.title)}</option>`).join("")}
          </select>
        </div>
        <div class="field">
          <label>Personaggi AI iniziali in scena</label>
          <div class="list-stack">
            ${state.characters.map((c, idx) => `
              <label style="display:flex;align-items:center;gap:8px;font-size:13px;">
                <input type="checkbox" name="fStoryChars" value="${escapeHtml(c.id)}" ${idx === 0 ? "checked" : ""}>
                ${escapeHtml(c.name)} <span class="help-note">(${escapeHtml(c.subtitle)})</span>
              </label>
            `).join("")}
          </div>
        </div>
      `,
      async () => {
        const title = document.getElementById("fStoryTitle").value;
        const userPersonaId = document.getElementById("fStoryUserPersona").value;
        const scenarioId = document.getElementById("fStoryScenario").value;
        const charIds = Array.from(document.querySelectorAll('input[name="fStoryChars"]:checked')).map((el) => el.value);
        const created = await api.createStory({ title, scenarioId, userPersonaId, characterIds: charIds });
        ui.activeStoryId = created.id;
        closeDrawers();
        renderAll();
        showToast(`Storia «${created.title}» creata.`);
      }
    );
  }

  function openCharacterModal(existing) {
    const ch = existing || {
      name: "", subtitle: "", appearance: "", personality: "",
      speech_style: "", boundaries: "", opening_message: ""
    };
    openDynamicEditor(
      existing ? `Modifica — ${existing.name}` : "Nuovo Personaggio AI",
      `
        <div class="two-col-form">
          <div class="field">
            <label for="fCharName">Nome</label>
            <input class="input" id="fCharName" required value="${escapeHtml(ch.name)}" placeholder="Es. Beatrice Rinaldi">
          </div>
          <div class="field">
            <label for="fCharSub">Ruolo breve</label>
            <input class="input" id="fCharSub" value="${escapeHtml(ch.subtitle)}" placeholder="Es. Pittrice solitaria">
          </div>
        </div>
        <div class="field">
          <label for="fCharApp">Aspetto fisico</label>
          <textarea class="textarea" id="fCharApp">${escapeHtml(ch.appearance)}</textarea>
        </div>
        <div class="field">
          <label for="fCharPers">Personalità</label>
          <textarea class="textarea" id="fCharPers">${escapeHtml(ch.personality)}</textarea>
        </div>
        <div class="field">
          <label for="fCharSpeech">Modo di parlare</label>
          <input class="input" id="fCharSpeech" value="${escapeHtml(ch.speech_style)}" placeholder="Es. Italiano raffinato, pause calcolate">
        </div>
        <div class="field">
          <label for="fCharBound">Confini e preferenze (paletti)</label>
          <input class="input" id="fCharBound" value="${escapeHtml(ch.boundaries)}" placeholder="Es. Coerenza psicologica, consenso esplicito">
        </div>
        <div class="field">
          <label for="fCharOpen">Messaggio iniziale</label>
          <textarea class="textarea" id="fCharOpen" placeholder="*Azione* «Prima battuta...»">${escapeHtml(ch.opening_message)}</textarea>
        </div>
      `,
      async () => {
        await api.saveCharacter({
          id: existing ? existing.id : null,
          name: document.getElementById("fCharName").value.trim(),
          subtitle: document.getElementById("fCharSub").value.trim(),
          appearance: document.getElementById("fCharApp").value.trim(),
          personality: document.getElementById("fCharPers").value.trim(),
          speech_style: document.getElementById("fCharSpeech").value.trim(),
          boundaries: document.getElementById("fCharBound").value.trim(),
          opening_message: document.getElementById("fCharOpen").value.trim()
        });
        renderAll();
        showToast(existing ? "Scheda personaggio aggiornata." : "Nuovo personaggio salvato.");
      }
    );
  }

  function openPersonaModal(existing) {
    const p = existing || {
      name: "", role_summary: "", appearance: "",
      notes: "L'AI non deve mai parlare o agire al posto di questo personaggio.",
      is_default: false
    };
    openDynamicEditor(
      existing ? `Modifica Tuo Personaggio — ${existing.name}` : "Nuovo Tuo Personaggio (Utente)",
      `
        <p class="help-note">Puoi creare quanti personaggi personali vuoi (es. uno per genere o più identità per la stessa storia). L'AI non parlerà né agirà mai al loro posto.</p>
        <div class="field">
          <label for="fPersName">Nome del tuo personaggio</label>
          <input class="input" id="fPersName" required value="${escapeHtml(p.name)}" placeholder="Es. Marco Bellavista">
        </div>
        <div class="field">
          <label for="fPersRole">Ruolo / descrizione breve</label>
          <textarea class="textarea" id="fPersRole" placeholder="Es. Investigatore privato rientrato in città dopo dieci anni...">${escapeHtml(p.role_summary)}</textarea>
        </div>
        <div class="field">
          <label for="fPersApp">Aspetto</label>
          <textarea class="textarea" id="fPersApp">${escapeHtml(p.appearance)}</textarea>
        </div>
        <div class="field">
          <label for="fPersNotes">Note per la regia (facoltative)</label>
          <input class="input" id="fPersNotes" value="${escapeHtml(p.notes || "")}">
        </div>
        <label style="display:flex;align-items:center;gap:8px;font-size:13px;">
          <input type="checkbox" id="fPersDefault" ${p.is_default ? "checked" : ""}>
          Imposta come predefinito per le nuove storie
        </label>
      `,
      async () => {
        const saved = await api.savePersona({
          id: existing ? existing.id : null,
          name: document.getElementById("fPersName").value.trim(),
          role_summary: document.getElementById("fPersRole").value.trim(),
          appearance: document.getElementById("fPersApp").value.trim(),
          notes: document.getElementById("fPersNotes").value.trim(),
          is_default: document.getElementById("fPersDefault").checked
        });
        if (!existing && saved && ui.activeStoryId) {
          await api.setStoryUserPersona(ui.activeStoryId, saved.id);
        }
        renderAll();
        showToast(existing ? "Tuo personaggio aggiornato." : `Creato «${saved.name}» e impostato per questa storia.`);
      }
    );
  }

  function openScenarioModal(existing) {
    const sc = existing || {
      title: "", setting: "", atmosphere: "", opening_premise: "", default_style: "gotico"
    };
    openDynamicEditor(
      existing ? `Modifica Scenario — ${existing.title}` : "Nuovo Scenario",
      `
        <div class="field">
          <label for="fScenTitle">Titolo dello scenario</label>
          <input class="input" id="fScenTitle" required value="${escapeHtml(sc.title)}" placeholder="Es. Villa abbandonata sul Lago di Como">
        </div>
        <div class="field">
          <label for="fScenSetting">Luogo e contesto</label>
          <textarea class="textarea" id="fScenSetting">${escapeHtml(sc.setting)}</textarea>
        </div>
        <div class="field">
          <label for="fScenAtmo">Atmosfera</label>
          <input class="input" id="fScenAtmo" value="${escapeHtml(sc.atmosphere)}">
        </div>
        <div class="field">
          <label for="fScenPremise">Premessa iniziale</label>
          <textarea class="textarea" id="fScenPremise">${escapeHtml(sc.opening_premise)}</textarea>
        </div>
        <div class="field">
          <label for="fScenStyle">Stile consigliato</label>
          <select class="select" id="fScenStyle">
            ${LITERARY_STYLES.map((s) => `<option value="${escapeHtml(s.id)}" ${sc.default_style === s.id ? "selected" : ""}>${escapeHtml(s.label)}</option>`).join("")}
          </select>
        </div>
      `,
      async () => {
        await api.saveScenario({
          id: existing ? existing.id : null,
          title: document.getElementById("fScenTitle").value.trim(),
          setting: document.getElementById("fScenSetting").value.trim(),
          atmosphere: document.getElementById("fScenAtmo").value.trim(),
          opening_premise: document.getElementById("fScenPremise").value.trim(),
          default_style: document.getElementById("fScenStyle").value
        });
        renderAll();
        showToast("Scenario salvato.");
      }
    );
  }

  function openLoreModal(existing) {
    const entry = existing || { title: "", keywords: [], content: "", enabled: true, always_active: false };
    openDynamicEditor(
      existing ? `Modifica Lorebook — ${existing.title}` : "Nuova Voce Lorebook",
      `
        <div class="field">
          <label for="fLoreTitle">Titolo (luogo, oggetto, patto o segreto)</label>
          <input class="input" id="fLoreTitle" required value="${escapeHtml(entry.title)}" placeholder="Es. La Chiave della Serra">
        </div>
        <div class="field">
          <label for="fLoreKeys">Parole chiave di attivazione (separate da virgola)</label>
          <input class="input" id="fLoreKeys" value="${escapeHtml((entry.keywords || []).join(", "))}" placeholder="serra, chiave, cancello">
        </div>
        <div class="field">
          <label for="fLoreContent">Dettaglio che l'AI deve ricordare</label>
          <textarea class="textarea" id="fLoreContent" required>${escapeHtml(entry.content)}</textarea>
        </div>
      `,
      async () => {
        const keywords = document.getElementById("fLoreKeys").value
          .split(",")
          .map((k) => k.trim())
          .filter(Boolean);
        await api.saveLoreEntry(ui.activeStoryId, {
          id: existing ? existing.id : null,
          title: document.getElementById("fLoreTitle").value.trim(),
          keywords,
          content: document.getElementById("fLoreContent").value.trim(),
          enabled: entry.enabled !== false,
          always_active: Boolean(entry.always_active)
        });
        renderRightPanel();
        showToast("Voce Lorebook salvata.");
      }
    );
  }

  /* ========================================================================
     Esportazione reale file
     ======================================================================== */
  function downloadExport(format) {
    if (api.isLive()) {
      const a = document.createElement("a");
      a.href = api.getExportUrl(ui.activeStoryId, format);
      a.download = "";
      document.body.appendChild(a);
      a.click();
      a.remove();
      closeModal("modalExport");
      showToast("Esportazione avviata dal motore locale.");
      return;
    }
    const payload = api.buildExportContent(ui.activeStoryId, format);
    if (!payload) return;
    const blob = new Blob([payload.content], { type: payload.mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = payload.filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    closeModal("modalExport");
    showToast(`Esportazione pronta: ${payload.filename}`);
  }

  function setMobilePreview(enabled, showPinLock) {
    ui.mobilePreview = Boolean(enabled);
    document.body.classList.toggle("mobile-preview-mode", ui.mobilePreview);
    closeDrawers();
    if (!ui.mobilePreview) {
      document.getElementById("pinLockOverlay").classList.remove("open");
    } else if (showPinLock) {
      openPinLockScreen();
    }
  }

  function openPinLockScreen(customError) {
    document.getElementById("pinLockInput").value = "";
    const err = document.getElementById("pinLockError");
    if (customError) {
      err.textContent = customError;
      err.style.display = "block";
    } else {
      err.style.display = "none";
    }
    // Il pulsante "Mostra PIN del prototipo" è visibile solo in modalità dimostrativa o sul PC locale
    const hintBtn = document.getElementById("btnPinHint");
    if (hintBtn) hintBtn.style.display = api.isLocalhost ? "" : "none";
    document.getElementById("pinLockOverlay").classList.add("open");
    setTimeout(() => document.getElementById("pinLockInput").focus(), 60);
  }

  function renderAll() {
    applyVisualPreferences();
    renderLeftPanel();
    renderCenterStage();
    renderRightPanel();
  }

  /* ========================================================================
     Eventi Globali & Avvio
     ======================================================================== */
  function bindEvents() {
    document.getElementById("btnToggleLeft").addEventListener("click", () => {
      const left = document.getElementById("sidebarLeft");
      const right = document.getElementById("sidebarRight");
      if (isCompactViewport()) {
        const opening = !left.classList.contains("drawer-open");
        right.classList.remove("drawer-open");
        left.classList.toggle("drawer-open", opening);
        document.getElementById("drawerBackdrop").classList.toggle("open", opening);
      } else {
        left.classList.toggle("collapsed");
      }
    });

    document.getElementById("btnToggleRight").addEventListener("click", () => {
      const left = document.getElementById("sidebarLeft");
      const right = document.getElementById("sidebarRight");
      if (isCompactViewport()) {
        const opening = !right.classList.contains("drawer-open");
        left.classList.remove("drawer-open");
        right.classList.toggle("drawer-open", opening);
        document.getElementById("drawerBackdrop").classList.toggle("open", opening);
      } else {
        right.classList.toggle("collapsed");
      }
    });

    document.getElementById("drawerBackdrop").addEventListener("click", closeDrawers);

    document.querySelectorAll("[data-left-tab]").forEach((btn) => {
      btn.addEventListener("click", () => {
        ui.leftTab = btn.dataset.leftTab;
        renderLeftPanel();
      });
    });

    document.querySelectorAll("[data-right-tab]").forEach((btn) => {
      btn.addEventListener("click", () => {
        ui.rightTab = btn.dataset.rightTab;
        renderRightPanel();
      });
    });

    document.getElementById("headerExplicitPill").addEventListener("click", async () => {
      const story = ensureActiveStory();
      if (!story) return;
      const next = !story.settings.explicit_mode;
      await api.updateStorySettings(ui.activeStoryId, { explicit_mode: next });
      renderAll();
      showToast(next ? "Modalità Esplicita attivata." : "Modalità Esplicita disattivata.");
    });

    document.getElementById("btnToggleMobilePreview").addEventListener("click", () => {
      setMobilePreview(!ui.mobilePreview, false);
    });
    document.getElementById("btnExitMobilePreview").addEventListener("click", () => {
      setMobilePreview(false, false);
    });
    document.getElementById("btnSimulatePinFromBanner").addEventListener("click", () => openPinLockScreen());
    document.getElementById("btnOpenModels").addEventListener("click", openModelsModal);
    document.getElementById("btnOpenRemote").addEventListener("click", openRemoteModal);
    document.getElementById("btnOpenUpdates").addEventListener("click", openUpdatesModal);
    document.getElementById("btnOpenAppearance").addEventListener("click", openAppearanceModal);
    document.getElementById("btnOpenExport").addEventListener("click", () => openModal("modalExport"));

    document.getElementById("btnCheckUpdatesNow").addEventListener("click", async () => {
      renderUpdatesModalBody(true);
      try {
        const res = await api.checkForUpdates();
        renderUpdateBadge();
        renderUpdatesModalBody(false);
        showToast(res.message || "Controllo aggiornamenti completato.");
      } catch (err) {
        renderUpdatesModalBody(false);
        showToast(err.message || "Impossibile controllare gli aggiornamenti.");
      }
    });

    const btnPickZipFooter = document.getElementById("btnPickLocalUpdateZip");
    if (btnPickZipFooter) {
      btnPickZipFooter.addEventListener("click", handlePickLocalUpdateZip);
    }

    document.getElementById("btnImportLocalGguf").addEventListener("click", async () => {
      try {
        let chosenPath = "";
        if (api.isLive() && api.isLocalhost) {
          const picked = await api.browseLocalGguf();
          if (picked.cancelled || !picked.file_path) return;
          chosenPath = picked.file_path;
        } else {
          const fileInput = window.prompt(
            "Inserisci il nome del file .gguf locale (modalità dimostrativa):",
            "mio-modello-italiano-12b-Q5_K_M.gguf"
          );
          if (!fileInput || !fileInput.trim()) return;
          chosenPath = fileInput.trim();
        }
        const isDirector = window.confirm(
          "Clicca OK per usarlo come AI Attore (Scheda Video / VRAM), oppure Annulla per usarlo come AI Regista (RAM / CPU)."
        );
        await api.importLocalModel(chosenPath, isDirector ? "actor" : "director");
        renderModelsModalBody();
        showToast("Modello locale importato con successo.");
      } catch (err) {
        showToast(err.message || "Impossibile importare il file .gguf.");
      }
    });

    document.getElementById("btnRemoteLogout").addEventListener("click", async () => {
      if (!window.confirm("Vuoi disconnettere questo smartphone dalla sessione locale?")) return;
      await api.logoutRemoteSession();
      openPinLockScreen("Sessione chiusa. Inserisci nuovamente il PIN dal PC per rientrare.");
    });

    document.getElementById("btnTestMobilePinFlow").addEventListener("click", () => {
      closeModal("modalRemote");
      setMobilePreview(true, true);
    });

    async function attemptPinUnlock() {
      const val = document.getElementById("pinLockInput").value;
      const res = await api.verifyRemotePin(val);
      const err = document.getElementById("pinLockError");
      if (res.ok) {
        document.getElementById("pinLockOverlay").classList.remove("open");
        err.style.display = "none";
        if (api.isLive() && !api.isLocalhost) {
          await api.init();
          renderAll();
        }
        showToast("Smartphone collegato in sicurezza sulla rete locale.");
      } else {
        err.textContent = res.message;
        err.style.display = "block";
      }
    }

    document.getElementById("btnPinUnlock").addEventListener("click", attemptPinUnlock);
    document.getElementById("pinLockInput").addEventListener("keydown", (e) => {
      if (e.key === "Enter") attemptPinUnlock();
    });
    document.getElementById("btnPinHint").addEventListener("click", () => {
      const rem = api.getStateSnapshot().remote;
      const raw = (rem && rem.pin_display ? rem.pin_display.replace(/\D/g, "") : (rem && rem.pin_raw)) || "";
      document.getElementById("pinLockInput").value = raw;
      showToast(`PIN attuale: ${api.formatPin(raw)}`);
    });

    document.querySelectorAll("[data-export-format]").forEach((btn) => {
      btn.addEventListener("click", () => downloadExport(btn.dataset.exportFormat));
    });

    document.getElementById("modalEditorForm").addEventListener("submit", async (e) => {
      e.preventDefault();
      try {
        if (ui.editorSubmitHandler) await ui.editorSubmitHandler();
        closeModal("modalEditor");
      } catch (err) {
        showToast(err.message || "Errore durante il salvataggio.");
      }
    });

    document.querySelectorAll("[data-close-modal]").forEach((btn) => {
      btn.addEventListener("click", () => closeModal(btn.dataset.closeModal));
    });
    document.querySelectorAll(".modal-backdrop").forEach((backdrop) => {
      backdrop.addEventListener("click", (e) => {
        if (e.target === backdrop) backdrop.classList.remove("open");
      });
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        closeAllModals();
        closeDrawers();
      }
    });

    const composer = document.getElementById("composerInput");
    composer.addEventListener("input", () => {
      composer.style.height = "auto";
      composer.style.height = Math.min(170, composer.scrollHeight) + "px";
    });
    composer.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        handleSendMessage();
      }
    });

    document.getElementById("btnSend").addEventListener("click", handleSendMessage);
    document.getElementById("btnStop").addEventListener("click", () => api.stopStreaming());

    document.getElementById("userPersonaSelect").addEventListener("change", async (e) => {
      await api.setStoryUserPersona(ui.activeStoryId, e.target.value);
      renderAll();
      const chosen = api.getPersona(e.target.value);
      if (chosen) showToast(`Ora stai scrivendo come «${chosen.name}».`);
    });

    document.getElementById("btnInsertAction").addEventListener("click", () => {
      const start = composer.selectionStart;
      const end = composer.selectionEnd;
      const sel = composer.value.slice(start, end) || "descrivi un gesto o un'azione";
      composer.setRangeText(`*${sel}* `, start, end, "end");
      composer.focus();
    });

    document.getElementById("btnInsertDialogue").addEventListener("click", () => {
      const start = composer.selectionStart;
      const end = composer.selectionEnd;
      const sel = composer.value.slice(start, end) || "scrivi la tua battuta";
      composer.setRangeText(`«${sel}» `, start, end, "end");
      composer.focus();
    });

    setupDesktopWindowControls();
  }

  /* ========================================================================
     Controlli Finestra Desktop Nativa (pywebview / WebView2)
     Visibili SOLO quando l'app è eseguita nella finestra desktop senza cornice.
     ======================================================================== */
  let desktopControlsBound = false;

  function _updateMaximizeIcon(isMaximized) {
    document.body.classList.toggle("window-maximized", Boolean(isMaximized));
    const btn = document.getElementById("btnWinMaximize");
    if (!btn) return;
    if (isMaximized) {
      btn.title = "Ripristina dimensione finestra";
      btn.setAttribute("aria-label", "Ripristina dimensione finestra");
      btn.innerHTML = '<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><rect x="2.5" y="4.5" width="8.5" height="8.5" rx="1"/><path d="M5.5 4.5V3a1 1 0 0 1 1-1h6.5a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1h-1.5"/></svg>';
    } else {
      btn.title = "Ingrandisci finestra";
      btn.setAttribute("aria-label", "Ingrandisci finestra");
      btn.innerHTML = '<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><rect x="3" y="3" width="10" height="10" rx="1.2"/></svg>';
    }
  }

  function _activateDesktopShellUi() {
    if (!window.pywebview || !window.pywebview.api) return;
    document.body.classList.add("desktop-shell");
    const controls = document.getElementById("windowControls");
    if (controls) controls.style.display = "inline-flex";
    if (typeof window.pywebview.api.is_maximized === "function") {
      Promise.resolve(window.pywebview.api.is_maximized())
        .then((val) => _updateMaximizeIcon(Boolean(val)))
        .catch(() => {});
    }
  }

  function setupDesktopWindowControls() {
    if (desktopControlsBound) return;
    desktopControlsBound = true;

    window.addEventListener("pywebviewready", _activateDesktopShellUi);
    if (window.pywebview && window.pywebview.api) {
      _activateDesktopShellUi();
    }

    const btnMin = document.getElementById("btnWinMinimize");
    const btnMax = document.getElementById("btnWinMaximize");
    const btnClose = document.getElementById("btnWinClose");

    if (btnMin) {
      btnMin.addEventListener("click", () => {
        if (window.pywebview && window.pywebview.api && window.pywebview.api.minimize) {
          window.pywebview.api.minimize();
        }
      });
    }

    async function handleToggleMaximize() {
      if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.toggle_maximize) return;
      try {
        const res = await window.pywebview.api.toggle_maximize();
        _updateMaximizeIcon(Boolean(res && res.maximized));
      } catch (_err) {
        // Ignora errori transitori
      }
    }

    if (btnMax) {
      btnMax.addEventListener("click", handleToggleMaximize);
    }

    if (btnClose) {
      btnClose.addEventListener("click", () => {
        if (window.pywebview && window.pywebview.api && window.pywebview.api.close) {
          window.pywebview.api.close();
        } else {
          window.close();
        }
      });
    }

    document.querySelectorAll(".pywebview-drag-region").forEach((region) => {
      region.addEventListener("dblclick", (ev) => {
        if (ev.target && ev.target.closest("button, a, input, select")) return;
        handleToggleMaximize();
      });
    });

    // Ridimensionamento fluido dai bordi e dagli angoli della finestra senza cornice
    let activeResizePointer = null;
    let resizeStepInFlight = false;
    let resizeStepPending = false;
    let lastResizeScreenX = 0;
    let lastResizeScreenY = 0;

    async function pumpResizeStep() {
      if (resizeStepInFlight) {
        resizeStepPending = true;
        return;
      }
      if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.step_resize) return;
      resizeStepInFlight = true;
      try {
        await window.pywebview.api.step_resize(lastResizeScreenX, lastResizeScreenY);
      } catch (_err) {
        // Ignora errori transitori
      } finally {
        resizeStepInFlight = false;
        if (resizeStepPending && activeResizePointer !== null) {
          resizeStepPending = false;
          pumpResizeStep();
        }
      }
    }

    function finishResize(handleEl, pointerId) {
      if (activeResizePointer !== pointerId) return;
      activeResizePointer = null;
      resizeStepPending = false;
      try {
        if (handleEl && handleEl.hasPointerCapture && handleEl.hasPointerCapture(pointerId)) {
          handleEl.releasePointerCapture(pointerId);
        }
      } catch (_err) {}
      if (window.pywebview && window.pywebview.api && window.pywebview.api.end_resize) {
        window.pywebview.api.end_resize();
      }
    }

    document.querySelectorAll(".win-resize-handle").forEach((handleEl) => {
      handleEl.addEventListener("pointerdown", async (ev) => {
        if (ev.button !== 0) return;
        if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.begin_resize) return;
        const dir = handleEl.dataset.resizeDir || "";
        if (!dir) return;
        ev.preventDefault();
        ev.stopPropagation();
        activeResizePointer = ev.pointerId;
        lastResizeScreenX = ev.screenX;
        lastResizeScreenY = ev.screenY;
        try {
          handleEl.setPointerCapture(ev.pointerId);
        } catch (_err) {}
        try {
          const started = await window.pywebview.api.begin_resize(dir, ev.screenX, ev.screenY);
          if (!started) {
            finishResize(handleEl, ev.pointerId);
          }
        } catch (_err) {
          finishResize(handleEl, ev.pointerId);
        }
      });

      handleEl.addEventListener("pointermove", (ev) => {
        if (activeResizePointer !== ev.pointerId) return;
        ev.preventDefault();
        lastResizeScreenX = ev.screenX;
        lastResizeScreenY = ev.screenY;
        pumpResizeStep();
      });

      handleEl.addEventListener("pointerup", (ev) => finishResize(handleEl, ev.pointerId));
      handleEl.addEventListener("pointercancel", (ev) => finishResize(handleEl, ev.pointerId));
    });

    // In finestra desktop nativa apre i link esterni GitHub validati nel browser di sistema
    document.addEventListener("click", (ev) => {
      if (!window.pywebview || !window.pywebview.api || !window.pywebview.api.open_external_url) return;
      const link = ev.target && ev.target.closest ? ev.target.closest("a[href]") : null;
      if (!link) return;
      const safeHref = _safeGithubUrl(link.getAttribute("href") || "");
      if (safeHref) {
        ev.preventDefault();
        window.pywebview.api.open_external_url(safeHref);
      }
    });
  }

  document.addEventListener("DOMContentLoaded", async () => {
    if ("serviceWorker" in navigator && (window.location.protocol === "http:" || window.location.protocol === "https:")) {
      navigator.serviceWorker.register("./sw.js").catch(() => {});
    }
    bindEvents();
    const boot = await api.init();
    if (!boot.ok && boot.authRequired) {
      applyVisualPreferences();
      openPinLockScreen(boot.code === "LAN_DISABLED" ? boot.message : "");
      return;
    }
    ensureActiveStory();
    renderAll();
  });
})();
