use crate::db::{
    get_character_by_id_conn, get_director_enabled_conn, get_message_by_id_conn,
    get_persona_by_id_conn, get_story_by_id_conn, local_hhmm, new_id, pick_speaker_conn,
    utc_now_iso, Character, DatabaseManager, Message, SendMessageInput, Story,
};
use rusqlite::params;

fn strip_asterisks_for_snippet(input: &str) -> String {
    let visible = crate::prompt_builder::strip_private_thoughts(input);
    if visible.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(visible.len());
    let mut in_action = false;
    for ch in visible.chars() {
        if ch == '*' {
            in_action = !in_action;
            continue;
        }
        if !in_action {
            out.push(ch);
        }
    }
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        visible.replace('*', "").split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        cleaned
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> (String, bool) {
    let mut count = 0usize;
    let mut end_byte = text.len();
    let mut truncated = false;
    for (idx, _) in text.char_indices() {
        if count == max_chars {
            end_byte = idx;
            truncated = true;
            break;
        }
        count += 1;
    }
    (text[..end_byte].to_string(), truncated)
}

fn style_opener(style: &str, custom_prompt: &str, speaker_name: &str) -> String {
    match style {
        "classico" => format!(
            "*{} indugiò un istante prima di parlare, lasciando che il silenzio della stanza conferisse peso a ogni parola.*",
            speaker_name
        ),
        "noir" => format!(
            "*{} inclinò appena il capo, lo sguardo fermo e privo di illusioni, mentre fuori la pioggia non accennava a calare.*",
            speaker_name
        ),
        "fantasy_epico" => format!(
            "*Come custode di un patto più antico delle mura stesse, {} sollevò lo sguardo con calma solenne.*",
            speaker_name
        ),
        "intimista" => format!(
            "*{} accorciò di un passo la distanza, lasciando che lo sguardo dicesse ciò che la voce ancora tratteneva.*",
            speaker_name
        ),
        "contemporaneo" => format!(
            "*{} espirò piano e si sporse in avanti, cercando i tuoi occhi con sincerità diretta.*",
            speaker_name
        ),
        "erotico" => format!(
            "*{} lasciò che il respiro si facesse più lento, avvicinandosi fino a sentire il calore della tua pelle prima ancora di toccarla.*",
            speaker_name
        ),
        "personalizzato" => {
            let trimmed = custom_prompt.trim();
            if !trimmed.is_empty() {
                let (hint, _) = truncate_chars(trimmed, 55);
                format!(
                    "*{} raccolse il filo del momento seguendo il registro scelto («{}»).*",
                    speaker_name, hint
                )
            } else {
                format!(
                    "*{} raccolse il filo del momento seguendo il tono personale che hai impostato nella regia.*",
                    speaker_name
                )
            }
        }
        _ => format!(
            "*Un lampo remoto illuminò le vetrate umide, proiettando un'ombra lunga sul volto composto di {}.*",
            speaker_name
        ),
    }
}

pub fn build_simulated_opening_reply(story: &Story, speaker: &Character) -> String {
    let authored_opening = speaker.opening_message.trim();
    if !authored_opening.is_empty() {
        return authored_opening.to_string();
    }

    let opener = style_opener(
        story.settings.literary_style.as_str(),
        &story.settings.custom_style_prompt,
        &speaker.name,
    );
    let pov_tail = if story.settings.pov == "first_person" {
        " *Resto in attesa della tua prima mossa, lasciando a te l'iniziativa della scena.*"
    } else {
        ""
    };

    let base = if story.settings.explicit_mode {
        format!(
            "{opener} *Nella stanza regnavano soltanto la penombra e un'attesa carica di tensione complice, mentre {} si accomodava con calma al centro della scena senza fretta.* «La serata è finalmente nostra.» *Rimase in ascolto, lasciando interamente a te la prima parola o il primo gesto (Modalità Esplicita attiva).* «Da dove vuoi che cominci questa notte?»{pov_tail}",
            speaker.name
        )
    } else {
        format!(
            "{opener} *{} raddrizzò appena le spalle e posò lo sguardo verso l'ingresso, lasciando cadere ogni formalità superflua.* «La scena è aperta e preferisco lasciare a te l'iniziativa di questo primo incontro.» *Attese in silenzio, cedendoti la prima vera mossa.* «Come scegli di iniziare?»{pov_tail}",
            speaker.name
        )
    };

    match story.settings.response_length.as_str() {
        "long" => format!(
            "{base} *L'ambiente attorno sembrava trattenere il respiro, pronto ad accogliere la direzione che avresti impresso al racconto.*"
        ),
        _ => base,
    }
}

pub fn build_simulated_reply(
    story: &Story,
    speaker: &Character,
    user_text: &str,
    variant_seed: usize,
) -> String {
    let explicit_on = story.settings.explicit_mode;
    let is_first_person = story.settings.pov == "first_person";

    let clean_user = strip_asterisks_for_snippet(user_text);
    let (short_snippet, _) = truncate_chars(&clean_user, 65);

    let opener = style_opener(
        story.settings.literary_style.as_str(),
        &story.settings.custom_style_prompt,
        &speaker.name,
    );

    let pov_tail = if is_first_person {
        " *Resto in attesa di un tuo cenno, lasciando a te la scelta del passo successivo.*"
    } else {
        ""
    };

    let base = if explicit_on {
        let explicit_variants = [
            format!(
                "{opener} «Adesso che abbiamo tolto di mezzo le mezze verità, non serve più restare così distanti.» *Con un gesto lento e sicuro ti sfiorò il polso, lasciando che la tensione trattenuta fino a quel momento prendesse finalmente spazio tra di voi (Modalità Esplicita attiva).* «Dimmi esattamente che cosa desideri da questa notte — senza più filtri.»{pov_tail}"
            ),
            format!(
                "{opener} *La voce si abbassò di un tono, calda e vicinissima, mentre lo sguardo scendeva con calma deliberata prima di tornare nei tuoi occhi.* «Quando si chiude quella porta, le regole del salotto restano fuori.» *Ti lasciò il tempo di rispondere e di guidare il passo successivo, senza mai agire al tuo posto.* «Vuoi continuare a parlare... o preferisci mostrarmelo?»{pov_tail}"
            ),
        ];
        explicit_variants[variant_seed % explicit_variants.len()].clone()
    } else {
        let snippet_clause = if short_snippet.is_empty() {
            String::new()
        } else {
            format!(" — soprattutto quel dettaglio su «{short_snippet}»")
        };
        let sfw_variants = [
            format!(
                "{opener} «Ho ascoltato bene ogni parola{snippet_clause}. Se davvero qualcuno ci ha preceduto, significa che non possiamo più muoverci alla cieca.» *Poggiò le dita sul tavolo e ti osservò con attenzione misurata.* «Qual è la tua prossima mossa? Decidi tu da dove vogliamo ricominciare.»{pov_tail}"
            ),
            format!(
                "{opener} «È un'ipotesi che non mi piace affatto, e proprio per questo temo sia vera.» *Si avvicinò quel tanto che bastava per parlare a voce più bassa, rispettando la tua iniziativa nella scena.* «Se hai notato qualcos'altro prima di arrivare qui, questo è il momento giusto per dirmelo.»{pov_tail}"
            ),
        ];
        sfw_variants[variant_seed % sfw_variants.len()].clone()
    };

    match story.settings.response_length.as_str() {
        "short" => base,
        "long" => format!(
            "{base} *Nell'aria rimase sospesa una quiete attenta, mentre ogni dettaglio dell'ambiente sembrava accordarsi al nuovo equilibrio della scena.*"
        ),
        _ => base,
    }
}

pub fn update_simulated_director_summary(current_summary: &str, user_content: &str) -> Option<String> {
    let clean = strip_asterisks_for_snippet(user_content);
    if clean.is_empty() {
        return None;
    }
    let (snippet, truncated) = truncate_chars(&clean, 90);
    if current_summary.contains(&snippet) {
        return None;
    }
    let ellipsis = if truncated { "…" } else { "" };
    let base = current_summary.trim();
    let updated = if base.is_empty() {
        format!("Ultimo sviluppo: «{snippet}{ellipsis}».")
    } else {
        format!("{base} Ultimo sviluppo: «{snippet}{ellipsis}».")
    };
    Some(updated)
}

pub fn start_simulated_story_with_ai(
    db: &DatabaseManager,
    story_id: &str,
    target_character_id: Option<&str>,
) -> Result<(Story, Message), String> {
    db.with_conn(|conn| {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Errore transazione avvio storia con AI: {e}"))?;

        let story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata.".to_string())?;

        if !story.messages.is_empty() {
            return Err(
                "La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."
                    .to_string(),
            );
        }

        let speaker = pick_speaker_conn(&tx, &story, target_character_id)?;
        let opening_text = build_simulated_opening_reply(&story, &speaker);
        let msg_id = new_id("msg");
        let hhmm = local_hhmm();
        let variants_json = serde_json::to_string(&vec![opening_text])
            .map_err(|e| format!("Errore serializzazione apertura simulata AI: {e}"))?;

        tx.execute(
            "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
             VALUES (?1, ?2, 0, 'assistant', ?3, ?4, ?5, ?6, 0, ?7, ?8)",
            params![
                msg_id,
                story_id,
                speaker.id,
                speaker.name,
                speaker.avatar_initials,
                speaker.avatar_accent,
                variants_json,
                hhmm
            ],
        )
        .map_err(|e| format!("Impossibile salvare l'apertura simulata AI: {e}"))?;

        tx.execute(
            "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
            params![utc_now_iso(), story_id],
        )
        .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

        let updated_story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata dopo avvio simulato.".to_string())?;
        let inserted_msg = get_message_by_id_conn(&tx, story_id, &msg_id)?
            .ok_or_else(|| "Messaggio iniziale appena inserito non trovato.".to_string())?;

        tx.commit()
            .map_err(|e| format!("Errore commit avvio storia simulata: {e}"))?;
        Ok((updated_story, inserted_msg))
    })
}

pub fn send_simulated_message(
    db: &DatabaseManager,
    story_id: &str,
    input: SendMessageInput,
) -> Result<Story, String> {
    let trimmed_content = input.content.trim().to_string();
    if trimmed_content.is_empty() {
        return Err("Il messaggio non può essere vuoto.".to_string());
    }

    db.with_conn(|conn| {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Errore transazione invio messaggio: {e}"))?;

        let story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata.".to_string())?;

        let persona = match input
            .user_persona_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(pid) => get_persona_by_id_conn(&tx, pid)?
                .ok_or_else(|| "Personaggio utente selezionato non trovato.".to_string())?,
            None => get_persona_by_id_conn(&tx, &story.user_persona_id)?
                .ok_or_else(|| "Personaggio utente della storia non trovato.".to_string())?,
        };

        // Risolve lo speaker AI PRIMA di inserire il messaggio utente
        let speaker = pick_speaker_conn(&tx, &story, input.target_character_id.as_deref())?;

        let max_pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM messages WHERE story_id = ?1",
                params![story_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("Errore lettura posizione messaggi: {e}"))?;

        let hhmm = local_hhmm();
        let user_variants_json = serde_json::to_string(&vec![trimmed_content.clone()])
            .map_err(|e| format!("Errore serializzazione messaggio utente: {e}"))?;

        tx.execute(
            "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
             VALUES (?1, ?2, ?3, 'user', ?4, ?5, ?6, ?7, 0, ?8, ?9)",
            params![
                new_id("msg"),
                story_id,
                max_pos + 1,
                persona.id,
                persona.name,
                persona.avatar_initials,
                persona.avatar_accent,
                user_variants_json,
                hhmm
            ],
        )
        .map_err(|e| format!("Impossibile salvare il messaggio utente: {e}"))?;

        let seed = story.messages.len() + 2;
        let reply_text = build_simulated_reply(&story, &speaker, &trimmed_content, seed);
        let ai_variants_json = serde_json::to_string(&vec![reply_text])
            .map_err(|e| format!("Errore serializzazione risposta AI: {e}"))?;

        tx.execute(
            "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
             VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6, ?7, 0, ?8, ?9)",
            params![
                new_id("msg"),
                story_id,
                max_pos + 2,
                speaker.id,
                speaker.name,
                speaker.avatar_initials,
                speaker.avatar_accent,
                ai_variants_json,
                hhmm
            ],
        )
        .map_err(|e| format!("Impossibile salvare la risposta simulata AI: {e}"))?;

        let now = utc_now_iso();
        let global_director = get_director_enabled_conn(&tx)?;
        if global_director && story.settings.director_enabled && !story.memory.locked_by_user {
            if let Some(new_summary) =
                update_simulated_director_summary(&story.memory.summary, &trimmed_content)
            {
                let mut next_mem = story.memory.clone();
                next_mem.summary = new_summary;
                next_mem.updated_at = now.clone();
                let mem_json = serde_json::to_string(&next_mem)
                    .map_err(|e| format!("Errore serializzazione memoria Regista: {e}"))?;
                tx.execute(
                    "UPDATE stories SET memory_json = ?1, updated_at = ?2 WHERE id = ?3",
                    params![mem_json, now, story_id],
                )
                .map_err(|e| format!("Errore aggiornamento memoria Regista: {e}"))?;
            } else {
                tx.execute(
                    "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                    params![now, story_id],
                )
                .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;
            }
        } else {
            tx.execute(
                "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                params![now, story_id],
            )
            .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;
        }

        let updated = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata dopo invio messaggio.".to_string())?;
        tx.commit()
            .map_err(|e| format!("Errore commit invio messaggio: {e}"))?;
        Ok(updated)
    })
}

