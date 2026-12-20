use crate::commands::{ChatStartResult, ChatStreamEvent};
use crate::db::{
    Character, DatabaseManager, LorebookEntry, Message, Persona, Scenario, SendMessageInput, Story,
    StoryMemory,
};
use crate::events_hub::SharedEventHub;
use crate::llama_orchestrator::{DualAIOrchestrator, GenerationGuard, ACTOR_CONTEXT_TOKENS};
use crate::prompt_builder;
use crate::simulator;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn spawn_bg<F>(fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(fut);
    } else {
        tauri::async_runtime::spawn(fut);
    }
}

pub fn make_chat_event(story_id: &str, event_name: &str) -> ChatStreamEvent {
    ChatStreamEvent {
        story_id: story_id.to_string(),
        event: event_name.to_string(),
        message_id: None,
        speaker_id: None,
        speaker_name: None,
        variant_index: None,
        variants_total: None,
        delta: None,
        full_text: None,
        tokens_generated: None,
        tokens_per_sec: None,
        status: None,
        memory_updated: None,
        activated_lore_ids: None,
        code: None,
        message: None,
        is_regeneration: None,
        lore_event_title: None,
        lore_event_cliche: None,
        lore_event_summary: None,
    }
}

fn sanitize_ui_single_line(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut last_was_space = true;
    for ch in raw.trim().chars().take(max_chars) {
        if ch.is_control() || ch.is_whitespace() {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn build_fallback_lore_event(
    story: &Story,
    recent_lore_ids: &[String],
) -> Option<prompt_builder::LoreEventDirective> {
    let candidates = prompt_builder::select_lorebook_for_director_events(
        &story.lorebook,
        recent_lore_ids,
        10,
    );
    let entry = candidates.first()?;
    let raw_title = sanitize_ui_single_line(&entry.title, 100);
    let title = if raw_title.is_empty() {
        "Dettaglio dell'ambientazione".to_string()
    } else {
        raw_title.clone()
    };
    let cliche = match story.settings.literary_style.as_str() {
        "noir" => "Il segreto che affiora",
        "fantasy_epico" => "La pistola di Čechov",
        "intimista" => "Interruzione sul momento più teso",
        "contemporaneo" => "Imprevisto ambientale",
        "classico" => "Arrivo inatteso",
        "erotico" => "Interruzione sul momento più teso",
        _ => "La pistola di Čechov",
    };
    let content_preview = sanitize_ui_single_line(&entry.content, 180);
    let directive = if raw_title.is_empty() {
        if content_preview.is_empty() {
            "Riaffiora all'improvviso in scena un dettaglio inatteso dell'ambientazione, cambiando il ritmo del momento.".to_string()
        } else {
            format!("Entra concretamente in gioco un dettaglio dell'ambientazione: {content_preview}")
        }
    } else if content_preview.is_empty() {
        format!("Riaffiora all'improvviso in scena un elemento legato a «{raw_title}», cambiando il ritmo del momento.")
    } else {
        format!("Entra concretamente in gioco «{raw_title}»: {content_preview}")
    };
    Some(prompt_builder::LoreEventDirective {
        lore_id: entry.id.clone(),
        lore_title: title,
        cliche: cliche.to_string(),
        directive,
    })
}

fn emit_lore_event_triggered(
    events: &SharedEventHub,
    story_id: &str,
    lore_ev: &prompt_builder::LoreEventDirective,
) {
    let mut ev = make_chat_event(story_id, "director_status");
    ev.status = Some("event_triggered".to_string());
    ev.lore_event_title = Some(sanitize_ui_single_line(&lore_ev.lore_title, 100));
    ev.lore_event_cliche = Some(sanitize_ui_single_line(&lore_ev.cliche, 80));
    ev.lore_event_summary = Some(sanitize_ui_single_line(&lore_ev.directive, 160));
    ev.activated_lore_ids = Some(vec![lore_ev.lore_id.clone()]);
    events.emit_chat(ev);
}

pub fn emit_simulated_chat_sequence<F>(
    story_id: &str,
    ai_msg: &Message,
    is_regeneration: bool,
    mut emit: F,
) where
    F: FnMut(ChatStreamEvent),
{
    let text = ai_msg
        .variants
        .get(ai_msg.active_variant)
        .cloned()
        .unwrap_or_default();

    let mut start_ev = make_chat_event(story_id, "message_start");
    start_ev.message_id = Some(ai_msg.id.clone());
    start_ev.speaker_id = Some(ai_msg.speaker_id.clone());
    start_ev.speaker_name = Some(ai_msg.speaker_name.clone());
    start_ev.variant_index = Some(ai_msg.active_variant);
    start_ev.variants_total = Some(ai_msg.variants.len());
    start_ev.is_regeneration = Some(is_regeneration);
    emit(start_ev);

    let mut tok_ev = make_chat_event(story_id, "token");
    tok_ev.message_id = Some(ai_msg.id.clone());
    tok_ev.delta = Some(text.clone());
    emit(tok_ev);

    let approx_tokens = (text.chars().count() / 4).max(1);
    let mut done_ev = make_chat_event(story_id, "message_done");
    done_ev.message_id = Some(ai_msg.id.clone());
    done_ev.full_text = Some(text);
    done_ev.variant_index = Some(ai_msg.active_variant);
    done_ev.tokens_generated = Some(approx_tokens);
    done_ev.tokens_per_sec = Some(0.0);
    done_ev.is_regeneration = Some(is_regeneration);
    emit(done_ev);
}

#[derive(Debug, Clone)]
pub(crate) struct PromptBuildContext {
    story: Story,
    speaker: Character,
    active_chars: Vec<Character>,
    user_persona: Persona,
    all_personas: Vec<Persona>,
    scenario: Option<Scenario>,
}

impl PromptBuildContext {
    fn from_db(
        db: &DatabaseManager,
        story: Story,
        speaker: Character,
        user_persona: Persona,
        all_personas: Vec<Persona>,
    ) -> Result<Self, String> {
        let all_chars = db.list_characters()?;
        let active_chars: Vec<Character> = story
            .active_character_ids
            .iter()
            .filter_map(|cid| all_chars.iter().find(|c| &c.id == cid).cloned())
            .collect();
        let scenario = match story.scenario_id.as_deref() {
            Some(sid) => db.list_scenarios()?.into_iter().find(|s| s.id == sid),
            None => None,
        };
        Ok(Self {
            story,
            speaker,
            active_chars,
            user_persona,
            all_personas,
            scenario,
        })
    }

    fn build_actor_prompt(
        &self,
        pre_turn_analysis: Option<&prompt_builder::PreTurnAnalysis>,
        is_manual_lore_event_turn: bool,
    ) -> prompt_builder::BuiltPrompt {
        prompt_builder::build_actor_prompt_for_turn(
            &self.story,
            &self.speaker,
            &self.active_chars,
            &self.user_persona,
            &self.all_personas,
            self.scenario.as_ref(),
            ACTOR_CONTEXT_TOKENS,
            pre_turn_analysis,
            is_manual_lore_event_turn,
        )
    }
}

#[allow(clippy::too_many_arguments)]
async fn maybe_run_pre_turn_brief(
    events: &SharedEventHub,
    db: &DatabaseManager,
    orch: &DualAIOrchestrator,
    story_id: &str,
    prompt_ctx: &PromptBuildContext,
    lore_event_mode_requested: prompt_builder::LoreEventRequestMode,
    cancel_flag: &AtomicBool,
) -> Option<prompt_builder::PreTurnAnalysis> {
    if cancel_flag.load(Ordering::SeqCst)
        || !db.get_director_enabled().unwrap_or(false)
        || !orch.is_director_ready()
    {
        return None;
    }

    let is_opening = prompt_builder::story_is_opening_turn(&prompt_ctx.story);
    let has_opening_context = prompt_builder::should_run_opening_pre_turn_director(
        &prompt_ctx.story,
        prompt_ctx.scenario.as_ref(),
    );

    let (last_event_assistant_count, recent_lore_ids) = orch.lore_event_state_for_story(story_id);

    let effective_lore_mode = match lore_event_mode_requested {
        prompt_builder::LoreEventRequestMode::Forced => {
            if prompt_builder::story_has_usable_lorebook(&prompt_ctx.story) {
                prompt_builder::LoreEventRequestMode::Forced
            } else {
                prompt_builder::LoreEventRequestMode::None
            }
        }
        prompt_builder::LoreEventRequestMode::Auto => {
            if prompt_ctx.story.settings.director_enabled
                && prompt_builder::should_consider_auto_lore_event(
                    &prompt_ctx.story,
                    last_event_assistant_count,
                )
            {
                prompt_builder::LoreEventRequestMode::Auto
            } else {
                prompt_builder::LoreEventRequestMode::None
            }
        }
        prompt_builder::LoreEventRequestMode::None => prompt_builder::LoreEventRequestMode::None,
    };

    let want_coherence_check = prompt_ctx.story.settings.pre_turn_director
        && prompt_ctx.story.settings.director_enabled
        && (!is_opening || has_opening_context);

    let want_lore_event = effective_lore_mode != prompt_builder::LoreEventRequestMode::None;

    if !want_coherence_check && !want_lore_event {
        return None;
    }

    let mut check_ev = make_chat_event(story_id, "director_status");
    check_ev.status = Some(
        if effective_lore_mode == prompt_builder::LoreEventRequestMode::Forced {
            "event_planning".to_string()
        } else {
            "checking".to_string()
        },
    );
    events.emit_chat(check_ev);

    let pre_msgs = if want_coherence_check {
        prompt_builder::build_pre_turn_director_prompt_full(
            &prompt_ctx.story,
            &prompt_ctx.speaker,
            &prompt_ctx.user_persona,
            prompt_ctx.scenario.as_ref(),
            prompt_builder::DEFAULT_PRE_TURN_RECENT_TURNS,
            effective_lore_mode,
            &recent_lore_ids,
        )
    } else {
        prompt_builder::build_lore_event_only_director_prompt(
            &prompt_ctx.story,
            &prompt_ctx.speaker,
            &prompt_ctx.user_persona,
            prompt_ctx.scenario.as_ref(),
            prompt_builder::DEFAULT_PRE_TURN_RECENT_TURNS,
            effective_lore_mode == prompt_builder::LoreEventRequestMode::Forced,
            &recent_lore_ids,
        )
    };

    let last_user_visible = if is_opening || !want_coherence_check {
        None
    } else {
        prompt_builder::last_visible_user_message(&prompt_ctx.story)
    };

    let mut analysis = orch
        .run_pre_turn_director_brief_with_lore(
            &pre_msgs,
            last_user_visible.as_deref(),
            &prompt_ctx.story.lorebook,
            want_lore_event,
            cancel_flag,
        )
        .await;

    // Se l'utente ha premuto esplicitamente «Lancia evento ora» e il modello CPU ha avuto timeout
    // o non ha restituito un evento valido, garantiamo un fallback pulito dalla voce meno recente.
    if !cancel_flag.load(Ordering::SeqCst)
        && effective_lore_mode == prompt_builder::LoreEventRequestMode::Forced
    {
        let has_event = analysis
            .as_ref()
            .and_then(|a| a.lore_event.as_ref())
            .is_some();
        if !has_event {
            if let Some(fallback_ev) = build_fallback_lore_event(&prompt_ctx.story, &recent_lore_ids)
            {
                match analysis.as_mut() {
                    Some(existing) => existing.lore_event = Some(fallback_ev),
                    None => {
                        analysis = Some(prompt_builder::PreTurnAnalysis {
                            brief_text: String::new(),
                            barrier_active: false,
                            barrier_description: String::new(),
                            filtered_last_user_turn: None,
                            hidden_behind_barrier: None,
                            lore_event: Some(fallback_ev),
                        });
                    }
                }
            }
        }
    }

    if !cancel_flag.load(Ordering::SeqCst) {
        if let Some(lore_ev) = analysis.as_ref().and_then(|a| a.lore_event.as_ref()) {
            let next_assistant_count =
                prompt_builder::count_assistant_messages(&prompt_ctx.story) + 1;
            orch.record_lore_event(story_id, next_assistant_count, &lore_ev.lore_id);
            emit_lore_event_triggered(events, story_id, lore_ev);
        } else {
            let mut ready_ev = make_chat_event(story_id, "director_status");
            ready_ev.status = Some("ready".to_string());
            events.emit_chat(ready_ev);
        }
    } else {
        let mut ready_ev = make_chat_event(story_id, "director_status");
        ready_ev.status = Some("ready".to_string());
        events.emit_chat(ready_ev);
    }

    analysis
}

#[allow(clippy::too_many_arguments)]
async fn stream_actor_response_and_emit(
    events: &SharedEventHub,
    db: &DatabaseManager,
    orch: &DualAIOrchestrator,
    story_id: &str,
    msg_id: &str,
    speaker_name: &str,
    variant_idx: usize,
    is_regeneration: bool,
    cancel_flag: &AtomicBool,
    built: &prompt_builder::BuiltPrompt,
) -> String {
    let started = Instant::now();
    let mut prefix_filter = prompt_builder::SpeakerPrefixStreamFilter::new(speaker_name);
    let stream_res = orch
        .stream_actor_completion_with_flag(built, cancel_flag, |delta| {
            if let Some(clean_delta) = prefix_filter.push(delta) {
                let mut ev = make_chat_event(story_id, "token");
                ev.message_id = Some(msg_id.to_string());
                ev.delta = Some(clean_delta);
                events.emit_chat(ev);
            }
        })
        .await;

    if let Some(trailing) = prefix_filter.finish() {
        let mut ev = make_chat_event(story_id, "token");
        ev.message_id = Some(msg_id.to_string());
        ev.delta = Some(trailing);
        events.emit_chat(ev);
    }

    let mut had_stream_error = false;
    let mut full_text = match stream_res {
        Ok(txt) => prompt_builder::clean_actor_output(&txt, speaker_name),
        Err(err) => {
            had_stream_error = true;
            let mut err_ev = make_chat_event(story_id, "error");
            err_ev.message_id = Some(msg_id.to_string());
            err_ev.code = Some("STREAM_ERROR".to_string());
            err_ev.message = Some(err);
            events.emit_chat(err_ev);
            String::new()
        }
    };

    // Rete di sicurezza per risposte vuote (es. modello thinking che esaurisce il budget sul ragionamento
    // interno o template non allineato): esegue 1 retry trasparente prima di mostrare un errore chiaro.
    if !cancel_flag.load(Ordering::SeqCst)
        && !had_stream_error
        && full_text.trim().is_empty()
    {
        let mut retry_status = make_chat_event(story_id, "director_status");
        retry_status.status = Some("empty_retry".to_string());
        events.emit_chat(retry_status);

        let mut reset_ev = make_chat_event(story_id, "token");
        reset_ev.message_id = Some(msg_id.to_string());
        reset_ev.full_text = Some(String::new());
        events.emit_chat(reset_ev);

        let retry_built = prompt_builder::build_empty_response_retry_prompt(built, speaker_name);
        let mut retry_prefix_filter = prompt_builder::SpeakerPrefixStreamFilter::new(speaker_name);
        let retry_res = orch
            .stream_actor_completion_with_flag(&retry_built, cancel_flag, |delta| {
                if let Some(clean_delta) = retry_prefix_filter.push(delta) {
                    let mut ev = make_chat_event(story_id, "token");
                    ev.message_id = Some(msg_id.to_string());
                    ev.delta = Some(clean_delta);
                    events.emit_chat(ev);
                }
            })
            .await;

        if let Some(trailing) = retry_prefix_filter.finish() {
            let mut ev = make_chat_event(story_id, "token");
            ev.message_id = Some(msg_id.to_string());
            ev.delta = Some(trailing);
            events.emit_chat(ev);
        }

        match retry_res {
            Ok(retry_txt) => {
                let retry_clean = prompt_builder::clean_actor_output(&retry_txt, speaker_name);
                if !retry_clean.trim().is_empty() {
                    full_text = retry_clean;
                }
            }
            Err(err) => {
                had_stream_error = true;
                let mut err_ev = make_chat_event(story_id, "error");
                err_ev.message_id = Some(msg_id.to_string());
                err_ev.code = Some("STREAM_ERROR".to_string());
                err_ev.message = Some(err);
                events.emit_chat(err_ev);
            }
        }

        if !cancel_flag.load(Ordering::SeqCst)
            && !had_stream_error
            && full_text.trim().is_empty()
        {
            let mut err_ev = make_chat_event(story_id, "error");
            err_ev.message_id = Some(msg_id.to_string());
            err_ev.code = Some("EMPTY_RESPONSE".to_string());
            err_ev.message = Some(
                "L'AI Attore non ha prodotto testo visibile (possibile ragionamento interno o template incompatibile). Aggiorna il motore llama-server in Modelli AI e riprova.".to_string(),
            );
            events.emit_chat(err_ev);
        }
    }

    // Rete di sicurezza Scudo Lingua Italiana: se la risposta dell'AI Attore ha subito una deriva
    // verso l'inglese (non interrotta dall'utente), esegue 1 solo retry trasparente con vincolo rinforzato.
    if !cancel_flag.load(Ordering::SeqCst)
        && !full_text.trim().is_empty()
        && prompt_builder::detect_english_drift(&full_text)
    {
        let intrusive_words = prompt_builder::find_intrusive_english_words(&full_text);
        let mut retry_status = make_chat_event(story_id, "director_status");
        retry_status.status = Some("language_retry".to_string());
        events.emit_chat(retry_status);

        // Reset pulito del fumetto live su PC e Android prima dello streaming sostitutivo
        let mut reset_ev = make_chat_event(story_id, "token");
        reset_ev.message_id = Some(msg_id.to_string());
        reset_ev.full_text = Some(String::new());
        events.emit_chat(reset_ev);

        let retry_built = prompt_builder::build_italian_retry_prompt_with_words(
            built,
            speaker_name,
            &intrusive_words,
        );
        let mut retry_prefix_filter = prompt_builder::SpeakerPrefixStreamFilter::new(speaker_name);
        let retry_res = orch
            .stream_actor_completion_with_flag(&retry_built, cancel_flag, |delta| {
                if let Some(clean_delta) = retry_prefix_filter.push(delta) {
                    let mut ev = make_chat_event(story_id, "token");
                    ev.message_id = Some(msg_id.to_string());
                    ev.delta = Some(clean_delta);
                    events.emit_chat(ev);
                }
            })
            .await;

        if let Some(trailing) = retry_prefix_filter.finish() {
            let mut ev = make_chat_event(story_id, "token");
            ev.message_id = Some(msg_id.to_string());
            ev.delta = Some(trailing);
            events.emit_chat(ev);
        }

        if let Ok(retry_txt) = retry_res {
            let retry_clean = prompt_builder::clean_actor_output(&retry_txt, speaker_name);
            if !retry_clean.trim().is_empty() {
                full_text = retry_clean;
            }
        }
    }

    let _ = db.update_message_variant_text(story_id, msg_id, variant_idx, &full_text);

    let elapsed = started.elapsed().as_secs_f64().max(0.05);
    let (approx_tokens, tok_per_sec) = if full_text.trim().is_empty() {
        (0usize, 0.0f64)
    } else {
        let t = (full_text.chars().count() / 4).max(1);
        let tps = ((t as f64 / elapsed) * 10.0).round() / 10.0;
        (t, tps)
    };

    let mut done_ev = make_chat_event(story_id, "message_done");
    done_ev.message_id = Some(msg_id.to_string());
    done_ev.full_text = Some(full_text.clone());
    done_ev.variant_index = Some(variant_idx);
    done_ev.tokens_generated = Some(approx_tokens);
    done_ev.tokens_per_sec = Some(tok_per_sec);
    done_ev.is_regeneration = Some(is_regeneration);
    events.emit_chat(done_ev);

    full_text
}

#[allow(clippy::too_many_arguments)]
fn spawn_actor_stream_and_director(
    events: Arc<SharedEventHub>,
    db: Arc<DatabaseManager>,
    orch: Arc<DualAIOrchestrator>,
    gen_guard: GenerationGuard,
    story_id: String,
    msg_id: String,
    speaker: &Character,
    story_director_enabled: bool,
    prompt_ctx: PromptBuildContext,
    lore_event_mode: prompt_builder::LoreEventRequestMode,
    is_manual_lore_event_turn: bool,
) {
    let mut start_ev = make_chat_event(&story_id, "message_start");
    start_ev.message_id = Some(msg_id.clone());
    start_ev.speaker_id = Some(speaker.id.clone());
    start_ev.speaker_name = Some(speaker.name.clone());
    start_ev.variant_index = Some(0);
    start_ev.variants_total = Some(1);
    start_ev.is_regeneration = Some(false);

    let speaker_name = speaker.name.clone();

    spawn_bg(async move {
        let cancel_flag = gen_guard.cancel_flag();
        let is_opening = prompt_builder::story_is_opening_turn(&prompt_ctx.story);
        events.emit_chat(start_ev);

        let analysis = maybe_run_pre_turn_brief(
            &events,
            &db,
            &orch,
            &story_id,
            &prompt_ctx,
            lore_event_mode,
            &cancel_flag,
        )
        .await;
        if cancel_flag.load(Ordering::SeqCst) {
            // Annullato prima dell'avvio dell'AI Attore (es. durante il controllo pre-turno o evento):
            // ripulisce l'eventuale placeholder vuoto al turno 1 o su lancio evento manuale.
            if is_opening || is_manual_lore_event_turn {
                let _ = db.delete_empty_message_if_present(&story_id, &msg_id);
            }
            let mut done_ev = make_chat_event(&story_id, "message_done");
            done_ev.message_id = Some(msg_id.clone());
            done_ev.full_text = Some(String::new());
            done_ev.variant_index = Some(0);
            done_ev.tokens_generated = Some(0);
            done_ev.tokens_per_sec = Some(0.0);
            done_ev.is_regeneration = Some(false);
            events.emit_chat(done_ev);
            drop(gen_guard);
            events.emit_story_updated(&story_id, "message_done");
            return;
        }
        let built = prompt_ctx.build_actor_prompt(analysis.as_ref(), is_manual_lore_event_turn);
        let activated_lore_ids = built.activated_lore_ids.clone();

        let generated_text = stream_actor_response_and_emit(
            &events,
            &db,
            &orch,
            &story_id,
            &msg_id,
            &speaker_name,
            0,
            false,
            &cancel_flag,
            &built,
        )
        .await;
        if generated_text.trim().is_empty() && (is_opening || is_manual_lore_event_turn) {
            let _ = db.delete_empty_message_if_present(&story_id, &msg_id);
        }
        // Rilascia il lock di generazione prima del post-turno asincrono del Regista
        let was_cancelled = cancel_flag.load(Ordering::SeqCst);
        drop(gen_guard);
        events.emit_story_updated(&story_id, "message_done");

        if !was_cancelled
            && db.get_director_enabled().unwrap_or(false)
            && story_director_enabled
            && orch.is_director_ready()
        {
            let mut dir_start = make_chat_event(&story_id, "director_status");
            dir_start.status = Some("updating".to_string());
            events.emit_chat(dir_start);

            let outcome = orch.run_director_memory_update(&story_id).await;
            let mut dir_done = make_chat_event(&story_id, "director_status");
            dir_done.status = Some("ready".to_string());
            dir_done.memory_updated = Some(outcome.memory_updated);
            dir_done.activated_lore_ids = Some(activated_lore_ids);
            events.emit_chat(dir_done);
            if outcome.memory_updated {
                events.emit_story_updated(&story_id, "director_memory_updated");
            }
            if let Some(saved_lore) = outcome.auto_saved_lore {
                let mut lore_ev = make_chat_event(&story_id, "director_status");
                lore_ev.status = Some("lore_auto_saved".to_string());
                lore_ev.lore_event_title = Some(sanitize_ui_single_line(&saved_lore.title, 100));
                lore_ev.lore_event_summary = Some(sanitize_ui_single_line(&saved_lore.content, 160));
                lore_ev.activated_lore_ids = Some(vec![saved_lore.id]);
                events.emit_chat(lore_ev);
                events.emit_story_updated(&story_id, "lorebook_updated");
            }
        }
    });
}

fn validate_story_is_empty(db: &DatabaseManager, story_id: &str) -> Result<Story, String> {
    let story = db.get_story(story_id)?;
    if !story.messages.is_empty() {
        return Err(
            "La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."
                .to_string(),
        );
    }
    Ok(story)
}

pub fn validate_start_story_preconditions(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
    story_id: &str,
) -> Result<Story, String> {
    let story = validate_story_is_empty(db, story_id)?;
    if orchestrator.is_generating(story_id) {
        return Err("È già in corso una risposta per questa storia.".to_string());
    }
    Ok(story)
}

fn prepare_real_start_story_under_lock(
    db: &DatabaseManager,
    story_id: &str,
    target_character_id: Option<&str>,
) -> Result<(Story, Character, Message, PromptBuildContext), String> {
    let story = validate_story_is_empty(db, story_id)?;
    let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
    let all_personas = db.list_personas()?;
    let user_persona = all_personas
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .cloned()
        .or_else(|| all_personas.first().cloned())
        .ok_or_else(|| "Personaggio utente della storia non trovato.".to_string())?;

    let prompt_ctx =
        PromptBuildContext::from_db(db, story, speaker.clone(), user_persona, all_personas)?;
    let ai_msg = db.append_message(
        story_id,
        "assistant",
        &speaker.id,
        &speaker.name,
        &speaker.avatar_initials,
        &speaker.avatar_accent,
        "",
    )?;
    let story_with_placeholder = db.get_story(story_id)?;
    Ok((story_with_placeholder, speaker, ai_msg, prompt_ctx))
}

pub fn start_story_with_ai_sim_core<F>(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
    story_id: &str,
    target_character_id: Option<&str>,
    emit: F,
) -> Result<ChatStartResult, String>
where
    F: FnMut(ChatStreamEvent),
{
    validate_start_story_preconditions(db, orchestrator, story_id)?;
    let (updated_story, ai_msg) =
        simulator::start_simulated_story_with_ai(db, story_id, target_character_id)?;
    emit_simulated_chat_sequence(story_id, &ai_msg, false, emit);

    Ok(ChatStartResult {
        story_id: story_id.to_string(),
        message_id: ai_msg.id.clone(),
        speaker_id: ai_msg.speaker_id.clone(),
        speaker_name: ai_msg.speaker_name.clone(),
        variant_index: ai_msg.active_variant,
        variants_total: ai_msg.variants.len(),
        simulated: true,
        story: Some(updated_story),
        message: Some(ai_msg),
    })
}

#[cfg(test)]
pub(crate) fn prepare_real_start_story_with_ai(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
    story_id: &str,
    target_character_id: Option<&str>,
) -> Result<(Story, Character, Message, PromptBuildContext), String> {
    validate_start_story_preconditions(db, orchestrator, story_id)?;
    if !orchestrator.is_actor_ready() {
        return Err(
            "ACTOR_NOT_READY: Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI."
                .to_string(),
        );
    }
    prepare_real_start_story_under_lock(db, story_id, target_character_id)
}

fn ensure_dual_ai_ready(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
) -> Result<(), String> {
    let actor_ready = orchestrator.is_actor_ready();
    let director_enabled = db.get_director_enabled().unwrap_or(false);
    let director_ready = director_enabled && orchestrator.is_director_ready();

    match (actor_ready, director_ready) {
        (true, true) => Ok(()),
        (false, false) => Err(
            "DUAL_AI_NOT_READY: Entrambe le AI (Attore in GPU VRAM e Regista in CPU/RAM) sono spente o non ancora pronte. Avviale entrambe prima di inviare un messaggio (oppure attiva la «Prova simulata»)."
                .to_string(),
        ),
        (false, true) => Err(
            "ACTOR_NOT_READY: L'AI Attore (GPU VRAM) è spenta o non ancora pronta. Avviala prima di inviare un messaggio (oppure attiva la «Prova simulata»)."
                .to_string(),
        ),
        (true, false) => Err(
            "DIRECTOR_NOT_READY: L'AI Regista (CPU/RAM) è disattivata o spenta. Attivala e avviala prima di inviare un messaggio (oppure attiva la «Prova simulata»)."
                .to_string(),
        ),
    }
}

pub fn start_story_with_ai_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    target_character_id: Option<&str>,
    use_simulation: Option<bool>,
) -> Result<ChatStartResult, String> {
    if use_simulation == Some(true) {
        let res = start_story_with_ai_sim_core(
            &db,
            &orchestrator,
            story_id,
            target_character_id,
            |ev| events.emit_chat(ev),
        )?;
        events.emit_story_updated(story_id, "ai_first_move");
        return Ok(res);
    }

    ensure_dual_ai_ready(&db, &orchestrator)?;
    // Acquisisce il lock di generazione PRIMA di leggere/mutare SQLite (elimina race condition TOCTOU).
    let gen_guard = orchestrator.begin_generation(story_id)?;
    let (story_with_placeholder, speaker, ai_msg, prompt_ctx) =
        prepare_real_start_story_under_lock(&db, story_id, target_character_id)?;

    events.emit_story_updated(story_id, "ai_first_move_started");
    spawn_actor_stream_and_director(
        events,
        db,
        orchestrator,
        gen_guard,
        story_id.to_string(),
        ai_msg.id.clone(),
        &speaker,
        story_with_placeholder.settings.director_enabled,
        prompt_ctx,
        prompt_builder::LoreEventRequestMode::None,
        false,
    );

    Ok(ChatStartResult {
        story_id: story_id.to_string(),
        message_id: ai_msg.id.clone(),
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        variant_index: 0,
        variants_total: 1,
        simulated: false,
        story: Some(story_with_placeholder),
        message: Some(ai_msg),
    })
}

pub fn send_chat_message_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    input: SendMessageInput,
) -> Result<ChatStartResult, String> {
    if input.use_simulation == Some(true) {
        let updated_story = simulator::send_simulated_message(&db, story_id, input)?;
        let last_ai = updated_story
            .messages
            .iter()
            .rev()
            .find(|m| m.role == "assistant")
            .ok_or_else(|| "Risposta simulata non trovata.".to_string())?
            .clone();
        emit_simulated_chat_sequence(story_id, &last_ai, false, |ev| events.emit_chat(ev));
        events.emit_story_updated(story_id, "message_sent");

        return Ok(ChatStartResult {
            story_id: story_id.to_string(),
            message_id: last_ai.id.clone(),
            speaker_id: last_ai.speaker_id.clone(),
            speaker_name: last_ai.speaker_name.clone(),
            variant_index: last_ai.active_variant,
            variants_total: last_ai.variants.len(),
            simulated: true,
            story: Some(updated_story),
            message: None,
        });
    }

    if orchestrator.is_generating(story_id) {
        return Err("È già in corso una risposta per questa storia.".to_string());
    }
    ensure_dual_ai_ready(&db, &orchestrator)?;

    let trimmed = input.content.trim().to_string();
    if trimmed.is_empty() {
        return Err("Il messaggio non può essere vuoto.".to_string());
    }

    let story = db.get_story(story_id)?;
    let all_personas = db.list_personas()?;
    let target_persona_id = input
        .user_persona_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&story.user_persona_id);
    let user_persona = all_personas
        .iter()
        .find(|p| p.id == target_persona_id)
        .cloned()
        .ok_or_else(|| "Personaggio utente selezionato non trovato.".to_string())?;

    let speaker = db.pick_speaker_for_story(story_id, input.target_character_id.as_deref())?;
    let gen_guard = orchestrator.begin_generation(story_id)?;

    db.append_message(
        story_id,
        "user",
        &user_persona.id,
        &user_persona.name,
        &user_persona.avatar_initials,
        &user_persona.avatar_accent,
        &trimmed,
    )?;

    let updated_story = db.get_story(story_id)?;
    let prompt_ctx = PromptBuildContext::from_db(
        &db,
        updated_story.clone(),
        speaker.clone(),
        user_persona,
        all_personas,
    )?;

    let ai_msg = db.append_message(
        story_id,
        "assistant",
        &speaker.id,
        &speaker.name,
        &speaker.avatar_initials,
        &speaker.avatar_accent,
        "",
    )?;
    let story_with_placeholder = db.get_story(story_id)?;

    events.emit_story_updated(story_id, "user_message_added");
    spawn_actor_stream_and_director(
        events,
        db,
        orchestrator,
        gen_guard,
        story_id.to_string(),
        ai_msg.id.clone(),
        &speaker,
        updated_story.settings.director_enabled,
        prompt_ctx,
        prompt_builder::LoreEventRequestMode::Auto,
        false,
    );

    Ok(ChatStartResult {
        story_id: story_id.to_string(),
        message_id: ai_msg.id,
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        variant_index: 0,
        variants_total: 1,
        simulated: false,
        story: Some(story_with_placeholder),
        message: None,
    })
}

