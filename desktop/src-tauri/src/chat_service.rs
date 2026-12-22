use crate::commands::{ChatStartResult, ChatStreamEvent};
use crate::db::{
    Character, DatabaseManager, LorebookEntry, Message, Persona, Scenario, SendMessageInput, Story,
    StoryMemory,
};
use crate::events_hub::SharedEventHub;
use crate::llama_orchestrator::{DualAIOrchestrator, GenerationGuard, ACTOR_CONTEXT_TOKENS};
use crate::prompt_builder;
use crate::simulator;
use crate::story_history::RewindResult;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
        interrupted: None,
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

/// Un turno dell'AI da scrivere: messaggio e versione di destinazione, più il testo già presente
/// quando si riprende una risposta rimasta a metà.
struct TurnJob {
    story_id: String,
    msg_id: String,
    speaker_id: String,
    speaker_name: String,
    variant_idx: usize,
    variants_total: usize,
    /// Versione a cui tornare se una riscrittura non produce testo.
    previous_variant: Option<usize>,
    is_regeneration: bool,
    /// Testo già scritto da proseguire (vuoto per un turno nuovo).
    prefix: String,
    /// Il Regista aggiorna la memoria solo se il messaggio è l'ultimo della storia.
    update_memory_after: bool,
    lore_event_mode: prompt_builder::LoreEventRequestMode,
    is_manual_lore_event_turn: bool,
    ctx: PromptBuildContext,
}

struct TurnText {
    text: String,
    interrupted: bool,
}

/// Unisce il testo già scritto alla sua continuazione, togliendo eventuali parole ripetute.
fn join_continuation(prefix: &str, next: &str) -> String {
    if prefix.is_empty() {
        return next.to_string();
    }
    let next = next.trim_start();
    if next.is_empty() {
        return prefix.to_string();
    }
    let overlap = next
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .take(240)
        .filter(|&end| end >= 6 && prefix.ends_with(&next[..end]))
        .last()
        .unwrap_or(0);
    let next = &next[overlap..];
    let glue = overlap > 0
        || prefix.ends_with(char::is_whitespace)
        || next.starts_with([',', '.', ';', ':', '!', '?', '…', '»', ')']);
    if glue {
        format!("{prefix}{next}")
    } else {
        format!("{prefix} {next}")
    }
}

/// Toglie l'ultima parola se è rimasta spezzata, così la ripresa riparte pulita.
fn trim_broken_word(text: &str) -> String {
    let text = text.trim_end();
    if text.ends_with(|c: char| c.is_alphanumeric() || c == '\'' || c == '’') {
        if let Some(pos) = text.rfind(char::is_whitespace) {
            return text[..pos].trim_end().to_string();
        }
    }
    text.to_string()
}

fn emit_token(events: &SharedEventHub, job: &TurnJob, delta: String) {
    let mut ev = make_chat_event(&job.story_id, "token");
    ev.message_id = Some(job.msg_id.clone());
    ev.delta = Some(delta);
    events.emit_chat(ev);
}

fn emit_text_reset(events: &SharedEventHub, job: &TurnJob, text: &str) {
    let mut ev = make_chat_event(&job.story_id, "token");
    ev.message_id = Some(job.msg_id.clone());
    ev.full_text = Some(text.to_string());
    events.emit_chat(ev);
}

fn emit_turn_error(events: &SharedEventHub, job: &TurnJob, code: &str, message: String) {
    let mut ev = make_chat_event(&job.story_id, "error");
    ev.message_id = Some(job.msg_id.clone());
    ev.code = Some(code.to_string());
    ev.message = Some(message);
    events.emit_chat(ev);
}

fn emit_director_status(events: &SharedEventHub, story_id: &str, status: &str) {
    let mut ev = make_chat_event(story_id, "director_status");
    ev.status = Some(status.to_string());
    events.emit_chat(ev);
}