pub fn regenerate_simulated_variant(
    db: &DatabaseManager,
    story_id: &str,
    message_id: &str,
) -> Result<Message, String> {
    db.with_conn(|conn| {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Errore transazione rigenerazione: {e}"))?;

        let story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata.".to_string())?;

        let mut msg = get_message_by_id_conn(&tx, story_id, message_id)?
            .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

        if msg.role == "user" {
            return Err("Puoi rigenerare solo le risposte dell'AI.".to_string());
        }

        let msg_idx = story
            .messages
            .iter()
            .position(|m| m.id == message_id)
            .unwrap_or(story.messages.len());

        let prev_user_text = story.messages[..msg_idx]
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .and_then(|m| m.variants.get(m.active_variant).or_else(|| m.variants.first()))
            .map(String::as_str)
            .unwrap_or("");

        // Speaker originale con fallback a attivo -> primo in DB -> metadati del messaggio
        let speaker = match get_character_by_id_conn(&tx, &msg.speaker_id)? {
            Some(ch) => ch,
            None => match pick_speaker_conn(&tx, &story, None) {
                Ok(ch) => ch,
                Err(_) => Character {
                    id: msg.speaker_id.clone(),
                    name: msg.speaker_name.clone(),
                    subtitle: String::new(),
                    avatar_initials: msg.avatar_initials.clone(),
                    avatar_accent: msg.avatar_accent.clone(),
                    appearance: String::new(),
                    personality: String::new(),
                    speech_style: String::new(),
                    boundaries: String::new(),
                    opening_message: String::new(),
                    tags: Vec::new(),
                },
            },
        };

        let seed = msg.variants.len();
        let new_variant = build_simulated_reply(&story, &speaker, prev_user_text, seed);
        msg.variants.push(new_variant);
        msg.active_variant = msg.variants.len() - 1;

        let variants_json = serde_json::to_string(&msg.variants)
            .map_err(|e| format!("Errore serializzazione varianti: {e}"))?;
        tx.execute(
            "UPDATE messages SET variants_json = ?1, active_variant = ?2 WHERE id = ?3 AND story_id = ?4",
            params![variants_json, msg.active_variant as i64, message_id, story_id],
        )
        .map_err(|e| format!("Impossibile salvare la nuova variante: {e}"))?;

        tx.execute(
            "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
            params![utc_now_iso(), story_id],
        )
        .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

        tx.commit()
            .map_err(|e| format!("Errore commit rigenerazione variante: {e}"))?;
        Ok(msg)
    })
}

