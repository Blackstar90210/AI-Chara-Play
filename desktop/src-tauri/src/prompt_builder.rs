use crate::db::{Character, LorebookEntry, Message, Persona, Scenario, Story};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const DEFAULT_CONTEXT_BUDGET_TOKENS: usize = 8192;
pub const DEFAULT_DIRECTOR_RECENT_TURNS: usize = 8;
pub const DEFAULT_PRE_TURN_RECENT_TURNS: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct BuiltPrompt {
    pub messages: Vec<ChatMessage>,
    pub max_tokens: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub min_p: f32,
    pub repeat_penalty: f32,
    pub repeat_last_n: u32,
    pub presence_penalty: f32,
    pub frequency_penalty: f32,
    pub activated_lore_ids: Vec<String>,
    pub estimated_input_tokens: usize,
    pub stop_sequences: Vec<String>,
}

pub fn style_instruction(style: &str) -> &'static str {
    match style {
        "classico" => {
            "Stile letterario Classico / Ottocentesco: prosa elegante e scorrevole, \
             lessico curato e naturale, ritmo posato, attenzione alle atmosfere e alle sfumature psicologiche."
        }
        "noir" => {
            "Stile letterario Noir: frasi asciutte e incisive, dialoghi taglienti, realismo disincantato, \
             sospetto costante e atmosfera notturna."
        }
        "fantasy_epico" => {
            "Stile letterario Fantasy Epico: tono solenne ma leggibile, senso della storia e del mondo, \
             immagini evocative e dialoghi dignitosi."
        }
        "intimista" => {
            "Stile letterario Intimista: focus ravvicinato su sguardi, silenzi, esitazioni, respiro e \
             risonanza emotiva autentica tra i personaggi."
        }
        "contemporaneo" => {
            "Stile letterario Contemporaneo: italiano vivo, moderno e diretto, dialoghi spontanei \
             e azioni essenziali senza arcaismi."
        }
        _ => {
            "Stile letterario Gotico: luci fioche, ombre, tensione sottile, dettagli sensoriali \
             evocativi e senso di mistero senza cadere nel melodramma artificiale."
        }
    }
}

pub fn length_preset(response_length: &str) -> (&'static str, u32) {
    match response_length {
        "short" => (
            "Scrivi una risposta breve e scattante (1–2 paragrafi concisi).",
            220,
        ),
        "long" => (
            "Scrivi una risposta estesa e letteraria (4–6 paragrafi ricchi di dettagli e dialogo).",
            780,
        ),
        _ => (
            "Scrivi una risposta equilibrata (2–4 paragrafi curati, alternando azioni e dialogo).",
            460,
        ),
    }
}

/// Restituisce `(temperature, top_p, min_p, repeat_penalty)` calibrati per prosa italiana e coerenza logica locale.
pub fn creativity_preset(creativity: &str) -> (f32, f32, f32, f32) {
    match creativity {
        "precise" => (0.58, 0.88, 0.08, 1.06),
        "vivid" => (0.88, 0.95, 0.05, 1.05),
        _ => (0.74, 0.92, 0.06, 1.06),
    }
}

/// Restituisce `(repeat_last_n, presence_penalty, frequency_penalty)` per evitare ripetizioni di cliché
/// tra un turno e il successivo senza irrigidire la prosa letteraria italiana.
pub fn repetition_preset(creativity: &str) -> (u32, f32, f32) {
    match creativity {
        "precise" => (512, 0.20, 0.10),
        "vivid" => (512, 0.28, 0.16),
        _ => (512, 0.22, 0.12),
    }
}

/// Rimuove i blocchi di pensiero interiore privato `((...))` dai messaggi utente
/// prima di inviarli all'AI Attore, all'AI Regista o alla scansione del Lorebook.
/// Scanner lineare O(N): gestisce parentesi tonde singole interne (incluso `)))` a chiusura),
/// eventuali doppie parentesi annidate `((...((...))...))`, e preserva intatte le `((` mai chiuse.
pub fn strip_private_thoughts(text: &str) -> String {
    if !text.contains("((") {
        return text.trim().to_string();
    }

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;

    while i < len {
        if i + 1 < len && bytes[i] == b'(' && bytes[i + 1] == b'(' {
            // Cerca la chiusura `))` corrispondente tracciando profondità `((`/`))` e parentesi singole `(`/`)`.
            let mut j = i + 2;
            let mut thought_depth: usize = 1;
            let mut single_paren_depth: usize = 0;
            let mut closed_end: Option<usize> = None;

            while j < len {
                if j + 1 < len && bytes[j] == b'(' && bytes[j + 1] == b'(' {
                    thought_depth += 1;
                    j += 2;
                } else if bytes[j] == b'(' {
                    single_paren_depth += 1;
                    j += 1;
                } else if bytes[j] == b')' {
                    if single_paren_depth > 0 {
                        // Chiude prima la parentesi singola interna (gestisce correttamente `((testo (inciso)))`).
                        single_paren_depth -= 1;
                        j += 1;
                    } else if j + 1 < len && bytes[j + 1] == b')' {
                        thought_depth -= 1;
                        j += 2;
                        if thought_depth == 0 {
                            closed_end = Some(j);
                            break;
                        }
                    } else {
                        j += 1;
                    }
                } else {
                    j += 1;
                }
            }

            if let Some(end_pos) = closed_end {
                let after_close = &text[end_pos..];
                // Se dopo il blocco privato c'è punteggiatura (es. `«Ciao» ((pensiero)).`), rimuovi spazio prima del blocco.
                let next_is_punct = after_close
                    .chars()
                    .next()
                    .map(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '»' | ')'))
                    .unwrap_or(false);
                if next_is_punct {
                    while out.ends_with(' ') || out.ends_with('\t') {
                        out.pop();
                    }
                } else {
                    let prev_needs_space = out
                        .chars()
                        .last()
                        .map(|c| !c.is_whitespace())
                        .unwrap_or(false);
                    let next_needs_space = after_close
                        .chars()
                        .next()
                        .map(|c| !c.is_whitespace())
                        .unwrap_or(false);
                    if prev_needs_space && next_needs_space {
                        out.push(' ');
                    }
                }
                i = end_pos;
                continue;
            } else {
                // `((` non chiusa: preserva il resto intatto senza troncare dialoghi o azioni.
                out.push_str(&text[i..]);
                break;
            }
        }

        // Avanza di almeno un carattere UTF-8 valido fino alla prossima `((`.
        let ch_len = text[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        let next_open = text[i + ch_len..]
            .find("((")
            .map(|rel| i + ch_len + rel)
            .unwrap_or(len);
        out.push_str(&text[i..next_open]);
        i = next_open;
    }

    // Normalizza spazi doppi per riga preservando i paragrafi.
    let mut normalized_lines: Vec<String> = Vec::new();
    let mut consecutive_empty = 0usize;
    for raw_line in out.lines() {
        let collapsed = raw_line.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            if !normalized_lines.is_empty() && consecutive_empty == 0 {
                normalized_lines.push(String::new());
            }
            consecutive_empty += 1;
        } else {
            consecutive_empty = 0;
            normalized_lines.push(collapsed);
        }
    }
    while normalized_lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        normalized_lines.pop();
    }
    normalized_lines.join("\n")
}

/// Stima conservativa dei token per testo italiano (~3.6 caratteri/token).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let chars = text.chars().count();
    ((chars as f64 / 3.6) as usize + 1).max(1)
}