/// Una singola richiesta all'Attore. Restituisce sempre il testo arrivato fin lì, anche in caso di
/// errore, e lo salva ogni secondo e mezzo mentre viene scritto.
async fn stream_once(
    events: &SharedEventHub,
    db: &DatabaseManager,
    orch: &DualAIOrchestrator,
    job: &TurnJob,
    cancel_flag: &AtomicBool,
    built: &prompt_builder::BuiltPrompt,
) -> (String, Option<String>) {
    let mut prefix_filter = prompt_builder::SpeakerPrefixStreamFilter::new(&job.speaker_name);
    let mut raw = String::new();
    let mut last_save = Instant::now();
    let mut first = true;
    let result = orch
        .stream_actor_completion_with_flag(built, cancel_flag, |delta| {
            raw.push_str(delta);
            if let Some(mut clean_delta) = prefix_filter.push(delta) {
                if first && !job.prefix.is_empty() {
                    clean_delta = join_continuation(&job.prefix, &clean_delta)
                        .strip_prefix(job.prefix.as_str())
                        .unwrap_or("")
                        .to_string();
                }
                first = false;
                emit_token(events, job, clean_delta);
            }
            if last_save.elapsed() >= Duration::from_millis(1500) {
                last_save = Instant::now();
                let so_far = prompt_builder::clean_actor_output(&raw, &job.speaker_name);
                if !so_far.trim().is_empty() {
                    let _ = db.save_variant_progress(
                        &job.story_id,
                        &job.msg_id,
                        job.variant_idx,
                        &join_continuation(&job.prefix, &so_far),
                        true,
                    );
                }
            }
        })
        .await;
    if let Some(trailing) = prefix_filter.finish() {
        emit_token(events, job, trailing);
    }
    (
        prompt_builder::clean_actor_output(&raw, &job.speaker_name),
        result.err(),
    )
}

async fn stream_turn(
    events: &SharedEventHub,
    db: &DatabaseManager,
    orch: &DualAIOrchestrator,
    job: &TurnJob,
    cancel_flag: &AtomicBool,
    built: &prompt_builder::BuiltPrompt,
) -> TurnText {
    let started = Instant::now();
    let cancelled = || cancel_flag.load(Ordering::SeqCst);
    let (mut text, mut error) = stream_once(events, db, orch, job, cancel_flag, built).await;

    // Rete di sicurezza per risposte vuote (es. modello che esaurisce il budget sul ragionamento
    // interno): 1 nuovo tentativo trasparente prima di mostrare un errore chiaro.
    if !cancelled() && error.is_none() && text.trim().is_empty() {
        emit_director_status(events, &job.story_id, "empty_retry");
        emit_text_reset(events, job, &job.prefix);
        let retry = prompt_builder::build_empty_response_retry_prompt(built, &job.speaker_name);
        (text, error) = stream_once(events, db, orch, job, cancel_flag, &retry).await;
        if !cancelled() && error.is_none() && text.trim().is_empty() {
            emit_turn_error(
                events,
                job,
                "EMPTY_RESPONSE",
                "L'Attore non ha scritto niente. Riprova; se succede ancora, aggiorna il motore in Quinte.".to_string(),
            );
        }
    }

    let mut first_kept = false;
    // Scudo Lingua Italiana: 1 solo nuovo tentativo se la risposta è scivolata in inglese.
    if !cancelled() && error.is_none() && prompt_builder::detect_english_drift(&text) {
        let words = prompt_builder::find_intrusive_english_words(&text);
        emit_director_status(events, &job.story_id, "language_retry");
        emit_text_reset(events, job, &job.prefix);
        let retry =
            prompt_builder::build_italian_retry_prompt_with_words(built, &job.speaker_name, &words);
        let (better, retry_error) = stream_once(events, db, orch, job, cancel_flag, &retry).await;
        // Se il secondo tentativo non arriva in fondo, resta il primo, che è completo.
        first_kept = cancelled();
        if retry_error.is_none() && !cancelled() && !better.trim().is_empty() {
            text = better;
        }
    }

    let has_new_text = !text.trim().is_empty();
    let interrupted = (has_new_text || !job.prefix.is_empty())
        && ((cancelled() && !first_kept) || error.is_some() || !has_new_text);
    if let Some(err) = error {
        emit_turn_error(events, job, "STREAM_ERROR", err);
    }
    let full = join_continuation(&job.prefix, &text);
    if !full.trim().is_empty() {
        if let Err(err) =
            db.save_variant_progress(&job.story_id, &job.msg_id, job.variant_idx, &full, interrupted)
        {
            emit_turn_error(
                events,
                job,
                "SAVE_ERROR",
                format!("La risposta è sullo schermo ma il programma non è riuscito a salvarla: copiala prima di chiudere. {err}"),
            );
        }
    }

    let elapsed = started.elapsed().as_secs_f64().max(0.05);
    let tokens = if has_new_text { (text.chars().count() / 4).max(1) } else { 0 };
    emit_turn_done(
        events,
        job,
        &full,
        interrupted,
        tokens,
        ((tokens as f64 / elapsed) * 10.0).round() / 10.0,
    );
    TurnText { text: full, interrupted }
}