/// Prova simulata di «Fai continuare»: completa la risposta a metà o scrive quella mancante.
pub fn continue_simulated_story(
    db: &DatabaseManager,
    story_id: &str,
    target_character_id: Option<&str>,
) -> Result<Message, String> {
    let story = db.get_story(story_id)?;
    let last = story
        .messages
        .last()
        .ok_or_else(|| "La storia non è ancora iniziata.".to_string())?;
    let text = last.variants.get(last.active_variant).cloned().unwrap_or_default();
    if last.role == "user" {
        let speaker = db.pick_speaker_for_story(story_id, target_character_id)?;
        let reply = build_simulated_reply(&story, &speaker, &text, story.messages.len() + 1);
        return db.append_message(
            story_id,
            "assistant",
            &speaker.id,
            &speaker.name,
            &speaker.avatar_initials,
            &speaker.avatar_accent,
            &reply,
        );
    }
    if !last.interrupted {
        return Err("L'ultima risposta è già completa: tocca a te.".to_string());
    }
    let full = format!("{} …e la scena riprende da dove si era fermata.", text.trim_end());
    db.save_variant_progress(story_id, &last.id, last.active_variant, &full, false)?;
    db.with_conn(|conn| get_message_by_id_conn(conn, story_id, &last.id))?
        .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())
}

