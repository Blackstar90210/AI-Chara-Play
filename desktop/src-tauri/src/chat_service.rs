use crate::commands::{ChatStartResult, ChatStreamEvent};
use crate::db::{Character, DatabaseManager, Message, Persona, Scenario, SendMessageInput, Story};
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
    }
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

#[derive(Clone)]
struct PromptBuildContext {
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
    ) -> prompt_builder::BuiltPrompt {
        prompt_builder::build_actor_prompt_with_analysis(
            &self.story,
            &self.speaker,
            &self.active_chars,
            &self.user_persona,
            &self.all_personas,
            self.scenario.as_ref(),
            ACTOR_CONTEXT_TOKENS,
            pre_turn_analysis,
        )
    }
}

fn build_prompt_for_story(
    db: &DatabaseManager,
    story: &Story,
    speaker: &Character,
    user_persona: &Persona,
    all_personas: &[Persona],
) -> Result<prompt_builder::BuiltPrompt, String> {
    let ctx = PromptBuildContext::from_db(
        db,
        story.clone(),
        speaker.clone(),
        user_persona.clone(),
        all_personas.to_vec(),
    )?;
    Ok(ctx.build_actor_prompt(None))
}

#[allow(clippy::too_many_arguments)]
async fn maybe_run_pre_turn_brief(
    events: &SharedEventHub,
    db: &DatabaseManager,
    orch: &DualAIOrchestrator,
    story_id: &str,
    prompt_ctx: &PromptBuildContext,
    cancel_flag: &AtomicBool,
) -> Option<prompt_builder::PreTurnAnalysis> {
    if cancel_flag.load(Ordering::SeqCst)
        || prompt_ctx.story.messages.is_empty()
        || !prompt_ctx.story.settings.pre_turn_director
        || !prompt_ctx.story.settings.director_enabled
        || !db.get_director_enabled().unwrap_or(false)
        || !orch.is_director_ready()
    {
        return None;
    }

    let mut check_ev = make_chat_event(story_id, "director_status");
    check_ev.status = Some("checking".to_string());
    events.emit_chat(check_ev);

    let pre_msgs = prompt_builder::build_pre_turn_director_prompt(
        &prompt_ctx.story,
        &prompt_ctx.speaker,
        &prompt_ctx.user_persona,
        prompt_builder::DEFAULT_PRE_TURN_RECENT_TURNS,
    );
    let last_user_visible = prompt_builder::last_visible_user_message(&prompt_ctx.story);
    let analysis = orch
        .run_pre_turn_director_brief(&pre_msgs, last_user_visible.as_deref(), cancel_flag)
        .await;

    let mut ready_ev = make_chat_event(story_id, "director_status");
    ready_ev.status = Some("ready".to_string());
    events.emit_chat(ready_ev);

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

    let full_text = match stream_res {
        Ok(txt) => prompt_builder::clean_actor_output(&txt, speaker_name),
        Err(err) => {
            let mut err_ev = make_chat_event(story_id, "error");
            err_ev.message_id = Some(msg_id.to_string());
            err_ev.code = Some("STREAM_ERROR".to_string());
            err_ev.message = Some(err);
            events.emit_chat(err_ev);
            String::new()
        }
    };

    let _ = db.update_message_variant_text(story_id, msg_id, variant_idx, &full_text);

    let elapsed = started.elapsed().as_secs_f64().max(0.05);
    let approx_tokens = (full_text.chars().count() / 4).max(1);
    let tok_per_sec = ((approx_tokens as f64 / elapsed) * 10.0).round() / 10.0;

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
    prompt_ctx: Option<PromptBuildContext>,
    prebuilt: Option<prompt_builder::BuiltPrompt>,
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
        events.emit_chat(start_ev);

        let built = if let Some(ctx) = prompt_ctx {
            let analysis =
                maybe_run_pre_turn_brief(&events, &db, &orch, &story_id, &ctx, &cancel_flag).await;
            ctx.build_actor_prompt(analysis.as_ref())
        } else {
            prebuilt.expect("prebuilt prompt required when prompt_ctx is None")
        };
        let activated_lore_ids = built.activated_lore_ids.clone();

        let _ = stream_actor_response_and_emit(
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

            let memory_updated = orch.run_director_memory_update(&story_id).await;
            let mut dir_done = make_chat_event(&story_id, "director_status");
            dir_done.status = Some("ready".to_string());
            dir_done.memory_updated = Some(memory_updated);
            dir_done.activated_lore_ids = Some(activated_lore_ids);
            events.emit_chat(dir_done);
            if memory_updated {
                events.emit_story_updated(&story_id, "director_memory_updated");
            }
        }
    });
}

pub fn validate_start_story_preconditions(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
    story_id: &str,
) -> Result<Story, String> {
    let story = db.get_story(story_id)?;
    if !story.messages.is_empty() {
        return Err(
            "La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."
                .to_string(),
        );
    }
    if orchestrator.is_generating(story_id) {
        return Err("È già in corso una risposta per questa storia.".to_string());
    }
    Ok(story)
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

pub fn prepare_real_start_story_with_ai(
    db: &DatabaseManager,
    orchestrator: &DualAIOrchestrator,
    story_id: &str,
    target_character_id: Option<&str>,
) -> Result<(Story, Character, Message, prompt_builder::BuiltPrompt), String> {
    let story = validate_start_story_preconditions(db, orchestrator, story_id)?;
    if !orchestrator.is_actor_ready() {
        return Err(
            "ACTOR_NOT_READY: Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI."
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

    let built = build_prompt_for_story(db, &story, &speaker, &user_persona, &all_personas)?;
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
    Ok((story_with_placeholder, speaker, ai_msg, built))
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

    let (story_with_placeholder, speaker, ai_msg, built) =
        prepare_real_start_story_with_ai(&db, &orchestrator, story_id, target_character_id)?;
    let gen_guard = orchestrator.begin_generation(story_id)?;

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
        None,
        Some(built),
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
    if !orchestrator.is_actor_ready() {
        return Err(
            "Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI."
                .to_string(),
        );
    }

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
        Some(prompt_ctx),
        None,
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
    if !orchestrator.is_actor_ready() {
        return Err(
            "Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI."
                .to_string(),
        );
    }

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
            &cancel_flag,
        )
        .await;
        let built = prompt_ctx.build_actor_prompt(analysis.as_ref());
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