/// Seleziona le voci Lorebook abilitate (sempre attive o attivate da parole chiave negli ultimi N messaggi).
/// I pensieri privati `((...))` dell'utente vengono filtrati prima della scansione per evitare spoiler al personaggio AI.
pub fn select_active_lore(
    lorebook: &[LorebookEntry],
    recent_messages: &[Message],
    scan_last_n: usize,
) -> Vec<LorebookEntry> {
    let start = recent_messages.len().saturating_sub(scan_last_n);
    let recent_text = recent_messages[start..]
        .iter()
        .map(|m| {
            let raw = m
                .variants
                .get(m.active_variant)
                .map(String::as_str)
                .unwrap_or("");
            if m.role == "user" {
                strip_private_thoughts(raw)
            } else {
                raw.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    let mut selected = Vec::new();
    for entry in lorebook {
        if !entry.enabled {
            continue;
        }
        if entry.always_active {
            selected.push(entry.clone());
            continue;
        }
        let triggered = entry.keywords.iter().any(|k| {
            let trimmed = k.trim();
            !trimmed.is_empty() && recent_text.contains(&trimmed.to_lowercase())
        });
        if triggered {
            selected.push(entry.clone());
        }
    }
    selected
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

fn collect_ai_names_lower(active_characters: &[Character]) -> BTreeSet<String> {
    let mut ai_names_lower = BTreeSet::new();
    for ch in active_characters {
        let trimmed = ch.name.trim();
        if trimmed.is_empty() {
            continue;
        }
        ai_names_lower.insert(trimmed.to_lowercase());
        if let Some(first) = trimmed.split_whitespace().next() {
            if !first.is_empty() {
                ai_names_lower.insert(first.to_lowercase());
            }
        }
    }
    ai_names_lower
}

/// Genera gli stop token OpenAI/`llama-server` (deduplicati, max 16) per impedire all'AI di generare il turno utente.
pub fn build_user_stop_sequences(
    all_user_personas: &[Persona],
    active_characters: &[Character],
    user_persona: &Persona,
) -> Vec<String> {
    const MAX_STOP_SEQUENCES: usize = 16;

    let ai_names_lower = collect_ai_names_lower(active_characters);
    let mut stops: Vec<String> = Vec::with_capacity(MAX_STOP_SEQUENCES);

    fn push_unique(stops: &mut Vec<String>, candidate: String) {
        if stops.len() < MAX_STOP_SEQUENCES && !stops.contains(&candidate) {
            stops.push(candidate);
        }
    }

    for generic in ["\n[Utente]:", "\nUtente:", "\n[User]:", "\nUser:"] {
        push_unique(&mut stops, generic.to_string());
    }

    for persona in std::iter::once(user_persona).chain(all_user_personas.iter()) {
        let full = persona.name.trim();
        if full.is_empty() {
            continue;
        }
        if !ai_names_lower.contains(&full.to_lowercase()) {
            push_unique(&mut stops, format!("\n[{full}]:"));
            push_unique(&mut stops, format!("\n{full}:"));
        }
        if let Some(first) = full.split_whitespace().next() {
            if first.chars().count() >= 3 && !ai_names_lower.contains(&first.to_lowercase()) {
                push_unique(&mut stops, format!("\n[{first}]:"));
                push_unique(&mut stops, format!("\n{first}:"));
            }
        }
        if stops.len() >= MAX_STOP_SEQUENCES {
            break;
        }
    }

    stops
}

/// Compone il prompt deterministico per l'AI Attore rispettando paletti, stili, Lorebook e budget token.
pub fn build_actor_prompt(
    story: &Story,
    speaker: &Character,
    active_characters: &[Character],
    user_persona: &Persona,
    all_user_personas: &[Persona],
    scenario: Option<&Scenario>,
    context_budget_tokens: usize,
) -> BuiltPrompt {
    build_actor_prompt_with_brief(
        story,
        speaker,
        active_characters,
        user_persona,
        all_user_personas,
        scenario,
        context_budget_tokens,
        None,
    )
}

/// Variante completa di `build_actor_prompt` che accetta un eventuale briefing lampo pre-turno dell'AI Regista.
#[allow(clippy::too_many_arguments)]
pub fn build_actor_prompt_with_brief(
    story: &Story,
    speaker: &Character,
    active_characters: &[Character],
    user_persona: &Persona,
    all_user_personas: &[Persona],
    scenario: Option<&Scenario>,
    context_budget_tokens: usize,
    pre_turn_brief: Option<&str>,
) -> BuiltPrompt {
    let settings = &story.settings;
    let (length_hint, max_tokens) = length_preset(&settings.response_length);
    let (temperature, top_p, min_p, repeat_penalty) = creativity_preset(&settings.creativity);
    let (repeat_last_n, presence_penalty, frequency_penalty) = repetition_preset(&settings.creativity);

    let speaker_name = if speaker.name.trim().is_empty() {
        "Personaggio"
    } else {
        speaker.name.trim()
    };
    let persona_name = if user_persona.name.trim().is_empty() {
        "Utente"
    } else {
        user_persona.name.trim()
    };
    let is_opening_turn = story.messages.iter().all(|m| {
        m.variants
            .get(m.active_variant)
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
    });

    // 1. Regole fondanti e lingua italiana
    let mut sections: Vec<String> = vec![
        "Sei l'AI Attore di una sessione di roleplay narrativo in lingua italiana.".to_string(),
        "Scrivi SEMPRE in italiano naturale, curato e grammaticalmente impeccabile.".to_string(),
        "Usa *corsivo tra asterischi* per azioni, gesti e descrizioni, e «virgolette caporali» per i dialoghi."
            .to_string(),
    ];

    // 2. Regola anti-impersonazione utente (include tutte le personas dell'utente e nomi propri distinti)
    let ai_names_lower = collect_ai_names_lower(active_characters);
    let mut protected_names = BTreeSet::new();
    let mut protected_short_names = BTreeSet::new();
    for persona in all_user_personas.iter().chain(std::iter::once(user_persona)) {
        let trimmed = persona.name.trim();
        if trimmed.is_empty() {
            continue;
        }
        protected_names.insert(trimmed.to_string());
        if let Some(first) = trimmed.split_whitespace().next() {
            if first.chars().count() >= 3
                && first != trimmed
                && !ai_names_lower.contains(&first.to_lowercase())
            {
                protected_short_names.insert(first.to_string());
            }
        }
    }
    if protected_names.is_empty() {
        protected_names.insert("Utente".to_string());
    }
    let names_joined = protected_names.into_iter().collect::<Vec<_>>().join(", ");
    let short_names_joined = protected_short_names
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let short_clause = if short_names_joined.is_empty() {
        String::new()
    } else {
        format!("; nomi brevi protetti: {short_names_joined}")
    };
    sections.push(format!(
        "REGOLA INVIOLABILE ANTI-IMPERSONAZIONE: I nomi protetti del personaggio dell'utente sono: \
         {names_joined}{short_clause} (oltre a «Utente» / «User»). \
         È ASSOLUTAMENTE VIETATO scrivere, inventare, anticipare o descrivere azioni, movimenti, \
         ingressi in scena, gesti, sguardi, espressioni, pensieri, decisioni o battute del personaggio \
         dell'utente, anche in forma implicita.\n\
         - VIETATO: \"{persona_name} apre la porta\", \"{persona_name} sorride\", \"{persona_name} entra nella stanza\", \"{persona_name}: ...\".\n\
         - VIETATO (impersonazione indiretta): attribuire a {persona_name} micro-movimenti, gesti, sguardi o segnali corporei che l'utente NON ha scritto esplicitamente nell'ultimo turno (es. non far «notare» a {speaker_name} un gesto o un movimento di {persona_name} mai descritto).\n\
         - OBBLIGATORIO: interpreta e fai agire/parlare SOLO {speaker_name} (e gli eventuali altri personaggi AI attivi), \
         fermandoti sempre PRIMA della reazione o della risposta di {persona_name}."
    ));

    // 2b. Regola anti-metagaming (Muro della Percezione)
    sections.push(format!(
        "REGOLA INVIOLABILE DI PERCEZIONE (ANTI-METAGAMING): {speaker_name} NON può leggere la mente di {persona_name}. \
         {speaker_name} può conoscere, intuire e reagire ESCLUSIVAMENTE a parole pronunciate ad alta voce, gesti, suoni e dettagli \
         fisicamente visibili dalla sua posizione attuale.\n\
         - VIETATO reagire a pensieri interiori, ricordi, timori non espressi, segreti o intenzioni nascoste di {persona_name}.\n\
         - VIETATO far comparire magicamente oggetti o dettagli che {persona_name} ha solo pensato o cercato di evitare.\n\
         - VIETATO vedere o udire ciò che accade in un'altra stanza o dietro una porta chiusa se non arriva un suono/voce esplicita."
    ));

    // 2c. Regola di continuità fisica, spaziale e causale (neutra rispetto al genere narrativo)
    sections.push(format!(
        "REGOLA DI COERENZA FISICA E CAUSALE: Mantieni rigorosa continuità con i turni precedenti e con lo Stato Fisico di Scena.\n\
         - Posizione e accessi: rispetta dove si trova {speaker_name} e se una porta o un passaggio è già aperto o chiuso (non ripetere come nuova un'azione già conclusa).\n\
         - Abbigliamento, oggetti e dettagli: mantieni coerenti capi, oggetti tenuti o riposti e scelte già compiute nei turni precedenti senza contraddizioni improvvise.\n\
         - Ordine logico delle azioni: completa sempre ogni azione preparatoria prima della sua conseguenza e rispetta causa ed effetto senza invertire i passaggi."
    ));

    // 3. Modalità Esplicita ON / OFF
    if settings.explicit_mode {
        sections.push(
            "MODALITÀ ESPLICITA: ATTIVA (adulti consenzienti). \
             Puoi narrare scene sensuali o sessualmente esplicite in modo diretto, realistico e letterariamente curato, \
             mantenendo sempre il consenso tra adulti, la coerenza psicologica dei personaggi e la qualità della prosa italiana."
                .to_string(),
        );
    } else {
        sections.push(
            "MODALITÀ ESPLICITA: DISATTIVA. \
             Mantieni un registro narrativo, drammatico o romantico senza descrizioni sessualmente esplicite."
                .to_string(),
        );
    }

    // 4. Stile Letterario, POV e lunghezza
    let custom_style = settings.custom_style_prompt.trim();
    if settings.literary_style == "personalizzato" && !custom_style.is_empty() {
        sections.push(format!("STILE LETTERARIO PERSONALIZZATO: {custom_style}"));
    } else {
        sections.push(style_instruction(&settings.literary_style).to_string());
    }

    let pov_hint = if settings.pov == "first_person" {
        format!(
            "Usa la prima persona singolare centrata ESCLUSIVAMENTE sul punto di vista di {speaker_name}, \
             mai su {persona_name} né sulle sue azioni o pensieri."
        )
    } else {
        format!(
            "Usa la terza persona narrativa in stile romanzo centrata ESCLUSIVAMENTE sul punto di vista di {speaker_name}, \
             mai sul personaggio dell'utente ({persona_name})."
        )
    };
    sections.push(format!(
        "{pov_hint} {length_hint} Varia sempre il lessico e le immagini rispetto agli ultimi turni: \
         evita di ripetere le stesse descrizioni di occhi, sguardi, atmosfera o frasi già usate di recente."
    ));

    // 5. Scheda del personaggio che risponde + eventuali altri personaggi in scena
    sections.push(format!(
        "PERSONAGGIO CHE INTERPRETI ORA:\n\
         - Nome: {speaker_name}\n\
         - Ruolo: {}\n\
         - Aspetto: {}\n\
         - Personalità: {}\n\
         - Modo di parlare: {}\n\
         - Confini e paletti: {}",
        speaker.subtitle,
        speaker.appearance,
        speaker.personality,
        speaker.speech_style,
        speaker.boundaries
    ));

    let others: Vec<&Character> = active_characters
        .iter()
        .filter(|c| c.id != speaker.id)
        .collect();
    if !others.is_empty() {
        let others_txt = others
            .iter()
            .map(|c| {
                format!(
                    "- {}: {} ({})",
                    c.name,
                    c.subtitle,
                    truncate_chars(&c.personality, 140)
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(format!(
            "ALTRI PERSONAGGI AI PRESENTI IN SCENA (puoi riferirti a loro o farli interagire brevemente se naturale):\n{others_txt}"
        ));
    }

    // 6. Scheda dell'interlocutore umano (solo nome passivo al turno 1; contesto visivo passivo dal turno 2)
    if is_opening_turn {
        sections.push(format!(
            "INTERLOCUTORE UMANO:\n\
             - Nome: {persona_name} (SOLO RIFERIMENTO PASSIVO — OFF-LIMITS: NON ha ancora agito né parlato in questa scena, NON descriverlo in azione)"
        ));
    } else {
        sections.push(format!(
            "INTERLOCUTORE UMANO (GESTITO SOLO DAL GIOCATORE UMANO — VIETATO MUOVERLO O FARLO PARLARE):\n\
             - Nome: {persona_name}\n\
             - Ruolo: {}\n\
             - Aspetto: {}\n\
             - Coerenza grammaticale: rispetta rigorosamente il genere grammaticale di {persona_name} e di {speaker_name} in tutti gli aggettivi, participi e pronomi italiani, senza mai cambiare genere a metà frase o tra un turno e l'altro.",
            user_persona.role_summary, user_persona.appearance
        ));
    }

    // 7. Scenario
    if let Some(scen) = scenario {
        sections.push(format!(
            "SCENARIO E ATMOSFERA:\n\
             - Luogo: {}\n\
             - Atmosfera: {}\n\
             - Premessa: {}",
            scen.setting, scen.atmosphere, scen.opening_premise
        ));
    }

    // 8. Memoria & Stato Fisico di Scena del Regista
    let summary_trimmed = story.memory.summary.trim();
    let notes_trimmed = story.memory.director_notes.trim();
    if !summary_trimmed.is_empty() || !notes_trimmed.is_empty() {
        let mut mem_lines = vec!["MEMORIA DELLA STORIA E STATO FISICO DI SCENA (VINCOLANTE):".to_string()];
        if !summary_trimmed.is_empty() {
            mem_lines.push(format!("- Eventi osservabili finora: {summary_trimmed}"));
        }
        if !notes_trimmed.is_empty() {
            mem_lines.push(format!(
                "- Stato fisico attuale & regia (luoghi, accessi, abbigliamento, azioni in corso): {notes_trimmed}"
            ));
        }
        sections.push(mem_lines.join("\n"));
    }

    // 9. Lorebook attivato
    let active_lore = select_active_lore(&story.lorebook, &story.messages, 6);
    if !active_lore.is_empty() {
        let lore_lines = active_lore
            .iter()
            .map(|e| format!("- {}: {}", e.title, e.content))
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(format!("DETTAGLI LOREBOOK ATTIVI:\n{lore_lines}"));
    }

    // 9b. Spunto iniziale opzionale quando l'utente cede la prima mossa all'AI
    let trimmed_opening = speaker.opening_message.trim();
    if is_opening_turn && !trimmed_opening.is_empty() {
        sections.push(format!(
            "SPUNTO INIZIALE DEL PERSONAGGIO (puoi usarlo o rielaborarlo nello stile impostato): {trimmed_opening}"
        ));
    }

    // 9b-bis. Eventuale briefing lampo pre-turno prodotto dall'AI Regista (Coerenza Massima)
    if let Some(brief) = pre_turn_brief.and_then(sanitize_pre_turn_brief) {
        sections.push(format!(
            "CONTROLLO REGIA PRE-TURNO (STATO ESATTO PRIMA DI RISPONDERE — RISPETTARE ALLA LETTERA):\n{brief}"
        ));
    }

    // 9c. Ancora finale a fine system_prompt (recency bias per modelli locali)
    let opening_anchor = if is_opening_turn {
        format!(
            "\nAPERTURA SCENA (PRIMA MOSSA AI): Descrivi SOLO l'ambiente intorno a {speaker_name} \
             e ciò che fa o dice {speaker_name}, lasciando al giocatore reale la prima mossa di {persona_name}."
        )
    } else {
        String::new()
    };
    sections.push(format!(
        "VINCOLO FINALE ANTI-IMPERSONAZIONE E COERENZA: Non usare prefissi come \"[Nome]:\", \"[{speaker_name}]:\", \
         \"[{persona_name}]:\" o \"[Utente]:\". Scrivi esclusivamente la parte di {speaker_name} e FERMATI \
         prima di qualunque azione, movimento, sguardo o battuta di {persona_name} ({names_joined}). \
         Non attribuire a {persona_name} gesti non scritti dall'utente, rispetta coerentemente il genere grammaticale in italiano, \
         reagisci SOLO a ciò che {speaker_name} vede o sente fisicamente ora (zero lettura del pensiero) \
         e rispetta posizione, accessi, abbigliamento e ordine logico delle azioni.{opening_anchor}"
    ));

    let system_prompt = sections.join("\n\n");
    let system_tokens = estimate_tokens(&system_prompt);

    // 10. Gestione budget token per la cronologia chat
    let reserved_for_reply = max_tokens as usize + 256;
    let available_for_history = context_budget_tokens
        .saturating_sub(system_tokens + reserved_for_reply)
        .max(600);

    let mut history_msgs: Vec<ChatMessage> = Vec::new();
    let mut used_tokens = 0usize;

    for msg in story.messages.iter().rev() {
        let raw_text = msg
            .variants
            .get(msg.active_variant)
            .map(String::as_str)
            .unwrap_or("");
        if raw_text.is_empty() {
            continue;
        }
        let formatted = if msg.role == "assistant" {
            let cleaned = clean_actor_output(raw_text, &msg.speaker_name);
            if cleaned.is_empty() {
                continue;
            }
            if active_characters.len() > 1 && !msg.speaker_name.trim().is_empty() {
                format!("[{}]: {cleaned}", msg.speaker_name.trim())
            } else {
                cleaned
            }
        } else {
            let visible_text = strip_private_thoughts(raw_text);
            let effective_text = if visible_text.is_empty() {
                "*resta in silenzio, senza dire o fare nulla di visibile.*".to_string()
            } else {
                visible_text
            };
            let speaker_prefix = if msg.speaker_name.trim().is_empty() {
                "[Utente]: ".to_string()
            } else {
                format!("[{}]: ", msg.speaker_name.trim())
            };
            format!("{speaker_prefix}{effective_text}")
        };
        let tok = estimate_tokens(&formatted) + 6;
        if used_tokens + tok > available_for_history && !history_msgs.is_empty() {
            break;
        }
        used_tokens += tok;
        let role = if msg.role == "user" {
            "user".to_string()
        } else {
            "assistant".to_string()
        };
        history_msgs.push(ChatMessage {
            role,
            content: formatted,
        });
    }

    history_msgs.reverse();

    let mut final_messages = Vec::with_capacity(1 + history_msgs.len().max(1));
    final_messages.push(ChatMessage {
        role: "system".to_string(),
        content: system_prompt,
    });
    if history_msgs.is_empty() {
        let synthetic_user = format!(
            "[Direttiva di avvio scena — NON è un'azione del personaggio]: L'utente ti cede la prima mossa. \
             Apri tu la scena interpretando SOLO {speaker_name} nell'ambientazione impostata, rispettando stile letterario, \
             modalità esplicita e paletti. È VIETATO muovere, far comparire in azione, far reagire o far parlare \
             {persona_name} ({names_joined}). Concludi il turno di {speaker_name} lasciando a {persona_name} la prima vera mossa."
        );
        used_tokens += estimate_tokens(&synthetic_user) + 6;
        final_messages.push(ChatMessage {
            role: "user".to_string(),
            content: synthetic_user,
        });
    } else {
        final_messages.extend(history_msgs);
    }

    let stop_sequences = build_user_stop_sequences(all_user_personas, active_characters, user_persona);

    BuiltPrompt {
        messages: final_messages,
        max_tokens,
        temperature,
        top_p,
        min_p,
        repeat_penalty,
        repeat_last_n,
        presence_penalty,
        frequency_penalty,
        activated_lore_ids: active_lore.into_iter().map(|e| e.id).collect(),
        estimated_input_tokens: system_tokens + used_tokens,
        stop_sequences,
    }
}

/// Ripulisce e limita in lunghezza il briefing lampo pre-turno prodotto dall'AI Regista.
pub fn sanitize_pre_turn_brief(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned_lines: Vec<&str> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .take(8)
        .collect();
    let joined = cleaned_lines.join("\n");
    let capped = truncate_chars(joined.trim(), 900);
    if capped.trim().is_empty() {
        None
    } else {
        Some(capped)
    }
}

/// Compone il prompt ultra-compatto per il Controllo Regia Pre-Turno (Coerenza Massima) su CPU/RAM.
/// Filtra rigorosamente i pensieri privati `((...))` dell'utente prima della lettura.
pub fn build_pre_turn_director_prompt(
    story: &Story,
    speaker: &Character,
    user_persona: &Persona,
    max_recent_turns: usize,
) -> Vec<ChatMessage> {
    let speaker_name = if speaker.name.trim().is_empty() {
        "Personaggio"
    } else {
        speaker.name.trim()
    };
    let persona_name = if user_persona.name.trim().is_empty() {
        "Utente"
    } else {
        user_persona.name.trim()
    };

    let start = story.messages.len().saturating_sub(max_recent_turns.max(1));
    let transcript = story.messages[start..]
        .iter()
        .map(|m| {
            let who = if m.speaker_name.trim().is_empty() {
                "Personaggio"
            } else {
                m.speaker_name.as_str()
            };
            let raw = m
                .variants
                .get(m.active_variant)
                .map(String::as_str)
                .unwrap_or("");
            let text = if m.role == "user" {
                let visible = strip_private_thoughts(raw);
                if visible.is_empty() {
                    "*resta in silenzio, senza azioni visibili.*".to_string()
                } else {
                    visible
                }
            } else {
                clean_actor_output(raw, who)
            };
            format!("- {who}: {text}")
        })
        .collect::<Vec<_>>()
        .join("\n");

    let prev_state = story.memory.director_notes.trim();
    let state_block = if prev_state.is_empty() {
        "(nessuno stato precedente registrato)".to_string()
    } else {
        prev_state.to_string()
    };

    let system_msg = "Sei il Supervisore di Continuità (AI Regista Pre-Turno) di un roleplay narrativo in italiano. \
        Prima che l'AI Attore scriva la risposta, produci una scheda telegrafica di SOLI 4 punti in italiano \
        (senza prosa, senza dialoghi, senza markdown/codice) basata ESCLUSIVAMENTE sui fatti fisicamente osservabili:\n\
        POSIZIONI: dove si trova esattamente ciascun personaggio ora e la distanza/accessi (porte aperte o chiuse).\n\
        STATO FISICO: abbigliamento indossato ora, oggetti ed elementi di scena attivi e azioni in corso o ancora da compiere.\n\
        GENERE GRAMMATICALE: genere grammaticale coerente in italiano per ogni personaggio.\n\
        VINCOLI TURNO: cosa NON fare in questo turno (non invertire causa-effetto, non inventare gesti dell'utente, non ripetere cliché/descrizioni usati nell'ultimo turno).\n\
        DIVIETO ASSOLUTO di inserire pensieri interiori o segreti non pronunciati ad alta voce."
        .to_string();

    let user_msg = format!(
        "Personaggio AI che sta per rispondere: {speaker_name} ({})\n\
         Interlocutore umano: {persona_name} (Ruolo: {}; Aspetto: {})\n\n\
         Stato fisico registrato in precedenza:\n{state_block}\n\n\
         Ultimi scambi osservabili:\n{transcript}\n\n\
         Scrivi ora SOLO le 4 righe schematiche (POSIZIONI / STATO FISICO / GENERE GRAMMATICALE / VINCOLI TURNO), massimo 450 caratteri totali.",
        speaker.subtitle, user_persona.role_summary, user_persona.appearance
    );

    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system_msg,
        },
        ChatMessage {
            role: "user".to_string(),
            content: user_msg,
        },
    ]
}

/// Compone il prompt leggero in italiano per l'AI Regista (CPU/RAM) in background.
/// Filtra i pensieri privati `((...))` dell'utente e istruisce il Regista a mantenere
/// separati fatti osservabili e stato fisico di scena (luoghi, porte, abbigliamento, azioni in corso).
pub fn build_director_prompt(story: &Story, max_recent_turns: usize) -> Vec<ChatMessage> {
    let start = story.messages.len().saturating_sub(max_recent_turns);
    let transcript = story.messages[start..]
        .iter()
        .map(|m| {
            let speaker = if m.speaker_name.trim().is_empty() {
                "Personaggio"
            } else {
                m.speaker_name.as_str()
            };
            let raw = m
                .variants
                .get(m.active_variant)
                .map(String::as_str)
                .unwrap_or("");
            let text = if m.role == "user" {
                let visible = strip_private_thoughts(raw);
                if visible.is_empty() {
                    "*resta in silenzio, senza azioni visibili.*".to_string()
                } else {
                    visible
                }
            } else {
                raw.to_string()
            };
            format!("- {speaker}: {text}")
        })
        .collect::<Vec<_>>()
        .join("\n");

    let system_msg = "Sei l'AI Regista di una storia di roleplay in italiano. \
        Il tuo compito è mantenere coerenza fisica ed epistemica impeccabile aggiornando due campi:\n\
        1) \"summary\": riassunto fedele (max 5 frasi) dei SOLI fatti oggettivi, azioni fisiche visibili e dialoghi pronunciati ad alta voce. \
           DIVIETO ASSOLUTO di includere pensieri interiori, segreti non rivelati, paure o intenzioni nascoste di qualsiasi personaggio.\n\
        2) \"director_notes\": scheda sintetica dello Stato Fisico di Scena attuale nel formato: \
           \"Luoghi: ... | Porte/Oggetti: ... | Abbigliamento: ... | Azioni in corso/imminenti: ... | Limiti percezione: ...\". \
           Segnala chiaramente dove si trova ciascuno, se una porta o un accesso è aperto o chiuso, cosa indossa o tiene con sé ogni personaggio e quale azione è in corso o ancora da compiere. \
        Non inventare fatti non accaduti. Rispondi SOLO in JSON valido con due campi stringa: \
        {\"summary\": \"...\", \"director_notes\": \"...\"}".to_string();

    let user_msg = format!(
        "Riassunto attuale:\n{}\n\n\
         Stato fisico di scena e appunti attuali:\n{}\n\n\
         Ultimi scambi osservabili della storia:\n{transcript}\n\n\
         Restituisci il JSON aggiornato in italiano (max 5 frasi per summary; scheda sintetica Stato Fisico di Scena in director_notes, max 450 caratteri, ZERO pensieri privati o segreti non detti ad alta voce).",
        story.memory.summary, story.memory.director_notes
    );

    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system_msg,
        },
        ChatMessage {
            role: "user".to_string(),
            content: user_msg,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{StoryMemory, StorySettings};

    fn sample_persona(id: &str, name: &str) -> Persona {
        Persona {
            id: id.to_string(),
            name: name.to_string(),
            role_summary: "Restauratore".to_string(),
            appearance: "Cappotto scuro".to_string(),
            notes: String::new(),
            avatar_initials: "MF".to_string(),
            avatar_accent: "#8E8578".to_string(),
            is_default: true,
        }
    }

    fn sample_character(id: &str, name: &str) -> Character {
        Character {
            id: id.to_string(),
            name: name.to_string(),
            subtitle: "Antiquaria".to_string(),
            avatar_initials: "EV".to_string(),
            avatar_accent: "#D4A359".to_string(),
            appearance: "Velluto scuro".to_string(),
            personality: "Colta e misurata.".to_string(),
            speech_style: "Elegante".to_string(),
            boundaries: "Coerenza".to_string(),
            opening_message: String::new(),
            tags: vec![],
        }
    }

    fn sample_msg(id: &str, role: &str, speaker: &str, text: &str) -> Message {
        Message {
            id: id.to_string(),
            role: role.to_string(),
            speaker_id: "spk".to_string(),
            speaker_name: speaker.to_string(),
            avatar_initials: "SP".to_string(),
            avatar_accent: "#D4A359".to_string(),
            active_variant: 0,
            variants: vec![text.to_string()],
            timestamp: "12:00".to_string(),
        }
    }

    fn sample_story() -> Story {
        Story {
            id: "st1".to_string(),
            title: "Notte a Venezia".to_string(),
            updated_at: "2026-12-13T00:00:00Z".to_string(),
            scenario_id: Some("sc1".to_string()),
            user_persona_id: "p1".to_string(),
            active_character_ids: vec!["c1".to_string(), "c2".to_string()],
            settings: StorySettings::default(),
            memory: StoryMemory {
                summary: "Incontro al palazzo.".to_string(),
                director_notes: "Ritmo teso.".to_string(),
                locked_by_user: false,
                updated_at: "2026-12-13T00:00:00Z".to_string(),
            },
            lorebook: vec![
                LorebookEntry {
                    id: "l_always".to_string(),
                    title: "Sigillo".to_string(),
                    keywords: vec![],
                    content: "Apre lo stipo.".to_string(),
                    enabled: true,
                    always_active: true,
                },
                LorebookEntry {
                    id: "l_kw".to_string(),
                    title: "Diario".to_string(),
                    keywords: vec!["Manoscritto".to_string()],
                    content: "Del 1784.".to_string(),
                    enabled: true,
                    always_active: false,
                },
                LorebookEntry {
                    id: "l_disabled".to_string(),
                    title: "Disabilitato".to_string(),
                    keywords: vec!["manoscritto".to_string()],
                    content: "Non deve apparire.".to_string(),
                    enabled: false,
                    always_active: true,
                },
            ],
            messages: vec![
                sample_msg("m1", "assistant", "Elena", "Benvenuto."),
                sample_msg("m2", "user", "Matteo", "Ho trovato il manoscritto antico."),
            ],
        }
    }

    #[test]
    fn lorebook_selects_always_active_and_case_insensitive_keywords_in_last_6() {
        let mut story = sample_story();
        let active = select_active_lore(&story.lorebook, &story.messages, 6);
        let ids: Vec<&str> = active.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["l_always", "l_kw"]);

        // Push 6 unrelated messages so m2 ("manoscritto") falls out of the last-6 window
        for i in 3..9 {
            story.messages.push(sample_msg(
                &format!("m{i}"),
                "user",
                "Matteo",
                "Piove sul canale.",
            ));
        }
        let active_after = select_active_lore(&story.lorebook, &story.messages, 6);
        let ids_after: Vec<&str> = active_after.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids_after, vec!["l_always"]);
    }

    #[test]
    fn actor_prompt_enforces_anti_impersonation_styles_explicit_and_multichar() {
        let mut story = sample_story();
        story.settings.explicit_mode = true;
        story.settings.literary_style = "personalizzato".to_string();
        story.settings.custom_style_prompt = "Prosa barocca con dialoghi rapidi.".to_string();
        story.settings.pov = "first_person".to_string();
        story.settings.response_length = "long".to_string();
        story.settings.creativity = "vivid".to_string();

        let p1 = sample_persona("p1", "Matteo Ferri");
        let p2 = sample_persona("p2", "Giulia Visconti");
        let c1 = sample_character("c1", "Elena Valenti");
        let c2 = sample_character("c2", "Lorenzo Bellini");
        let scenario = Scenario {
            id: "sc1".to_string(),
            title: "Palazzo".to_string(),
            setting: "Venezia".to_string(),
            atmosphere: "Pioggia".to_string(),
            opening_premise: "Un mistero.".to_string(),
            default_style: "gotico".to_string(),
            default_explicit: false,
            recommended_character_ids: vec![],
        };

        let built = build_actor_prompt(
            &story,
            &c1,
            &[c1.clone(), c2.clone()],
            &p1,
            &[p1.clone(), p2.clone()],
            Some(&scenario),
            8192,
        );

        assert_eq!(built.max_tokens, 780);
        assert!((built.temperature - 0.88).abs() < 0.001);
        assert!((built.top_p - 0.95).abs() < 0.001);
        assert!((built.min_p - 0.05).abs() < 0.001);
        assert!((built.repeat_penalty - 1.05).abs() < 0.001);
        assert_eq!(built.activated_lore_ids, vec!["l_always", "l_kw"]);

        let sys = &built.messages[0].content;
        assert_eq!(built.messages[0].role, "system");
        assert!(sys.contains("Giulia Visconti, Matteo Ferri"));
        assert!(sys.contains("VIETATO:"));
        assert!(sys.contains("OBBLIGATORIO:"));
        assert!(sys.contains("REGOLA INVIOLABILE DI PERCEZIONE (ANTI-METAGAMING)"));
        assert!(sys.contains("REGOLA DI COERENZA FISICA E CAUSALE"));
        assert!(sys.contains("INTERLOCUTORE UMANO (GESTITO SOLO DAL GIOCATORE UMANO — VIETATO MUOVERLO O FARLO PARLARE)"));
        assert!(sys.contains("Restauratore"));
        assert!(sys.contains("Cappotto scuro"));
        assert!(sys.contains("VINCOLO FINALE ANTI-IMPERSONAZIONE E COERENZA"));
        assert!(!sys.contains("APERTURA SCENA (PRIMA MOSSA AI)"));
        assert!(sys.contains("MODALITÀ ESPLICITA: ATTIVA"));
        assert!(sys.contains("STILE LETTERARIO PERSONALIZZATO: Prosa barocca"));
        assert!(sys.contains("prima persona singolare"));
        assert!(sys.contains("Lorenzo Bellini"));
        assert!(sys.contains("SCENARIO E ATMOSFERA"));
        assert!(sys.contains("DETTAGLI LOREBOOK ATTIVI"));
        assert!(built.stop_sequences.contains(&"\n[Utente]:".to_string()));
        assert!(built.stop_sequences.contains(&"\n[Matteo Ferri]:".to_string()));
        assert!(built.stop_sequences.contains(&"\nMatteo:".to_string()));
        assert!(built.stop_sequences.contains(&"\n[Giulia Visconti]:".to_string()));
        assert!(!built.stop_sequences.iter().any(|s| s.contains("Elena") || s.contains("Lorenzo")));

        // Verifica anche tutte le varianti di stile + explicit OFF
        for style in [
            "classico",
            "gotico",
            "noir",
            "fantasy_epico",
            "intimista",
            "contemporaneo",
        ] {
            story.settings.literary_style = style.to_string();
            story.settings.explicit_mode = false;
            story.settings.pov = "third_person".to_string();
            story.settings.response_length = "short".to_string();
            story.settings.creativity = "precise".to_string();
            let b = build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 8192);
            assert_eq!(b.max_tokens, 220);
            assert!((b.temperature - 0.58).abs() < 0.001);
            assert!((b.min_p - 0.08).abs() < 0.001);
            assert!((b.repeat_penalty - 1.06).abs() < 0.001);
            assert!(b.messages[0].content.contains("MODALITÀ ESPLICITA: DISATTIVA"));
        }
    }

    #[test]
    fn actor_prompt_respects_history_token_budget() {
        let mut story = sample_story();
        story.messages.clear();
        let long_text = "Parola ".repeat(350); // ~2450 char (~680 tokens each)
        for i in 0..20 {
            let role = if i % 2 == 0 { "user" } else { "assistant" };
            story
                .messages
                .push(sample_msg(&format!("m{i}"), role, "Speaker", &format!("TURN_{i} {long_text}")));
        }

        let p1 = sample_persona("p1", "Matteo");
        let c1 = sample_character("c1", "Elena");
        let built = build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 2600);

        // Must have dropped older messages while keeping the most recent ones
        assert!(built.messages.len() < 21);
        let last = built.messages.last().expect("last message");
        assert!(last.content.contains("TURN_19"));
        assert!(built.estimated_input_tokens <= 2600);
    }

    #[test]
    fn director_prompt_formats_recent_turns_and_json_contract() {
        let mut story = sample_story();
        story.messages.clear();
        for i in 0..12 {
            story.messages.push(sample_msg(
                &format!("m{i}"),
                if i % 2 == 0 { "user" } else { "assistant" },
                "Voce",
                &format!("Messaggio {i}"),
            ));
        }
        let msgs = build_director_prompt(&story, DEFAULT_DIRECTOR_RECENT_TURNS);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "system");
        assert!(msgs[0].content.contains("AI Regista"));
        assert!(msgs[0].content.contains("\"summary\""));
        assert!(!msgs[1].content.contains("Messaggio 3"));
        assert!(msgs[1].content.contains("Messaggio 4"));
        assert!(msgs[1].content.contains("Messaggio 11"));
    }

    #[test]
    fn actor_prompt_handles_empty_story_messages_when_ai_opens_scene() {
        let mut story = sample_story();
        story.messages.clear();

        let p1 = sample_persona("p1", "Matteo Ferri");
        let mut c1 = sample_character("c1", "Elena Valenti");
        c1.opening_message = "«Entrate pure, il vento della laguna porta già abbastanza freddo.»".to_string();

        let built_with_opening =
            build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 8192);
        assert_eq!(built_with_opening.messages.len(), 2);
        assert_eq!(built_with_opening.messages[0].role, "system");
        let sys_open = &built_with_opening.messages[0].content;
        assert!(sys_open.contains("SPUNTO INIZIALE DEL PERSONAGGIO"));
        assert!(sys_open.contains("il vento della laguna"));
        assert!(sys_open.contains("SOLO RIFERIMENTO PASSIVO — OFF-LIMITS: NON ha ancora agito né parlato in questa scena, NON descriverlo in azione"));
        assert!(sys_open.contains("APERTURA SCENA (PRIMA MOSSA AI)"));
        assert!(!sys_open.contains("Restauratore"), "opening turn must not inject user role_summary");
        assert!(!sys_open.contains("Cappotto scuro"), "opening turn must not inject user appearance");
        assert_eq!(built_with_opening.messages[1].role, "user");
        assert!(built_with_opening.messages[1]
            .content
            .contains("[Direttiva di avvio scena — NON è un'azione del personaggio]"));
        assert!(built_with_opening.messages[1]
            .content
            .contains("interpretando SOLO Elena Valenti"));
        assert!(built_with_opening.messages[1]
            .content
            .contains("lasciando a Matteo Ferri la prima vera mossa"));

        // Senza opening_message non deve inserire la nota sullo spunto iniziale
        c1.opening_message.clear();
        let built_without_opening =
            build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 8192);
        assert_eq!(built_without_opening.messages.len(), 2);
        assert!(!built_without_opening.messages[0]
            .content
            .contains("SPUNTO INIZIALE DEL PERSONAGGIO"));
        assert!(built_without_opening.messages[0]
            .content
            .contains("APERTURA SCENA (PRIMA MOSSA AI)"));
        assert_eq!(built_without_opening.messages[1].role, "user");
        assert!(built_without_opening.messages[1]
            .content
            .contains("È VIETATO muovere, far comparire in azione, far reagire o far parlare Matteo Ferri"));
    }

    #[test]
    fn stop_sequences_include_personas_exclude_ai_names_and_respect_cap() {
        let p_active = sample_persona("p1", "Matteo Ferri");
        let p_other = sample_persona("p2", "Elena Bianchi");
        let p_short_first = sample_persona("p3", "Di Lorenzo");
        let c_ai = sample_character("c1", "Elena Valenti");

        let stops = build_user_stop_sequences(
            &[p_active.clone(), p_other.clone(), p_short_first.clone()],
            &[c_ai.clone()],
            &p_active,
        );

        assert!(stops.contains(&"\n[Utente]:".to_string()));
        assert!(stops.contains(&"\nUtente:".to_string()));
        assert!(stops.contains(&"\n[User]:".to_string()));
        assert!(stops.contains(&"\nUser:".to_string()));
        assert!(stops.contains(&"\n[Matteo Ferri]:".to_string()));
        assert!(stops.contains(&"\nMatteo Ferri:".to_string()));
        assert!(stops.contains(&"\n[Matteo]:".to_string()));
        assert!(stops.contains(&"\nMatteo:".to_string()));
        assert!(stops.contains(&"\n[Elena Bianchi]:".to_string()));
        assert!(stops.contains(&"\nElena Bianchi:".to_string()));
        // "Elena" coincide case-insensitive con il primo nome dell'AI "Elena Valenti": deve essere escluso
        assert!(!stops.contains(&"\n[Elena]:".to_string()));
        assert!(!stops.contains(&"\nElena:".to_string()));
        // "Di" è lungo < 3 caratteri: deve essere escluso come primo nome
        assert!(!stops.contains(&"\n[Di]:".to_string()));
        assert!(!stops.contains(&"\nDi:".to_string()));
        assert!(stops.contains(&"\n[Di Lorenzo]:".to_string()));

        // Verifica deduplicazione e limite massimo di 16 stop sequence
        let many_personas: Vec<Persona> = (0..10)
            .map(|i| sample_persona(&format!("px{i}"), &format!("Nome{i} Cognome{i}")))
            .collect();
        let capped = build_user_stop_sequences(&many_personas, &[c_ai], &p_active);
        assert_eq!(capped.len(), 16);
        let unique: BTreeSet<&String> = capped.iter().collect();
        assert_eq!(unique.len(), capped.len());
    }

    #[test]
    fn strip_leading_speaker_prefix_removes_brackets_colon_and_markdown_wrappers() {
        assert_eq!(
            strip_leading_speaker_prefix("[Clara Moretti]: *Clara sorride.*", "Clara Moretti"),
            "*Clara sorride.*"
        );
        assert_eq!(
            strip_leading_speaker_prefix("  [Clara]: «Ciao.»", "Clara Moretti"),
            "«Ciao.»"
        );
        assert_eq!(
            strip_leading_speaker_prefix("Clara Moretti: *si avvicina*", "Clara Moretti"),
            "*si avvicina*"
        );
        assert_eq!(
            strip_leading_speaker_prefix("**[Clara Moretti]:** *annuisce*", "Clara Moretti"),
            "*annuisce*"
        );
        assert_eq!(
            strip_leading_speaker_prefix("*Clara osserva la stanza.*", "Clara Moretti"),
            "*Clara osserva la stanza.*"
        );
        assert_eq!(
            strip_leading_speaker_prefix("Clara si volta verso Jeanne.", "Clara Moretti"),
            "Clara si volta verso Jeanne."
        );
    }

    #[test]
    fn single_character_actor_prompt_omits_and_cleans_assistant_speaker_prefix() {
        let mut story = sample_story();
        story.active_character_ids = vec!["c1".to_string()];
        story.messages = vec![
            sample_msg(
                "m1",
                "assistant",
                "Clara Moretti",
                "[Clara Moretti]: *Clara osserva la pioggia.*",
            ),
            sample_msg("m2", "user", "Jeanne", "Ciao Clara."),
        ];
        let p1 = sample_persona("p1", "Jeanne");
        let c1 = sample_character("c1", "Clara Moretti");

        let built = build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 8192);
        let assistant_hist = built
            .messages
            .iter()
            .find(|m| m.role == "assistant")
            .expect("assistant message in history");
        assert_eq!(assistant_hist.content, "*Clara osserva la pioggia.*");
        assert!(!assistant_hist.content.contains("[Clara Moretti]:"));
    }

    #[test]
    fn speaker_prefix_stream_filter_suppresses_prefix_without_lagging_normal_text() {
        let mut filter = SpeakerPrefixStreamFilter::new("Clara Moretti");
        assert_eq!(filter.push("["), None);
        assert_eq!(filter.push("Clara"), None);
        assert_eq!(filter.push(" Moretti]:"), None);
        assert_eq!(filter.push(" *Clara "), Some("*Clara ".to_string()));
        assert_eq!(filter.push("sorride.*"), Some("sorride.*".to_string()));
        assert_eq!(filter.finish(), None);

        let mut clean_filter = SpeakerPrefixStreamFilter::new("Clara Moretti");
        assert_eq!(
            clean_filter.push("*Clara si avvicina.*"),
            Some("*Clara si avvicina.*".to_string())
        );
        assert_eq!(clean_filter.finish(), None);
    }

    #[test]
    fn strip_private_thoughts_hides_double_parens_and_preserves_single_parens() {
        let input = "((Jeanne teme che Clara trovi i boxer neri nei cassetti.)) *Alza la voce dalla cucina.* «Credo che l'intimo sia nell'ultimo cassetto.» ((È convinta che Clara non abbia notato nulla (almeno spera).))";
        let visible = strip_private_thoughts(input);
        assert_eq!(
            visible,
            "*Alza la voce dalla cucina.* «Credo che l'intimo sia nell'ultimo cassetto.»"
        );
        assert!(!visible.contains("boxer"));
        assert!(!visible.contains("convinta"));

        // Parentesi singole nella prosa normale devono restare intatte
        let single_paren = "«Aspetta un attimo (l'acqua calda impiega un po').»";
        assert_eq!(strip_private_thoughts(single_paren), single_paren);

        // Parentesi singola chiusa subito prima di `))` (tre `)))` consecutive) non deve lasciare `)` orfana
        let triple_close = "((Spera che Clara non se ne accorga (almeno stasera))) «Ciao.»";
        assert_eq!(strip_private_thoughts(triple_close), "«Ciao.»");

        // Pensieri privati annidati non devono far trapelare il resto del blocco esterno
        let nested = "((Pensiero ((dettaglio interno)) resto del segreto)) «Eccomi.»";
        assert_eq!(strip_private_thoughts(nested), "«Eccomi.»");

        // Punteggiatura e caratteri UTF-8 multibyte adiacenti (accenti, «», emoji 4-byte)
        assert_eq!(strip_private_thoughts("«Ciao» ((pensiero))."), "«Ciao».");
        assert_eq!(strip_private_thoughts("((segreto))«Ciao»"), "«Ciao»");
        assert_eq!(strip_private_thoughts("È vero ((🔥))à"), "È vero à");

        // Messaggio di solo pensiero privato diventa vuoto
        assert_eq!(
            strip_private_thoughts("((Resta in silenzio a pensare al proprio segreto.))"),
            ""
        );

        // Coppia non chiusa non tronca il messaggio
        let unclosed = "((Dimenticata aperta «Ciao.»";
        assert_eq!(strip_private_thoughts(unclosed), unclosed);
    }

    #[test]
    fn actor_director_and_lorebook_never_leak_private_thoughts() {
        let mut story = sample_story();
        story.active_character_ids = vec!["c1".to_string()];
        story.lorebook.push(LorebookEntry {
            id: "l_secret".to_string(),
            title: "Cassetto segreto".to_string(),
            keywords: vec!["boxer".to_string(), "vibratore".to_string()],
            content: "Contiene oggetti privati di Jeanne.".to_string(),
            enabled: true,
            always_active: false,
        });
        story.messages = vec![
            sample_msg("m1", "assistant", "Clara", "«Grazie, vado a fare una doccia.»"),
            sample_msg(
                "m2",
                "user",
                "Jeanne",
                "((Nei cassetti ci sono boxer neri e un vibratore!)) «Credo che l'intimo sia nell'ultimo cassetto.»",
            ),
            sample_msg(
                "m3",
                "user",
                "Jeanne",
                "((Spera solo che Clara non apra il cassetto sbagliato.))",
            ),
        ];

        let p1 = sample_persona("p1", "Jeanne");
        let c1 = sample_character("c1", "Clara");

        // 1. Il Lorebook non deve attivarsi sulle parole dentro ((...))
        let active_lore = select_active_lore(&story.lorebook, &story.messages, 6);
        assert!(!active_lore.iter().any(|e| e.id == "l_secret"));

        // 2. Il prompt Attore non deve contenere alcuna traccia dei pensieri privati
        let built = build_actor_prompt(&story, &c1, &[c1.clone()], &p1, &[p1.clone()], None, 8192);
        let full_actor_dump: String = built
            .messages
            .iter()
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!full_actor_dump.contains("boxer"));
        assert!(!full_actor_dump.contains("vibratore"));
        assert!(!full_actor_dump.contains("cassetto sbagliato"));
        assert!(full_actor_dump.contains("Credo che l'intimo sia nell'ultimo cassetto."));
        assert!(full_actor_dump.contains("*resta in silenzio, senza dire o fare nulla di visibile.*"));

        // 3. Il prompt Regista non deve ricevere pensieri privati e deve chiedere lo Stato Fisico di Scena
        let dir_msgs = build_director_prompt(&story, DEFAULT_DIRECTOR_RECENT_TURNS);
        assert!(dir_msgs[0].content.contains("Stato Fisico di Scena"));
        assert!(dir_msgs[0].content.contains("DIVIETO ASSOLUTO"));
        assert!(!dir_msgs[1].content.contains("boxer"));
        assert!(!dir_msgs[1].content.contains("vibratore"));
        assert!(dir_msgs[1].content.contains("Credo che l'intimo sia nell'ultimo cassetto."));
    }

    #[test]
    fn clean_actor_output_removes_prefix_and_orphan_asterisks_without_breaking_valid_italics() {
        assert_eq!(
            clean_actor_output(
                "[Clara]: «Capisco» mormora tra sé, mentre decide di indossare uno degli slip bianchi per il momento.*",
                "Clara"
            ),
            "«Capisco» mormora tra sé, mentre decide di indossare uno degli slip bianchi per il momento."
        );
        assert_eq!(
            clean_actor_output("*Clara sorride.* «Tutto bene.»", "Clara"),
            "*Clara sorride.* «Tutto bene.»"
        );
        assert_eq!(
            clean_actor_output("**Nota importante** *si volta*", "Clara"),
            "**Nota importante** *si volta*"
        );
        assert_eq!(
            clean_actor_output("*Clara esita sulla soglia senza chiudere l'asterisco.", "Clara"),
            "Clara esita sulla soglia senza chiudere l'asterisco."
        );
        // Blocco *azione* multilinea valido deve restare intatto
        let multiline = "*Clara si ferma sulla soglia, ascoltando la pioggia.\nPoi abbassa lo sguardo sulle chiavi.*";
        assert_eq!(clean_actor_output(multiline, "Clara"), multiline);
        // Riga con 3 asterischi: orfano iniziale rimosso, coppia finale *sorride.* preservata
        assert_eq!(
            clean_actor_output("*Clara apre il cassetto. «Ecco qui.» *sorride.*", "Clara"),
            "Clara apre il cassetto. «Ecco qui.» *sorride.*"
        );
        // Riga con 3 asterischi: coppia iniziale *sospira* preservata, orfano finale rimosso
        assert_eq!(
            clean_actor_output("«Capisco» *sospira* e resta.*", "Clara"),
            "«Capisco» *sospira* e resta."
        );
    }

    #[test]
    fn pre_turn_director_prompt_filters_private_thoughts_and_injects_into_actor_prompt() {
        let mut story = sample_story();
        story.active_character_ids = vec!["c1".to_string()];
        story.messages = vec![
            sample_msg(
                "m1",
                "assistant",
                "Clara",
                "[Clara]: *Controlla l'acqua calda.* «Tutto bene?»*",
            ),
            sample_msg(
                "m2",
                "user",
                "Jeanne",
                "((Spera che Clara non trovi il vibratore!)) «Forse dovresti fare quella doccia calda.»",
            ),
        ];

        let p1 = sample_persona("p1", "Jeanne");
        let c1 = sample_character("c1", "Clara");

        let pre_msgs = build_pre_turn_director_prompt(&story, &c1, &p1, DEFAULT_PRE_TURN_RECENT_TURNS);
        assert_eq!(pre_msgs.len(), 2);
        assert!(pre_msgs[0].content.contains("POSIZIONI:"));
        assert!(pre_msgs[0].content.contains("GENERE GRAMMATICALE:"));
        assert!(!pre_msgs[1].content.contains("vibratore"));
        assert!(!pre_msgs[1].content.contains("[Clara]:"));
        assert!(pre_msgs[1].content.contains("doccia calda"));

        let cleaned_brief = sanitize_pre_turn_brief(
            "```text\nPOSIZIONI: Clara vicino alla vasca; Jeanne sulla soglia.\nSTATO FISICO: Acqua calda accesa, doccia non ancora fatta.\nGENERE GRAMMATICALE: Jeanne femminile.\nVINCOLI TURNO: Non chiudere l'acqua prima di lavarsi.\n```",
        )
        .expect("sanitized brief");
        assert!(!cleaned_brief.contains("```"));
        assert!(cleaned_brief.contains("POSIZIONI:"));

        let built = build_actor_prompt_with_brief(
            &story,
            &c1,
            &[c1.clone()],
            &p1,
            &[p1.clone()],
            None,
            8192,
            Some(&cleaned_brief),
        );
        let sys = &built.messages[0].content;
        assert!(sys.contains("CONTROLLO REGIA PRE-TURNO"));
        assert!(sys.contains("Non chiudere l'acqua prima di lavarsi."));
        assert!(sys.contains("impersonazione indiretta"));
        assert!(sys.contains("Coerenza grammaticale"));
        assert!(sys.contains("Varia sempre il lessico"));
        assert_eq!(built.repeat_last_n, 512);
        assert!((built.presence_penalty - 0.22).abs() < 0.001);
        assert!((built.frequency_penalty - 0.12).abs() < 0.001);
    }
}