pub fn trigger_simulated_lore_event(
    db: &DatabaseManager,
    story_id: &str,
    target_character_id: Option<&str>,
    recent_lore_ids: &[String],
) -> Result<(Story, Message, crate::prompt_builder::LoreEventDirective), String> {
    db.with_conn(|conn| {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Errore transazione evento Lorebook simulato: {e}"))?;

        let story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata.".to_string())?;

        let candidates = crate::prompt_builder::select_lorebook_for_director_events(
            &story.lorebook,
            recent_lore_ids,
            10,
        );
        let chosen = candidates.first().cloned().ok_or_else(|| {
            "Aggiungi o attiva almeno una voce nel Lorebook di questa storia prima di lanciare un evento."
                .to_string()
        })?;

        let speaker = pick_speaker_conn(&tx, &story, target_character_id)?;
        let (cliche, directive, reply_text) =
            build_simulated_lore_event_reply(&story, &speaker, &chosen);

        let max_pos: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM messages WHERE story_id = ?1",
                params![story_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("Errore lettura posizione messaggi: {e}"))?;

        let msg_id = new_id("msg");
        let hhmm = local_hhmm();
        let variants_json = serde_json::to_string(&vec![reply_text])
            .map_err(|e| format!("Errore serializzazione evento simulato: {e}"))?;

        tx.execute(
            "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
             VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6, ?7, 0, ?8, ?9)",
            params![
                msg_id,
                story_id,
                max_pos + 1,
                speaker.id,
                speaker.name,
                speaker.avatar_initials,
                speaker.avatar_accent,
                variants_json,
                hhmm
            ],
        )
        .map_err(|e| format!("Impossibile salvare l'evento Lorebook simulato: {e}"))?;

        tx.execute(
            "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
            params![utc_now_iso(), story_id],
        )
        .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

        let updated_story = get_story_by_id_conn(&tx, story_id)?
            .ok_or_else(|| "Storia non trovata dopo evento simulato.".to_string())?;
        let inserted_msg = get_message_by_id_conn(&tx, story_id, &msg_id)?
            .ok_or_else(|| "Messaggio evento appena inserito non trovato.".to_string())?;

        tx.commit()
            .map_err(|e| format!("Errore commit evento Lorebook simulato: {e}"))?;

        let ev = crate::prompt_builder::LoreEventDirective {
            lore_id: chosen.id,
            lore_title: if chosen.title.trim().is_empty() {
                "Voce Lorebook".to_string()
            } else {
                chosen.title.trim().to_string()
            },
            cliche,
            directive,
        };
        Ok((updated_story, inserted_msg, ev))
    })
}