pub fn trigger_lore_event_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    target_character_id: Option<&str>,
    use_simulation: Option<bool>,
) -> Result<ChatStartResult, String> {
    if use_simulation == Some(true) {
        let _gen_guard = orchestrator.begin_generation(story_id)?;
        let (_, recent_lore_ids) = orchestrator.lore_event_state_for_story(story_id);
        let (updated_story, ai_msg, lore_ev) = simulator::trigger_simulated_lore_event(
            &db,
            story_id,
            target_character_id,
            &recent_lore_ids,
        )?;
        let assistant_count = prompt_builder::count_assistant_messages(&updated_story);
        orchestrator.record_lore_event(story_id, assistant_count, &lore_ev.lore_id);
        emit_lore_event_triggered(&events, story_id, &lore_ev);
        emit_simulated_chat_sequence(story_id, &ai_msg, false, |ev| events.emit_chat(ev));
        events.emit_story_updated(story_id, "lore_event_triggered");

        return Ok(ChatStartResult {
            story_id: story_id.to_string(),
            message_id: ai_msg.id.clone(),
            speaker_id: ai_msg.speaker_id.clone(),
            speaker_name: ai_msg.speaker_name.clone(),
            variant_index: ai_msg.active_variant,
            variants_total: ai_msg.variants.len(),
            simulated: true,
            story: Some(updated_story),
            message: Some(ai_msg),
        });
    }

    ensure_dual_ai_ready(&db, &orchestrator)?;

    // Acquisisce il lock di generazione PRIMA di leggere/mutare SQLite (elimina race condition TOCTOU).
    let gen_guard = orchestrator.begin_generation(story_id)?;
    let story = db.get_story(story_id)?;
    if !prompt_builder::story_has_usable_lorebook(&story) {
        return Err(
            "Aggiungi o attiva almeno una voce nel Lorebook di questa storia prima di lanciare un evento."
                .to_string(),
        );
    }

    let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
    let all_personas = db.list_personas()?;
    let user_persona = all_personas
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .cloned()
        .or_else(|| all_personas.first().cloned())
        .ok_or_else(|| "Personaggio utente della storia non trovato.".to_string())?;

    let prompt_ctx =
        PromptBuildContext::from_db(&db, story.clone(), speaker.clone(), user_persona, all_personas)?;

    let ai_msg = db.append_message(
        story_id,
        "assistant",
        &speaker.id,
        &speaker.name,
        &speaker.avatar_initials,
        &speaker.avatar_accent,
        "",
    )?;
    let story_with_placeholder = db.get_story(story_id)?;

    events.emit_story_updated(story_id, "lore_event_started");
    spawn_actor_stream_and_director(
        events,
        db,
        orchestrator,
        gen_guard,
        story_id.to_string(),
        ai_msg.id.clone(),
        &speaker,
        story_with_placeholder.settings.director_enabled,
        prompt_ctx,
        prompt_builder::LoreEventRequestMode::Forced,
        true,
    );

    Ok(ChatStartResult {
        story_id: story_id.to_string(),
        message_id: ai_msg.id.clone(),
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        variant_index: 0,
        variants_total: 1,
        simulated: false,
        story: Some(story_with_placeholder),
        message: Some(ai_msg),
    })
}