fn collect_speaker_prefix_names(speaker_name: &str) -> Vec<String> {
    let mut names = Vec::new();
    let trimmed = speaker_name.trim();
    if !trimmed.is_empty() {
        names.push(trimmed.to_string());
        if let Some(first) = trimmed.split_whitespace().next() {
            if first.chars().count() >= 3 && !first.eq_ignore_ascii_case(trimmed) {
                names.push(first.to_string());
            }
        }
    }
    for fallback in ["Personaggio", "Assistant", "AI"] {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(fallback)) {
            names.push(fallback.to_string());
        }
    }
    names
}

fn collect_speaker_prefix_candidates_lower(speaker_name: &str) -> Vec<String> {
    let mut forms = Vec::new();
    for name in collect_speaker_prefix_names(speaker_name) {
        let lower = name.to_lowercase();
        forms.push(format!("**[{lower}]:**"));
        forms.push(format!("*[{lower}]:*"));
        forms.push(format!("**{lower}:**"));
        forms.push(format!("**{lower}**:"));
        forms.push(format!("[{lower}] :"));
        forms.push(format!("[{lower}]:"));
        forms.push(format!("{lower}:"));
    }
    forms.sort_by(|a, b| b.len().cmp(&a.len()));
    forms.dedup();
    forms
}