fn emit_turn_done(
    events: &SharedEventHub,
    job: &TurnJob,
    text: &str,
    interrupted: bool,
    tokens: usize,
    tokens_per_sec: f64,
) {
    let mut ev = make_chat_event(&job.story_id, "message_done");
    ev.message_id = Some(job.msg_id.clone());
    ev.full_text = Some(text.to_string());
    ev.variant_index = Some(job.variant_idx);
    ev.tokens_generated = Some(tokens);
    ev.tokens_per_sec = Some(tokens_per_sec);
    ev.is_regeneration = Some(job.is_regeneration);
    ev.interrupted = Some(interrupted);
    events.emit_chat(ev);
}

/// Un turno senza testo non resta mai nell'archivio.
fn discard_empty_turn(db: &DatabaseManager, job: &TurnJob) {
    let _ = match job.previous_variant {
        Some(previous) => {
            db.discard_empty_regeneration(&job.story_id, &job.msg_id, job.variant_idx, previous)
        }
        None => db
            .delete_empty_message_if_present(&job.story_id, &job.msg_id)
            .map(|_| ()),
    };
}

fn spawn_turn(
    events: Arc<SharedEventHub>,
    db: Arc<DatabaseManager>,
    orch: Arc<DualAIOrchestrator>,
    gen_guard: GenerationGuard,
    job: TurnJob,
) {
    let mut start_ev = make_chat_event(&job.story_id, "message_start");
    start_ev.message_id = Some(job.msg_id.clone());
    start_ev.speaker_id = Some(job.speaker_id.clone());
    start_ev.speaker_name = Some(job.speaker_name.clone());
    start_ev.variant_index = Some(job.variant_idx);
    start_ev.variants_total = Some(job.variants_total);
    start_ev.is_regeneration = Some(job.is_regeneration);

    spawn_bg(async move {
        let cancel_flag = gen_guard.cancel_flag();
        let story_id = job.story_id.clone();
        let done_reason = if job.is_regeneration {
            "variant_regenerated"
        } else {
            "message_done"
        };
        events.emit_chat(start_ev);

        let analysis = if job.prefix.is_empty() {
            maybe_run_pre_turn_brief(
                &events,
                &db,
                &orch,
                &story_id,
                &job.ctx,
                job.lore_event_mode,
                &cancel_flag,
            )
            .await
        } else {
            emit_text_reset(&events, &job, &job.prefix);
            None
        };
        if cancel_flag.load(Ordering::SeqCst) && job.prefix.is_empty() {
            // Annullato prima che l'Attore iniziasse a scrivere.
            discard_empty_turn(&db, &job);
            emit_turn_done(&events, &job, "", false, 0, 0.0);
            drop(gen_guard);
            events.emit_story_updated(&story_id, done_reason);
            return;
        }
        if let Some(event) = analysis.as_ref().and_then(|a| a.lore_event.as_ref()) {
            let _ = db.set_message_event_title(
                &job.msg_id,
                &sanitize_ui_single_line(&event.lore_title, 100),
            );
        }

        let mut built = job
            .ctx
            .build_actor_prompt(analysis.as_ref(), job.is_manual_lore_event_turn);
        if !job.prefix.is_empty() {
            built = prompt_builder::build_continuation_prompt(&built, &job.speaker_name);
        }
        let activated_lore_ids = built.activated_lore_ids.clone();
        let turn = stream_turn(&events, &db, &orch, &job, &cancel_flag, &built).await;
        let is_empty = turn.text.trim().is_empty();
        if is_empty {
            discard_empty_turn(&db, &job);
        }
        // Rilascia il lock di generazione prima del post-turno asincrono del Regista
        drop(gen_guard);
        events.emit_story_updated(&story_id, done_reason);

        if is_empty || turn.interrupted || !job.update_memory_after {
            return;
        }
        if db.get_director_enabled().unwrap_or(false)
            && job.ctx.story.settings.director_enabled
            && orch.is_director_ready()
        {
            emit_director_status(&events, &story_id, "updating");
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

/// Aggiunge il messaggio AI vuoto da riempire e avvia la scrittura.
#[allow(clippy::too_many_arguments)]
fn start_new_turn(
    events: Arc<SharedEventHub>,
    db: Arc<DatabaseManager>,
    orch: Arc<DualAIOrchestrator>,
    gen_guard: GenerationGuard,
    speaker: Character,
    ctx: PromptBuildContext,
    lore_event_mode: prompt_builder::LoreEventRequestMode,
    is_manual_lore_event_turn: bool,
    reason: &str,
) -> Result<ChatStartResult, String> {
    let story_id = ctx.story.id.clone();
    let ai_msg = db.append_message(
        &story_id,
        "assistant",
        &speaker.id,
        &speaker.name,
        &speaker.avatar_initials,
        &speaker.avatar_accent,
        "",
    )?;
    let story = db.get_story(&story_id)?;
    events.emit_story_updated(&story_id, reason);
    spawn_turn(
        events,
        db,
        orch,
        gen_guard,
        TurnJob {
            story_id: story_id.clone(),
            msg_id: ai_msg.id.clone(),
            speaker_id: speaker.id.clone(),
            speaker_name: speaker.name.clone(),
            variant_idx: 0,
            variants_total: 1,
            previous_variant: None,
            is_regeneration: false,
            prefix: String::new(),
            update_memory_after: true,
            lore_event_mode,
            is_manual_lore_event_turn,
            ctx,
        },
    );
    Ok(ChatStartResult {
        story_id,
        message_id: ai_msg.id.clone(),
        speaker_id: speaker.id,
        speaker_name: speaker.name,
        variant_index: 0,
        variants_total: 1,
        simulated: false,
        story: Some(story),
        message: Some(ai_msg),
    })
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

/// Personaggio dell'utente per una storia, con ripiego sul primo disponibile.
fn story_user_persona(db: &DatabaseManager, story: &Story) -> Result<(Persona, Vec<Persona>), String> {
    let all = db.list_personas()?;
    let persona = all
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .or_else(|| all.first())
        .cloned()
        .ok_or_else(|| "Personaggio utente della storia non trovato.".to_string())?;
    Ok((persona, all))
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
            "DUAL_AI_NOT_READY: Attore e Regista non sono pronti. Alza il sipario, oppure usa «Prova senza AI»."
                .to_string(),
        ),
        (false, true) => Err(
            "ACTOR_NOT_READY: L'Attore non è pronto. Alza il sipario, oppure usa «Prova senza AI»."
                .to_string(),
        ),
        (true, false) => Err(
            "DIRECTOR_NOT_READY: Il Regista non è pronto. Alza il sipario, oppure usa «Prova senza AI»."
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
    let story = validate_story_is_empty(&db, story_id)?;
    let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
    let (persona, all_personas) = story_user_persona(&db, &story)?;
    let ctx = PromptBuildContext::from_db(&db, story, speaker.clone(), persona, all_personas)?;
    start_new_turn(
        events,
        db,
        orchestrator,
        gen_guard,
        speaker,
        ctx,
        prompt_builder::LoreEventRequestMode::None,
        false,
        "ai_first_move_started",
    )
}

/// Riprende da dove la storia si è fermata: completa una risposta rimasta a metà, oppure scrive
/// quella che non è mai arrivata dopo l'ultimo messaggio dell'utente.
pub fn continue_story_shared(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    story_id: &str,
    target_character_id: Option<&str>,
    use_simulation: Option<bool>,
) -> Result<ChatStartResult, String> {
    let simulated = use_simulation == Some(true);
    if !simulated {
        ensure_dual_ai_ready(&db, &orchestrator)?;
    }
    let gen_guard = orchestrator.begin_generation(story_id)?;
    let mut story = db.get_story(story_id)?;
    let last = story
        .messages
        .last()
        .cloned()
        .ok_or_else(|| "La storia non è ancora iniziata.".to_string())?;

    if simulated {
        let msg = simulator::continue_simulated_story(&db, story_id, target_character_id)?;
        emit_simulated_chat_sequence(story_id, &msg, false, |ev| events.emit_chat(ev));
        drop(gen_guard);
        events.emit_story_updated(story_id, "message_done");
        return Ok(ChatStartResult {
            story_id: story_id.to_string(),
            message_id: msg.id.clone(),
            speaker_id: msg.speaker_id.clone(),
            speaker_name: msg.speaker_name.clone(),
            variant_index: msg.active_variant,
            variants_total: msg.variants.len(),
            simulated: true,
            story: Some(db.get_story(story_id)?),
            message: Some(msg),
        });
    }

    let (persona, all_personas) = story_user_persona(&db, &story)?;
    if last.role == "user" {
        let persona = all_personas
            .iter()
            .find(|p| p.id == last.speaker_id)
            .cloned()
            .unwrap_or(persona);
        let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
        let ctx = PromptBuildContext::from_db(&db, story, speaker.clone(), persona, all_personas)?;
        return start_new_turn(
            events,
            db,
            orchestrator,
            gen_guard,
            speaker,
            ctx,
            prompt_builder::LoreEventRequestMode::None,
            false,
            "reply_retry_started",
        );
    }

    if !last.interrupted {
        return Err("L'ultima risposta è già completa: tocca a te.".to_string());
    }
    let prefix = trim_broken_word(&last.variants[last.active_variant]);
    if let Some(m) = story.messages.last_mut() {
        m.variants[last.active_variant] = prefix.clone();
    }
    let speaker = db
        .list_characters()?
        .into_iter()
        .find(|c| c.id == last.speaker_id)
        .map_or_else(|| db.pick_speaker_for_story(story_id, None), Ok)?;
    let ctx = PromptBuildContext::from_db(&db, story, speaker, persona, all_personas)?;
    let result = ChatStartResult {
        story_id: story_id.to_string(),
        message_id: last.id.clone(),
        speaker_id: last.speaker_id.clone(),
        speaker_name: last.speaker_name.clone(),
        variant_index: last.active_variant,
        variants_total: last.variants.len(),
        simulated: false,
        story: None,
        message: Some(last.clone()),
    };
    spawn_turn(
        events,
        db,
        orchestrator,
        gen_guard,
        TurnJob {
            story_id: story_id.to_string(),
            msg_id: last.id.clone(),
            speaker_id: last.speaker_id.clone(),
            speaker_name: last.speaker_name.clone(),
            variant_idx: last.active_variant,
            variants_total: last.variants.len(),
            previous_variant: None,
            is_regeneration: false,
            prefix,
            update_memory_after: true,
            lore_event_mode: prompt_builder::LoreEventRequestMode::None,
            is_manual_lore_event_turn: false,
            ctx,
        },
    );
    Ok(result)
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

    let ctx = PromptBuildContext::from_db(
        &db,
        db.get_story(story_id)?,
        speaker.clone(),
        user_persona,
        all_personas,
    )?;
    start_new_turn(
        events,
        db,
        orchestrator,
        gen_guard,
        speaker,
        ctx,
        prompt_builder::LoreEventRequestMode::Auto,
        false,
        "user_message_added",
    )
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
        let event_title = sanitize_ui_single_line(&lore_ev.lore_title, 100);
        db.set_message_event_title(&ai_msg.id, &event_title)?;
        let updated_story = db.get_story(story_id)?;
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
            "Per un colpo di scena serve almeno un ricordo acceso nel taccuino."
                .to_string(),
        );
    }

    let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
    let (persona, all_personas) = story_user_persona(&db, &story)?;
    let ctx = PromptBuildContext::from_db(&db, story, speaker.clone(), persona, all_personas)?;
    start_new_turn(
        events,
        db,
        orchestrator,
        gen_guard,
        speaker,
        ctx,
        prompt_builder::LoreEventRequestMode::Forced,
        true,
        "lore_event_started",
    )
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

    ensure_dual_ai_ready(&db, &orchestrator)?;
    let gen_guard = orchestrator.begin_generation(story_id)?;

    let mut story = db.get_story(story_id)?;
    let msg_idx = story
        .messages
        .iter()
        .position(|m| m.id == message_id && m.role == "assistant")
        .ok_or_else(|| "Messaggio AI da rigenerare non trovato.".to_string())?;
    let target = story.messages[msg_idx].clone();
    let is_last = msg_idx + 1 == story.messages.len();
    let follows_ai = msg_idx > 0 && story.messages[msg_idx - 1].role == "assistant";
    let is_event = !target.event_title.is_empty() || follows_ai;
    let speaker = db
        .list_characters()?
        .into_iter()
        .find(|c| c.id == target.speaker_id)
        .map_or_else(|| db.pick_speaker_for_story(story_id, None), Ok)?;
    let (persona, all_personas) = story_user_persona(&db, &story)?;

    // L'Attore deve vedere la storia com'era in quel punto: niente messaggi, ricordi o memoria
    // nati dal turno che si sta riscrivendo o da quelli successivi.
    let later: Vec<String> = story.messages[msg_idx..].iter().map(|m| m.id.clone()).collect();
    story.messages.truncate(msg_idx);
    story
        .lorebook
        .retain(|e| e.origin_message_id.as_ref().map_or(true, |id| !later.contains(id)));
    if !story.memory.locked_by_user {
        match db.memory_before_message(message_id)? {
            Some(before) => story.memory = before,
            // Storie nate prima della cronologia sicura: al 1° messaggio si riparte dallo Scenario.
            None if msg_idx == 0 => {
                story.memory.summary.clear();
                story.memory.director_notes.clear();
            }
            None => {}
        }
    }
    let lore_event_mode = if is_event && prompt_builder::story_has_usable_lorebook(&story) {
        prompt_builder::LoreEventRequestMode::Forced
    } else {
        prompt_builder::LoreEventRequestMode::None
    };
    let ctx = PromptBuildContext::from_db(&db, story, speaker.clone(), persona, all_personas)?;

    let (updated_msg, previous) = db.begin_message_regeneration(story_id, message_id)?;
    let result = ChatStartResult {
        story_id: story_id.to_string(),
        message_id: updated_msg.id.clone(),
        speaker_id: speaker.id.clone(),
        speaker_name: speaker.name.clone(),
        variant_index: updated_msg.active_variant,
        variants_total: updated_msg.variants.len(),
        simulated: false,
        story: None,
        message: Some(updated_msg.clone()),
    };
    spawn_turn(
        events,
        db,
        orchestrator,
        gen_guard,
        TurnJob {
            story_id: story_id.to_string(),
            msg_id: updated_msg.id,
            speaker_id: speaker.id,
            speaker_name: speaker.name,
            variant_idx: updated_msg.active_variant,
            variants_total: updated_msg.variants.len(),
            previous_variant: Some(previous),
            is_regeneration: true,
            prefix: String::new(),
            update_memory_after: is_last,
            lore_event_mode,
            is_manual_lore_event_turn: is_event,
            ctx,
        },
    );
    Ok(result)
}

/// Torna a un punto della storia; memoria e ricordi tornano insieme ai messaggi.
pub fn rewind_story_shared(
    db: &DatabaseManager,
    orchestrator: &Arc<DualAIOrchestrator>,
    events: &SharedEventHub,
    story_id: &str,
    to_message_id: &str,
) -> Result<RewindResult, String> {
    let _reserved = orchestrator.reserve_story(story_id)?;
    let result = db.rewind_story_full(story_id, to_message_id)?;
    orchestrator.reset_lore_event_after_rewind(
        story_id,
        prompt_builder::count_assistant_messages(&result.story),
    );
    events.emit_story_updated(story_id, "story_rewound");
    Ok(result)
}

pub fn undo_rewind_shared(
    db: &DatabaseManager,
    orchestrator: &Arc<DualAIOrchestrator>,
    events: &SharedEventHub,
    story_id: &str,
) -> Result<Story, String> {
    let _reserved = orchestrator.reserve_story(story_id)?;
    let story = db.undo_rewind(story_id)?;
    events.emit_story_updated(story_id, "rewind_undone");
    Ok(story)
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
            "DIRECTOR_NOT_READY: Per annotare un ricordo serve il Regista. Alza il sipario, oppure usa «Prova senza AI»."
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
    let entry = db.create_lore_from_message(story_id, lore_input, message_id)?;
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