pub fn regenerate_chat_variant_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    message_id: &str,
    use_simulation: Option<bool>,
) -> Result<ChatStartResult, String> {
    if use_simulation == Some(true) {
        let msg = simulator::regenerate_simulated_variant(&db, story_id, message_id)?;
        emit_simulated_chat_sequence(story_id, &msg, true, |ev| events.emit_chat(ev));
        events.emit_story_updated(story_id, "variant_regenerated");

        return Ok(ChatStartResult {
            story_id: story_id.to_string(),
            message_id: msg.id.clone(),
            speaker_id: msg.speaker_id.clone(),
            speaker_name: msg.speaker_name.clone(),
            variant_index: msg.active_variant,
            variants_total: msg.variants.len(),
            simulated: true,
            story: None,
            message: Some(msg),
        });
    }

    if orchestrator.is_generating(story_id) {
        return Err("È già in corso una risposta per questa storia.".to_string());
    }
    ensure_dual_ai_ready(&db, &orchestrator)?;

    let story = db.get_story(story_id)?;
    let msg_idx = story
        .messages
        .iter()
        .position(|m| m.id == message_id && m.role == "assistant")
        .ok_or_else(|| "Messaggio AI da rigenerare non trovato.".to_string())?;

    let target_msg = &story.messages[msg_idx];
    let all_chars = db.list_characters()?;
    let speaker = all_chars
        .iter()
        .find(|c| c.id == target_msg.speaker_id)
        .cloned()
        .or_else(|| db.pick_speaker_for_story(story_id, None).ok())
        .ok_or_else(|| "Impossibile rigenerare: nessun personaggio AI configurato.".to_string())?;

    let all_personas = db.list_personas()?;
    let user_persona = all_personas
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .cloned()
        .ok_or_else(|| "Personaggio utente della storia non trovato.".to_string())?;

    let active_chars: Vec<Character> = story
        .active_character_ids
        .iter()
        .filter_map(|cid| all_chars.iter().find(|c| &c.id == cid).cloned())
        .collect();
    let scenario = match story.scenario_id.as_deref() {
        Some(sid) => db.list_scenarios()?.into_iter().find(|s| s.id == sid),
        None => None,
    };

    let mut story_slice = story.clone();
    story_slice.messages = story.messages[..msg_idx].to_vec();
    // Se si rigenera il 1° messaggio e la memoria non è bloccata dall'utente, ignora eventuali note
    // post-turno prodotte dal tentativo precedente scartato per ripartire puliti dallo Scenario.
    if msg_idx == 0 && !story_slice.memory.locked_by_user {
        story_slice.memory.summary.clear();
        story_slice.memory.director_notes.clear();
    }

    let prompt_ctx = PromptBuildContext {
        story: story_slice,
        speaker: speaker.clone(),
        active_chars,
        user_persona,
        all_personas,
        scenario,
    };
    let gen_guard = orchestrator.begin_generation(story_id)?;

    let updated_msg = db.add_message_variant(story_id, message_id, "")?;
    let variant_idx = updated_msg.active_variant;
    let variants_total = updated_msg.variants.len();

    let mut start_ev = make_chat_event(story_id, "message_start");
    start_ev.message_id = Some(message_id.to_string());
    start_ev.speaker_id = Some(speaker.id.clone());
    start_ev.speaker_name = Some(speaker.name.clone());
    start_ev.variant_index = Some(variant_idx);
    start_ev.variants_total = Some(variants_total);
    start_ev.is_regeneration = Some(true);

    let story_id_bg = story_id.to_string();
    let msg_id_bg = message_id.to_string();
    let speaker_name_bg = speaker.name.clone();

    spawn_bg(async move {
        let cancel_flag = gen_guard.cancel_flag();
        events.emit_chat(start_ev);
        let analysis = maybe_run_pre_turn_brief(
            &events,
            &db,
            &orchestrator,
            &story_id_bg,
            &prompt_ctx,
            prompt_builder::LoreEventRequestMode::None,
            &cancel_flag,
        )
        .await;
        let built = prompt_ctx.build_actor_prompt(analysis.as_ref(), false);
        let _ = stream_actor_response_and_emit(
            &events,
            &db,
            &orchestrator,
            &story_id_bg,
            &msg_id_bg,
            &speaker_name_bg,
            variant_idx,
            true,
            &cancel_flag,
            &built,
        )
        .await;
        drop(gen_guard);
        events.emit_story_updated(&story_id_bg, "variant_regenerated");
    });

    Ok(ChatStartResult {
        story_id: story_id.to_string(),
        message_id: updated_msg.id.clone(),
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        variant_index: variant_idx,
        variants_total,
        simulated: false,
        story: None,
        message: Some(updated_msg),
    })
}