/// Rimuove eventuali prefissi ridondanti `[Nome]:` / `Nome:` all'inizio della risposta dell'AI.
pub fn strip_leading_speaker_prefix(raw: &str, speaker_name: &str) -> String {
    let candidates = collect_speaker_prefix_candidates_lower(speaker_name);
    let mut current = raw.trim_start();
    for _ in 0..2 {
        let lower = current.to_lowercase();
        let mut matched_len: Option<usize> = None;
        for cand in &candidates {
            if lower.starts_with(cand.as_str()) {
                // Assicura che dopo il nome ci sia una boundary sicura (fine cand è già ':' o '*')
                matched_len = Some(cand.len());
                break;
            }
        }
        let Some(len) = matched_len else {
            break;
        };
        if !current.is_char_boundary(len) {
            break;
        }
        current = current[len..].trim_start();
    }
    current.to_string()
}

/// Rimuove singoli asterischi spaiati (es. `per il momento.*` o un `*` aperto senza chiusura)
/// preservando blocchi `*azione*` validi (anche multilinea) e grassetti `**testo**`.
/// Opera in tempo lineare O(N) tramite abbinamento di aperture e chiusure.
pub fn clean_orphan_asterisks(text: &str) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();

    // 1. Individua tutte le posizioni di singoli `*` (saltando `**`, `***`, ecc.).
    let mut single_positions: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'*' {
            let start = i;
            while i < len && bytes[i] == b'*' {
                i += 1;
            }
            if i - start == 1 {
                single_positions.push(start);
            }
        } else {
            i += 1;
        }
    }

    if single_positions.is_empty() {
        return text.to_string();
    }

    // 2. Classifica ogni singolo `*` e abbina aperture e chiusure con uno stack lineare.
    let mut open_stack: Vec<usize> = Vec::new();
    let mut orphans: Vec<usize> = Vec::new();

    for &pos in &single_positions {
        let prev_char = text[..pos].chars().next_back();
        let next_char = text[pos + 1..].chars().next();

        let prev_is_space_or_start = prev_char
            .map(|c| c.is_whitespace() || matches!(c, '(' | '[' | '{' | '«' | '"' | '—' | '–'))
            .unwrap_or(true);
        let next_is_space_or_end = next_char
            .map(|c| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '»' | '"' | '—' | '–'))
            .unwrap_or(true);

        let can_open = !next_is_space_or_end;
        let can_close = !prev_is_space_or_start;

        if !open_stack.is_empty() {
            if can_close && !can_open {
                // Chiusura netta (es. `sorride.*` o `sospira*`): chiude l'apertura più recente.
                open_stack.pop();
            } else if can_open && !can_close {
                // Nuova apertura netta mentre un `*` precedente era rimasto aperto senza chiusura
                // (es. `*Clara apre il cassetto. «Ecco qui.» *sorride.*`):
                // il vecchio `*` in cima allo stack era orfano, il nuovo apre la coppia valida.
                if let Some(stale_open) = open_stack.pop() {
                    orphans.push(stale_open);
                }
                open_stack.push(pos);
            } else {
                // Caso ambiguo (es. `*a*` interno): chiude la coppia aperta.
                open_stack.pop();
            }
        } else if can_open {
            open_stack.push(pos);
        } else {
            // Chiusura senza alcuna apertura precedente (es. `per il momento.*`).
            orphans.push(pos);
        }
    }

    // Eventuali aperture rimaste senza chiusura fino a fine messaggio sono orfane.
    orphans.extend(open_stack);

    if orphans.is_empty() {
        return text.to_string();
    }

    orphans.sort_unstable();
    let mut out = String::with_capacity(len.saturating_sub(orphans.len()));
    let mut cursor = 0usize;
    for pos in orphans {
        out.push_str(&text[cursor..pos]);
        cursor = pos + 1;
    }
    out.push_str(&text[cursor..]);
    out
}