fn build_simulated_lore_event_reply(
    story: &Story,
    speaker: &Character,
    entry: &crate::db::LorebookEntry,
) -> (String, String, String) {
    let title = if entry.title.trim().is_empty() {
        "un dettaglio dimenticato"
    } else {
        entry.title.trim()
    };
    let (snippet, truncated) = truncate_chars(entry.content.trim(), 95);
    let ellipsis = if truncated { "…" } else { "" };
    let detail_clause = if snippet.is_empty() {
        String::new()
    } else {
        format!(": {snippet}{ellipsis}")
    };
    let detail_sentence = if snippet.is_empty() {
        String::new()
    } else {
        format!("{snippet}{ellipsis} ")
    };

    let (cliche, scene_beat) = match story.settings.literary_style.as_str() {
        "noir" => (
            "Il segreto che affiora",
            format!(
                "*Un dettaglio legato a «{title}» catturò all'improvviso l'attenzione di {}, spezzando la calma apparente della stanza.* «Aspetta… guarda lì. Non è una coincidenza{detail_clause}.» *{} abbassò appena la voce, lasciando a te decidere come reagire a quella pista inattesa.*",
                speaker.name, speaker.name
            ),
        ),
        "fantasy_epico" => (
            "La pistola di Čechov",
            format!(
                "*Un fremito sottile percorse l'aria proprio mentre l'eco di «{title}» tornava a farsi presente sulla scena.* «I segni non mentono mai,» *mormorò {} con sguardo vigile.* «{detail_sentence}Dobbiamo decidere ora come muoverci.»",
                speaker.name
            ),
        ),
        "intimista" => (
            "Interruzione sul momento più teso",
            format!(
                "*Un piccolo imprevisto legato a «{title}» spezzò il silenzio, attirando lo sguardo di {} proprio nell'istante più delicato.* «Guarda cos'è appena saltato fuori{detail_clause}…» *{} esitò un attimo, lasciando a te la prossima parola.*",
                speaker.name, speaker.name
            ),
        ),
        "contemporaneo" => (
            "Imprevisto improvviso",
            format!(
                "*All'improvviso qualcosa legato a «{title}» cambiò il ritmo del momento, facendo voltare {} di scatto.* «Non ci credo, proprio adesso{detail_clause}…» *{} si fermò a osservarti in attesa della tua mossa.*",
                speaker.name, speaker.name
            ),
        ),
        "classico" => (
            "Arrivo inatteso",
            format!(
                "*Un imprevisto legato a «{title}» interruppe l'equilibrio della conversazione, inducendo {} a sollevare lo sguardo con composta sorpresa.* «Sembra che questa serata abbia ancora qualcosa in serbo{detail_clause}.» *Attese in silenzio la tua risposta.*",
                speaker.name
            ),
        ),
        "erotico" => (
            "Interruzione sul momento più teso",
            format!(
                "*Un imprevisto legato a «{title}» spezzò il momento proprio mentre la distanza fra voi si faceva più sottile, e {} trattenne il respiro.* «Proprio adesso…{detail_clause}» *Sorrise appena, senza allontanarsi, lasciando a te la prossima mossa.*",
                speaker.name
            ),
        ),
        "personalizzato" => (
            "Colpo di scena",
            format!(
                "*Un dettaglio legato a «{title}» irruppe nella scena seguendo il tono personale della storia, attirando subito lo sguardo di {}.* «Sembra che sia tornato in gioco proprio adesso{detail_clause}.» *{} rimase in attesa della tua prossima mossa.*",
                speaker.name, speaker.name
            ),
        ),
        _ => (
            "La pistola di Čechov",
            format!(
                "*Nelle ombre della stanza riaffiorò un dettaglio inatteso legato a «{title}», e {} si irrigidì per un breve istante.* «Non credevo sarebbe tornato in gioco proprio stanotte{detail_clause}.» *{} rimase fermo in attesa di vedere che cosa avresti deciso di fare.*",
                speaker.name, speaker.name
            ),
        ),
    };

    let directive = format!("Riaffiora in scena «{title}» ({cliche}).");
    (cliche.to_string(), directive, scene_beat)
}

/// Estrae e salva una voce Lorebook in modalità Prova simulata a partire da un fumetto,
/// escludendo rigorosamente eventuali pensieri privati `((...))` dei turni utente.
pub fn extract_simulated_lorebook_from_message(
    db: &DatabaseManager,
    story_id: &str,
    message_id: &str,
) -> Result<crate::db::LorebookEntry, String> {
    let story = db.get_story(story_id)?;
    let target_msg = story
        .messages
        .iter()
        .find(|m| m.id == message_id)
        .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

    let visible = crate::prompt_builder::extract_visible_message_for_lore(target_msg)?;
    let speaker = if target_msg.speaker_name.trim().is_empty() {
        "Personaggio"
    } else {
        target_msg.speaker_name.trim()
    };

    let (snippet, truncated) = truncate_chars(&visible, 220);
    let ellipsis = if truncated { "…" } else { "" };

    let words: Vec<&str> = visible
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '*' | '«' | '»' | '"' | '\'' | ',' | '.' | ';' | ':')))
        .filter(|w| !w.is_empty())
        .take(5)
        .collect();
    let title = if words.is_empty() {
        format!("Evento: {speaker}")
    } else {
        let (t, _) = truncate_chars(&words.join(" "), 72);
        t
    };

    let keywords = crate::prompt_builder::derive_keywords_from_text(&title, &visible, speaker);
    let content = format!("Evento emerso dal turno di {speaker}: {snippet}{ellipsis}");

    db.create_lore_from_message(
        story_id,
        crate::db::LorebookInput {
            title,
            keywords,
            content,
            enabled: true,
            always_active: false,
        },
        message_id,
    )
}