pub async fn extract_lorebook_event_from_message_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    message_id: &str,
    use_simulation: Option<bool>,
) -> Result<LorebookEntry, String> {
    if use_simulation == Some(true) {
        let entry =
            simulator::extract_simulated_lorebook_from_message(&db, story_id, message_id)?;
        events.emit_story_updated(story_id, "lorebook_updated");
        return Ok(entry);
    }

    let story = db.get_story(story_id)?;
    let target_msg = story
        .messages
        .iter()
        .find(|m| m.id == message_id)
        .cloned()
        .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

    let visible_text = prompt_builder::extract_visible_message_for_lore(&target_msg)?;

    if !db.get_director_enabled().unwrap_or(false) || !orchestrator.is_director_ready() {
        return Err(
            "DIRECTOR_NOT_READY: Per far aggiungere un evento al Lorebook dall'AI Regista attiva e avvia la Regista in RAM dal Pannello Regia (oppure attiva la Prova simulata)."
                .to_string(),
        );
    }

    let scenario = match story.scenario_id.as_deref() {
        Some(sid) => db.list_scenarios()?.into_iter().find(|s| s.id == sid),
        None => None,
    };
    let msgs = prompt_builder::build_extract_lore_from_message_prompt(
        &story,
        &target_msg,
        &visible_text,
        scenario.as_ref(),
    );

    let mut start_ev = make_chat_event(story_id, "director_status");
    start_ev.status = Some("lore_extracting".to_string());
    events.emit_chat(start_ev);

    let extract_res = orchestrator
        .run_director_extract_lore_from_message(&msgs, &target_msg.speaker_name, &visible_text)
        .await;

    let mut ready_ev = make_chat_event(story_id, "director_status");
    ready_ev.status = Some("ready".to_string());
    events.emit_chat(ready_ev);

    let lore_input = extract_res?;
    let entry = db.create_lorebook_entry(story_id, lore_input)?;
    events.emit_story_updated(story_id, "lorebook_updated");
    Ok(entry)
}