/// Pulizia completa della risposta finale dell'AI Attore (prefisso `[Nome]:` + asterischi spaiati).
pub fn clean_actor_output(raw: &str, speaker_name: &str) -> String {
    let without_prefix = strip_leading_speaker_prefix(raw, speaker_name);
    clean_orphan_asterisks(&without_prefix)
}

/// Filtro streaming che intercetta in tempo reale eventuali prefissi `[Nome]: ` in apertura turno.
#[derive(Debug, Clone)]
pub struct SpeakerPrefixStreamFilter {
    speaker_name: String,
    candidates_lower: Vec<String>,
    buffer: String,
    passthrough: bool,
    trim_initial_space: bool,
}

impl SpeakerPrefixStreamFilter {
    pub fn new(speaker_name: &str) -> Self {
        Self {
            speaker_name: speaker_name.to_string(),
            candidates_lower: collect_speaker_prefix_candidates_lower(speaker_name),
            buffer: String::new(),
            passthrough: false,
            trim_initial_space: false,
        }
    }

    pub fn push(&mut self, delta: &str) -> Option<String> {
        if delta.is_empty() {
            return None;
        }
        if self.passthrough {
            return self.emit_passthrough(delta);
        }

        self.buffer.push_str(delta);
        let trimmed = self.buffer.trim_start();
        if trimmed.is_empty() {
            if self.buffer.len() >= 16 {
                self.passthrough = true;
                let out = std::mem::take(&mut self.buffer);
                return Some(out);
            }
            return None;
        }

        let trimmed_lower = trimmed.to_lowercase();
        // Se la forma è già completa (es. `[Clara Moretti]:`), rimuovi subito il prefisso.
        for cand in &self.candidates_lower {
            if trimmed_lower.starts_with(cand.as_str()) && trimmed.is_char_boundary(cand.len()) {
                let remainder = trimmed[cand.len()..].trim_start().to_string();
                self.buffer.clear();
                self.passthrough = true;
                self.trim_initial_space = remainder.is_empty();
                return if remainder.is_empty() {
                    None
                } else {
                    Some(remainder)
                };
            }
        }

        // Controlla se l'inizio attuale può ancora evolvere in un prefisso valido (fino a 72 byte).
        let still_possible = self.buffer.len() <= 72
            && self
                .candidates_lower
                .iter()
                .any(|cand| cand.starts_with(&trimmed_lower));

        if still_possible {
            return None;
        }

        self.passthrough = true;
        let flushed = std::mem::take(&mut self.buffer);
        Some(flushed)
    }

    pub fn finish(&mut self) -> Option<String> {
        if self.passthrough || self.buffer.is_empty() {
            return None;
        }
        self.passthrough = true;
        let raw = std::mem::take(&mut self.buffer);
        let cleaned = strip_leading_speaker_prefix(&raw, &self.speaker_name);
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    }

    fn emit_passthrough(&mut self, delta: &str) -> Option<String> {
        if !self.trim_initial_space {
            return Some(delta.to_string());
        }
        let trimmed = delta.trim_start();
        if trimmed.is_empty() {
            return None;
        }
        self.trim_initial_space = false;
        Some(trimmed.to_string())
    }
}