/// Rigenera da zero la memoria e le note di regia in modalità Prova simulata,
/// basandosi sugli ultimi turni visibili (senza pensieri privati `((...))`) e sul Lorebook attivo.
pub fn regenerate_simulated_director_memory(
    db: &DatabaseManager,
    story_id: &str,
) -> Result<crate::db::StoryMemory, String> {
    let story = db.get_story(story_id)?;
    let recent_snippets: Vec<String> = story
        .messages
        .iter()
        .rev()
        .filter_map(|m| {
            let raw = m.variants.get(m.active_variant).map(String::as_str).unwrap_or("");
            let vis = if m.role == "user" {
                crate::prompt_builder::strip_private_thoughts(raw)
            } else {
                crate::prompt_builder::clean_actor_output(raw, &m.speaker_name)
            };
            let trimmed = vis.trim();
            if trimmed.is_empty() {
                None
            } else {
                let (sn, trunc) = truncate_chars(trimmed, 110);
                let who = if m.speaker_name.trim().is_empty() {
                    "Personaggio"
                } else {
                    m.speaker_name.trim()
                };
                Some(format!("{who}: {sn}{}", if trunc { "…" } else { "" }))
            }
        })
        .take(3)
        .collect();

    let summary = if recent_snippets.is_empty() {
        format!("Storia «{}» pronta all'inizio in lingua italiana.", story.title)
    } else {
        let mut chronological = recent_snippets;
        chronological.reverse();
        format!(
            "Sintesi aggiornata degli ultimi sviluppi visibili — {}",
            chronological.join(" · ")
        )
    };

    let lore_titles: Vec<String> = story
        .lorebook
        .iter()
        .filter(|e| e.enabled && !e.title.trim().is_empty())
        .take(4)
        .map(|e| e.title.trim().to_string())
        .collect();
    let lore_note = if lore_titles.is_empty() {
        "nessuna voce Lorebook attiva".to_string()
    } else {
        lore_titles.join(", ")
    };
    let notes = format!(
        "Luoghi: scena in corso ({}) | Barriere: verificare percezione reale | Punti fermi Lorebook: {lore_note} | Regia simulata rigenerata in italiano.",
        story.title
    );

    db.force_apply_director_memory_update(story_id, &summary, &notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{configure_connection, init_schema_conn, seed_if_empty_conn};
    use rusqlite::Connection;

    fn seeded_db() -> DatabaseManager {
        let mut conn = Connection::open_in_memory().expect("in memory");
        configure_connection(&conn).unwrap();
        init_schema_conn(&conn).unwrap();
        seed_if_empty_conn(&mut conn).unwrap();
        DatabaseManager::from_connection(conn)
    }

    #[test]
    fn send_simulated_message_alternates_speakers_and_updates_director() {
        let db = seeded_db();
        // In story_venezia_01, last message msg_03 is char_lorenzo -> next should be char_elena
        let story = send_simulated_message(
            &db,
            "story_venezia_01",
            SendMessageInput {
                content: "Ho visto una barca attraccare sotto il ponte.".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: None,
            },
        )
        .expect("send message");

        assert_eq!(story.messages.len(), 5);
        assert_eq!(story.messages[3].role, "user");
        assert_eq!(story.messages[4].role, "assistant");
        assert_eq!(story.messages[4].speaker_id, "char_elena");
        assert!(story
            .memory
            .summary
            .contains("Ho visto una barca attraccare sotto il ponte."));

        // Calling again with same snippet should not duplicate, and should alternate to lorenzo
        let story2 = send_simulated_message(
            &db,
            "story_venezia_01",
            SendMessageInput {
                content: "Controlliamo la serratura.".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: None,
            },
        )
        .expect("send second");
        assert_eq!(story2.messages[6].speaker_id, "char_lorenzo");
    }

    #[test]
    fn regenerate_rejects_user_message_and_works_even_if_speaker_deleted() {
        let db = seeded_db();
        let err = regenerate_simulated_variant(&db, "story_venezia_01", "msg_02")
            .expect_err("cannot regenerate user message");
        assert!(err.contains("solo le risposte dell'AI"));

        // Delete all characters, then regenerate msg_01 -> fallback to message metadata
        db.delete_character("char_elena").unwrap();
        db.delete_character("char_lorenzo").unwrap();
        db.delete_character("char_clara").unwrap();

        let regen = regenerate_simulated_variant(&db, "story_venezia_01", "msg_01")
            .expect("regenerate fallback");
        assert_eq!(regen.variants.len(), 2);
        assert_eq!(regen.active_variant, 1);

        // Sending new message when 0 characters exist must fail cleanly before inserting user message
        let send_err = send_simulated_message(
            &db,
            "story_venezia_01",
            SendMessageInput {
                content: "C'è nessuno?".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: None,
            },
        )
        .expect_err("must reject when 0 characters");
        assert!(send_err.contains("Nessun personaggio AI disponibile"));

        let story_after = db.get_story("story_venezia_01").unwrap();
        assert_eq!(story_after.messages.len(), 3); // no dangling user message
    }

    #[test]
    fn start_simulated_story_with_ai_inserts_only_opening_assistant_and_guards_non_empty() {
        use crate::db::{CharacterInput, StoryCreateInput, StorySettingsPatch};

        let db = seeded_db();
        let empty_story = db
            .create_story(StoryCreateInput {
                title: "Sera di Pioggia".to_string(),
                scenario_id: None,
                user_persona_id: None,
                active_character_ids: vec!["char_elena".to_string()],
            })
            .expect("create empty story");
        assert!(empty_story.messages.is_empty());

        // char_elena ha un opening_message di seed
        let (started, first_msg) = start_simulated_story_with_ai(&db, &empty_story.id, None)
            .expect("start simulated story");
        assert_eq!(started.messages.len(), 1);
        assert_eq!(first_msg.role, "assistant");
        assert_eq!(first_msg.speaker_id, "char_elena");
        assert!(!first_msg.variants[0].trim().is_empty());

        // Richiamarlo su una storia già iniziata deve fallire
        let err = start_simulated_story_with_ai(&db, &empty_story.id, None)
            .expect_err("must reject already started story");
        assert_eq!(
            err,
            "La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."
        );

        // Personaggio senza opening_message usa generazione coerente con stile ed explicit_mode
        let silent_char = db
            .create_character(CharacterInput {
                name: "Marco Neri".to_string(),
                subtitle: "Ispettore".to_string(),
                avatar_accent: Some("#7C9AA8".to_string()),
                appearance: "Impermeabile scuro".to_string(),
                personality: "Lucido e diretto".to_string(),
                speech_style: "Asciutto".to_string(),
                boundaries: "Nessuna forzatura".to_string(),
                opening_message: String::new(),
                tags: vec!["noir".to_string()],
            })
            .expect("create silent char");
        let empty_noir = db
            .create_story(StoryCreateInput {
                title: "Vicolo Bui".to_string(),
                scenario_id: None,
                user_persona_id: None,
                active_character_ids: vec![silent_char.id.clone()],
            })
            .expect("create noir story");
        db.update_story_settings(
            &empty_noir.id,
            StorySettingsPatch {
                literary_style: Some("noir".to_string()),
                explicit_mode: Some(true),
                ..Default::default()
            },
        )
        .expect("set noir explicit");

        let (started_noir, noir_msg) = start_simulated_story_with_ai(&db, &empty_noir.id, None)
            .expect("start noir story");
        assert_eq!(started_noir.messages.len(), 1);
        assert_eq!(noir_msg.speaker_id, silent_char.id);
        assert!(noir_msg.variants[0].contains("Modalità Esplicita attiva"));
        assert!(!noir_msg.variants[0].contains("La porta si richiuse alle tue spalle"));

        // Verifica anche apertura simulata SFW senza assumere movimenti fisici dell'utente
        let empty_sfw = db
            .create_story(StoryCreateInput {
                title: "Salotto Calmo".to_string(),
                scenario_id: None,
                user_persona_id: None,
                active_character_ids: vec![silent_char.id.clone()],
            })
            .expect("create sfw story");
        let (_, sfw_msg) = start_simulated_story_with_ai(&db, &empty_sfw.id, None)
            .expect("start sfw story");
        assert!(!sfw_msg.variants[0].contains("non appena varcasti la soglia"));
        assert!(sfw_msg.variants[0].contains("Marco Neri"));
    }

    #[test]
    fn simulated_reply_and_memory_never_leak_private_thoughts() {
        let db = seeded_db();
        let stories = db.list_stories().unwrap();
        let story_id = stories[0].id.clone();

        // 1. Messaggio misto: pensiero privato nascosto, dialogo visibile preservato
        let after_mixed = send_simulated_message(
            &db,
            &story_id,
            SendMessageInput {
                content: "((Segreto inconfessabile nel cassetto.)) «Tutto bene, grazie.»".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: Some(true),
            },
        )
        .expect("mixed simulated turn");
        let last_mixed_reply = after_mixed.messages.last().unwrap().variants[0].as_str();
        assert!(!last_mixed_reply.contains("Segreto inconfessabile"));
        assert!(!after_mixed.memory.summary.contains("Segreto inconfessabile"));

        // 2. Messaggio di solo pensiero privato: non deve inquinare né la risposta né il riassunto
        let summary_before = after_mixed.memory.summary.clone();
        let after_only_thought = send_simulated_message(
            &db,
            &story_id,
            SendMessageInput {
                content: "((Spera soltanto che nessuno apra quel cassetto.))".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: Some(true),
            },
        )
        .expect("thought-only simulated turn");
        let last_only_reply = after_only_thought.messages.last().unwrap().variants[0].as_str();
        assert!(!last_only_reply.contains("quel cassetto"));
        assert!(!last_only_reply.contains("un breve silenzio"));
        assert_eq!(after_only_thought.memory.summary, summary_before);
    }

    #[test]
    fn trigger_simulated_lore_event_uses_enabled_entries_rotates_and_rejects_empty_lorebook() {
        use crate::db::{StoryCreateInput, StorySettingsPatch};

        let db = seeded_db();
        // story_venezia_01 ha voci Lorebook abilitate nel seed
        let (st1, msg1, ev1) = trigger_simulated_lore_event(&db, "story_venezia_01", None, &[])
            .expect("first lore event");
        assert_eq!(msg1.role, "assistant");
        assert!(msg1.variants[0].contains(&ev1.lore_title));
        assert!(!ev1.cliche.is_empty());

        // Passando l'id precedente in recent_lore_ids deve ruotare su un'altra voce del Lorebook
        let (st2, _msg2, ev2) = trigger_simulated_lore_event(
            &db,
            "story_venezia_01",
            None,
            std::slice::from_ref(&ev1.lore_id),
        )
        .expect("second rotated lore event");
        assert_eq!(st2.messages.len(), st1.messages.len() + 1);
        assert_ne!(ev2.lore_id, ev1.lore_id);

        // Impostazioni lore_events_enabled & lore_events_frequency persistono e validano i valori
        let patched = db
            .update_story_settings(
                "story_venezia_01",
                StorySettingsPatch {
                    lore_events_enabled: Some(false),
                    lore_events_frequency: Some("high".to_string()),
                    ..Default::default()
                },
            )
            .expect("patch lore events settings");
        assert!(!patched.settings.lore_events_enabled);
        assert_eq!(patched.settings.lore_events_frequency, "high");

        let bad = db.update_story_settings(
            "story_venezia_01",
            StorySettingsPatch {
                lore_events_frequency: Some("folle".to_string()),
                ..Default::default()
            },
        );
        assert!(bad.is_err());

        // Storia senza voci Lorebook abilitate deve restituire errore chiaro
        let empty_lore_story = db
            .create_story(StoryCreateInput {
                title: "Senza Lore".to_string(),
                scenario_id: None,
                user_persona_id: None,
                active_character_ids: vec!["char_elena".to_string()],
            })
            .expect("create story without lore");
        let err = trigger_simulated_lore_event(&db, &empty_lore_story.id, None, &[])
            .expect_err("must reject empty lorebook");
        assert!(err.contains("Lorebook"));
    }

    #[test]
    fn extract_simulated_lorebook_from_message_saves_entry_and_blocks_private_thoughts_only() {
        let db = seeded_db();
        let story = send_simulated_message(
            &db,
            "story_venezia_01",
            SendMessageInput {
                content: "((Segreto nella tasca.)) *Afferra il sigillo d'argento sul leggio.*".to_string(),
                user_persona_id: None,
                target_character_id: None,
                use_simulation: Some(true),
            },
        )
        .expect("send mixed");
        let user_msg = &story.messages[story.messages.len() - 2];
        let created = extract_simulated_lorebook_from_message(&db, "story_venezia_01", &user_msg.id)
            .expect("extracted simulated lore");
        assert!(!created.title.is_empty());
        assert!(!created.content.contains("Segreto nella tasca"));
        assert!(created.content.contains("sigillo d'argento"));
        assert!(!created.keywords.is_empty());

        let thought_only = db
            .append_message(
                "story_venezia_01",
                "user",
                "persona_viaggiatore",
                "Matteo Ferri",
                "MF",
                "#8E8578",
                "((Solo un pensiero interiore.))",
            )
            .expect("append thought");
        let err = extract_simulated_lorebook_from_message(&db, "story_venezia_01", &thought_only.id)
            .expect_err("must reject thought-only message");
        assert!(err.contains("pensieri privati"));
    }

    #[test]
    fn regenerate_simulated_director_memory_rebuilds_clean_italian_and_preserves_lock() {
        use crate::db::MemoryUpdateInput;

        let db = seeded_db();
        // Simula memoria sporcata e bloccata manualmente
        db.update_memory(
            "story_venezia_01",
            MemoryUpdateInput {
                summary: "Old corrupted English summary.".to_string(),
                director_notes: "Broken notes.".to_string(),
                locked_by_user: Some(true),
            },
        )
        .expect("lock dirty memory");

        let regen = regenerate_simulated_director_memory(&db, "story_venezia_01")
            .expect("regenerate simulated memory");
        assert!(!regen.summary.contains("Old corrupted English"));
        assert!(regen.summary.contains("Sintesi aggiornata"));
        assert!(regen.director_notes.contains("Punti fermi Lorebook"));
        assert!(regen.locked_by_user, "locked_by_user must be preserved on manual regenerate");
    }
}