/// Rigenera da zero la Memoria e lo Stato Fisico di Scena su richiesta manuale dell'utente
/// (funziona sia con l'AI Regista reale in RAM sia in modalità Prova simulata).
pub async fn regenerate_director_memory_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    use_simulation: Option<bool>,
) -> Result<StoryMemory, String> {
    if use_simulation == Some(true) {
        let mem = simulator::regenerate_simulated_director_memory(&db, story_id)?;
        let mut done_ev = make_chat_event(story_id, "director_status");
        done_ev.status = Some("ready".to_string());
        done_ev.memory_updated = Some(true);
        events.emit_chat(done_ev);
        events.emit_story_updated(story_id, "director_memory_updated");
        return Ok(mem);
    }

    let mut start_ev = make_chat_event(story_id, "director_status");
    start_ev.status = Some("updating".to_string());
    events.emit_chat(start_ev);

    let res = orchestrator.regenerate_director_memory_fresh(story_id).await;

    let mut ready_ev = make_chat_event(story_id, "director_status");
    ready_ev.status = Some("ready".to_string());
    ready_ev.memory_updated = Some(res.is_ok());
    events.emit_chat(ready_ev);

    let mem = res?;
    events.emit_story_updated(story_id, "director_memory_updated");
    Ok(mem)
}
