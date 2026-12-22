use crate::db::{
    compute_initials, configure_connection, count_records_conn, ensure_default_persona_conn,
    init_indexes_conn, init_schema_conn, init_tables_conn, normalize_literary_style_lossy,
    parse_story_memory_lossy, parse_story_settings_lossy, parse_string_vec_lossy,
    parse_variants_lossy, sanitize_accent, seed_if_empty_conn, utc_now_iso, MigrationReport,
    CHAR_COLORS, PERSONA_COLORS,
};
use crate::portable::{path_to_display_string, PortablePaths, LEGACY_DB_HISTORICAL, LEGACY_DB_PRIMARY};
use chrono::Local;
use rusqlite::{params, Connection};
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn is_non_empty_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn copy_sqlite_with_sidecars(src: &Path, dst: &Path) -> Result<(), String> {
    fs::copy(src, dst).map_err(|e| format!("Impossibile copiare il database {}: {e}", src.display()))?;

    for suffix in ["-wal", "-shm"] {
        let src_sidecar = PathBuf::from(format!("{}{}", src.display(), suffix));
        if src_sidecar.is_file() {
            let dst_sidecar = PathBuf::from(format!("{}{}", dst.display(), suffix));
            fs::copy(&src_sidecar, &dst_sidecar).map_err(|e| {
                format!(
                    "Impossibile copiare il file di supporto {}: {e}",
                    src_sidecar.display()
                )
            })?;
        }
    }
    Ok(())
}

fn remove_sidecars_if_exist(db_path: &Path) {
    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{}", db_path.display(), suffix));
        if sidecar.exists() {
            let _ = fs::remove_file(&sidecar);
        }
    }
}

fn create_unique_backup(backups_dir: &Path, src_db: &Path, stem_prefix: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Impossibile creare la cartella backup: {e}"))?;

    let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let mut attempt = 0usize;
    let backup_path = loop {
        let filename = if attempt == 0 {
            format!("{stem_prefix}_{stamp}.db")
        } else {
            format!("{stem_prefix}_{stamp}_{attempt}.db")
        };
        let candidate = backups_dir.join(filename);
        if !candidate.exists() {
            break candidate;
        }
        attempt += 1;
    };

    copy_sqlite_with_sidecars(src_db, &backup_path)?;
    Ok(backup_path)
}

fn table_columns(conn: &Connection, table: &str) -> Result<HashSet<String>, String> {
    let sql = format!("PRAGMA table_info({table});");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Errore ispezione schema tabella {table}: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| format!("Errore lettura colonne {table}: {e}"))?;
    let mut cols = HashSet::new();
    for r in rows {
        cols.insert(r.map_err(|e| format!("Errore colonna {table}: {e}"))?);
    }
    Ok(cols)
}

fn ensure_columns(conn: &Connection, table: &str, expected: &[(&str, &str)]) -> Result<(), String> {
    let existing = table_columns(conn, table)?;
    for (col_name, col_def) in expected {
        if !existing.contains(*col_name) {
            let sql = format!("ALTER TABLE {table} ADD COLUMN {col_name} {col_def};");
            conn.execute_batch(&sql)
                .map_err(|e| format!("Errore aggiornamento colonna {table}.{col_name}: {e}"))?;
        }
    }
    Ok(())
}

fn upgrade_v1_schema_columns(conn: &Connection) -> Result<(), String> {
    init_tables_conn(conn)?;

    ensure_columns(
        conn,
        "personas",
        &[
            ("name", "TEXT NOT NULL DEFAULT 'Personaggio Utente'"),
            ("role_summary", "TEXT NOT NULL DEFAULT ''"),
            ("appearance", "TEXT NOT NULL DEFAULT ''"),
            ("notes", "TEXT NOT NULL DEFAULT ''"),
            ("avatar_initials", "TEXT NOT NULL DEFAULT ''"),
            ("avatar_accent", "TEXT NOT NULL DEFAULT '#8E8578'"),
            ("is_default", "INTEGER NOT NULL DEFAULT 0"),
            ("created_at", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    ensure_columns(
        conn,
        "characters",
        &[
            ("name", "TEXT NOT NULL DEFAULT 'Personaggio'"),
            ("subtitle", "TEXT NOT NULL DEFAULT ''"),
            ("avatar_initials", "TEXT NOT NULL DEFAULT ''"),
            ("avatar_accent", "TEXT NOT NULL DEFAULT '#D4A359'"),
            ("appearance", "TEXT NOT NULL DEFAULT ''"),
            ("personality", "TEXT NOT NULL DEFAULT ''"),
            ("speech_style", "TEXT NOT NULL DEFAULT ''"),
            ("boundaries", "TEXT NOT NULL DEFAULT ''"),
            ("opening_message", "TEXT NOT NULL DEFAULT ''"),
            ("tags_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("created_at", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    ensure_columns(
        conn,
        "scenarios",
        &[
            ("title", "TEXT NOT NULL DEFAULT 'Scenario'"),
            ("setting", "TEXT NOT NULL DEFAULT ''"),
            ("atmosphere", "TEXT NOT NULL DEFAULT ''"),
            ("opening_premise", "TEXT NOT NULL DEFAULT ''"),
            ("default_style", "TEXT NOT NULL DEFAULT 'gotico'"),
            ("default_explicit", "INTEGER NOT NULL DEFAULT 0"),
            ("recommended_character_ids_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("created_at", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    ensure_columns(
        conn,
        "stories",
        &[
            ("title", "TEXT NOT NULL DEFAULT 'Storia senza titolo'"),
            ("scenario_id", "TEXT"),
            ("user_persona_id", "TEXT NOT NULL DEFAULT ''"),
            ("active_character_ids_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("settings_json", "TEXT NOT NULL DEFAULT '{}'"),
            ("memory_json", "TEXT NOT NULL DEFAULT '{}'"),
            ("updated_at", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    ensure_columns(
        conn,
        "messages",
        &[
            ("story_id", "TEXT NOT NULL DEFAULT ''"),
            ("position", "INTEGER NOT NULL DEFAULT 0"),
            ("role", "TEXT NOT NULL DEFAULT 'assistant'"),
            ("speaker_id", "TEXT NOT NULL DEFAULT ''"),
            ("speaker_name", "TEXT NOT NULL DEFAULT 'Personaggio'"),
            ("avatar_initials", "TEXT NOT NULL DEFAULT ''"),
            ("avatar_accent", "TEXT NOT NULL DEFAULT '#D4A359'"),
            ("active_variant", "INTEGER NOT NULL DEFAULT 0"),
            ("variants_json", "TEXT NOT NULL DEFAULT '[\"\"]'"),
            ("timestamp_label", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    ensure_columns(
        conn,
        "lorebook_entries",
        &[
            ("story_id", "TEXT NOT NULL DEFAULT ''"),
            ("title", "TEXT NOT NULL DEFAULT 'Voce Lorebook'"),
            ("keywords_json", "TEXT NOT NULL DEFAULT '[]'"),
            ("content", "TEXT NOT NULL DEFAULT ''"),
            ("enabled", "INTEGER NOT NULL DEFAULT 1"),
            ("always_active", "INTEGER NOT NULL DEFAULT 0"),
        ],
    )?;

    ensure_columns(
        conn,
        "installed_models",
        &[
            ("role", "TEXT NOT NULL DEFAULT 'actor'"),
            ("name", "TEXT NOT NULL DEFAULT ''"),
            ("file_path", "TEXT NOT NULL DEFAULT ''"),
            ("mmproj_path", "TEXT NOT NULL DEFAULT ''"),
            ("size_bytes", "INTEGER NOT NULL DEFAULT 0"),
            ("mem_estimated_mb", "INTEGER NOT NULL DEFAULT 0"),
            ("source", "TEXT NOT NULL DEFAULT 'local'"),
            ("is_active", "INTEGER NOT NULL DEFAULT 0"),
            ("added_at", "TEXT NOT NULL DEFAULT ''"),
        ],
    )?;

    init_indexes_conn(conn)?;
    crate::story_history::ensure_history_schema(conn)?;

    Ok(())
}

fn normalize_migrated_data(conn: &mut Connection, now: &str) -> Result<(), String> {
    // Pulizia record orfani prima di riattivare le FK
    conn.execute(
        "DELETE FROM messages WHERE story_id IS NULL OR story_id NOT IN (SELECT id FROM stories)",
        [],
    )
    .map_err(|e| format!("Errore pulizia messaggi orfani: {e}"))?;

    conn.execute(
        "DELETE FROM lorebook_entries WHERE story_id IS NULL OR story_id NOT IN (SELECT id FROM stories)",
        [],
    )
    .map_err(|e| format!("Errore pulizia voci Lorebook orfane: {e}"))?;

    // Verifica se DB V1 era completamente vuoto
    let persona_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM personas", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio personas in migrazione: {e}"))?;
    let story_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM stories", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio storie in migrazione: {e}"))?;
    let char_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM characters", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio personaggi in migrazione: {e}"))?;

    if persona_count == 0 && story_count == 0 && char_count == 0 {
        // DB V1 vuoto: esegue seed iniziale V2
        seed_if_empty_conn(conn)?;
        return Ok(());
    }

    // Normalizza personas
    let persona_rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<i64>, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at FROM personas ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura personas in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })
            .map_err(|e| format!("Errore mappa personas in migrazione: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga persona in migrazione: {e}"))?);
        }
        out
    };

    for (idx, (id, name_opt, role_opt, app_opt, notes_opt, init_opt, acc_opt, def_opt, created_opt)) in persona_rows.into_iter().enumerate() {
        let name = name_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Personaggio Utente".to_string());
        let initials = init_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| compute_initials(&name, "TU"));
        let accent = sanitize_accent(acc_opt.as_deref(), PERSONA_COLORS[idx % PERSONA_COLORS.len()]);
        let created_at = created_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| now.to_string());
        let is_def = if def_opt.unwrap_or(0) != 0 { 1i64 } else { 0i64 };

        conn.execute(
            "UPDATE personas SET name = ?1, role_summary = ?2, appearance = ?3, notes = ?4, avatar_initials = ?5, avatar_accent = ?6, is_default = ?7, created_at = ?8 WHERE id = ?9",
            params![
                name,
                role_opt.unwrap_or_default(),
                app_opt.unwrap_or_default(),
                notes_opt.unwrap_or_default(),
                initials,
                accent,
                is_def,
                created_at,
                id
            ],
        )
        .map_err(|e| format!("Errore normalizzazione persona: {e}"))?;
    }

    let has_default: i64 = conn
        .query_row("SELECT COUNT(*) FROM personas WHERE is_default = 1", [], |r| r.get(0))
        .map_err(|e| format!("Errore verifica persona predefinita: {e}"))?;
    if has_default == 0 {
        let _ = ensure_default_persona_conn(conn)?;
        conn.execute(
            "UPDATE personas SET is_default = 1 WHERE id = (SELECT id FROM personas ORDER BY created_at ASC, rowid ASC LIMIT 1)",
            [],
        )
        .map_err(|e| format!("Errore impostazione persona predefinita: {e}"))?;
    }

    let default_persona_id: String = conn
        .query_row(
            "SELECT id FROM personas ORDER BY is_default DESC, created_at ASC, rowid ASC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Errore recupero persona predefinita: {e}"))?;

    let valid_persona_ids: HashSet<String> = {
        let mut stmt = conn
            .prepare("SELECT id FROM personas")
            .map_err(|e| format!("Errore lettura id personas: {e}"))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Errore mappa id personas: {e}"))?;
        let mut set = HashSet::new();
        for r in rows {
            set.insert(r.map_err(|e| format!("Errore id persona: {e}"))?);
        }
        set
    };

    // Normalizza characters
    let char_rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at FROM characters ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura characters in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                ))
            })
            .map_err(|e| format!("Errore mappa characters: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga character: {e}"))?);
        }
        out
    };

    for (idx, (id, name_opt, sub_opt, init_opt, acc_opt, app_opt, pers_opt, speech_opt, bound_opt, open_opt, tags_opt, created_opt)) in char_rows.into_iter().enumerate() {
        let name = name_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Personaggio".to_string());
        let initials = init_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| compute_initials(&name, "AI"));
        let accent = sanitize_accent(acc_opt.as_deref(), CHAR_COLORS[idx % CHAR_COLORS.len()]);
        let tags = parse_string_vec_lossy(tags_opt.as_deref().unwrap_or("[]"));
        let tags_json = serde_json::to_string(&tags)
            .map_err(|e| format!("Errore serializzazione tags in migrazione: {e}"))?;
        let created_at = created_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| now.to_string());

        conn.execute(
            "UPDATE characters SET name = ?1, subtitle = ?2, avatar_initials = ?3, avatar_accent = ?4, appearance = ?5, personality = ?6, speech_style = ?7, boundaries = ?8, opening_message = ?9, tags_json = ?10, created_at = ?11 WHERE id = ?12",
            params![
                name,
                sub_opt.unwrap_or_default(),
                initials,
                accent,
                app_opt.unwrap_or_default(),
                pers_opt.unwrap_or_default(),
                speech_opt.unwrap_or_default(),
                bound_opt.unwrap_or_default(),
                open_opt.unwrap_or_default(),
                tags_json,
                created_at,
                id
            ],
        )
        .map_err(|e| format!("Errore normalizzazione personaggio AI: {e}"))?;
    }

    // Normalizza scenarios
    let scen_rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<i64>, Option<String>, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at FROM scenarios ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura scenarios in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })
            .map_err(|e| format!("Errore mappa scenarios: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga scenario: {e}"))?);
        }
        out
    };

    let mut valid_scenario_ids = HashSet::new();
    for (id, title_opt, set_opt, atm_opt, prem_opt, style_opt, exp_opt, rec_opt, created_opt) in scen_rows {
        valid_scenario_ids.insert(id.clone());
        let title = title_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Scenario".to_string());
        let style = normalize_literary_style_lossy(style_opt.as_deref(), "gotico");
        let rec = parse_string_vec_lossy(rec_opt.as_deref().unwrap_or("[]"));
        let rec_json = serde_json::to_string(&rec)
            .map_err(|e| format!("Errore serializzazione recommended_character_ids: {e}"))?;
        let created_at = created_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| now.to_string());

        conn.execute(
            "UPDATE scenarios SET title = ?1, setting = ?2, atmosphere = ?3, opening_premise = ?4, default_style = ?5, default_explicit = ?6, recommended_character_ids_json = ?7, created_at = ?8 WHERE id = ?9",
            params![
                title,
                set_opt.unwrap_or_default(),
                atm_opt.unwrap_or_default(),
                prem_opt.unwrap_or_default(),
                style,
                if exp_opt.unwrap_or(0) != 0 { 1i64 } else { 0i64 },
                rec_json,
                created_at,
                id
            ],
        )
        .map_err(|e| format!("Errore normalizzazione scenario: {e}"))?;
    }

    // Normalizza stories
    let story_rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at FROM stories ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura stories in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })
            .map_err(|e| format!("Errore mappa stories: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga story: {e}"))?);
        }
        out
    };

    for (id, title_opt, scen_opt, persona_opt, active_opt, settings_opt, memory_opt, updated_opt) in story_rows {
        let title = title_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Storia senza titolo".to_string());
        let scenario_id = scen_opt.filter(|sid| valid_scenario_ids.contains(sid));
        let user_persona_id = persona_opt
            .filter(|pid| valid_persona_ids.contains(pid))
            .unwrap_or_else(|| default_persona_id.clone());
        let active_ids = parse_string_vec_lossy(active_opt.as_deref().unwrap_or("[]"));
        let active_json = serde_json::to_string(&active_ids)
            .map_err(|e| format!("Errore serializzazione active_character_ids: {e}"))?;
        let settings = parse_story_settings_lossy(settings_opt.as_deref().unwrap_or("{}"));
        let settings_json = serde_json::to_string(&settings)
            .map_err(|e| format!("Errore serializzazione settings: {e}"))?;
        let memory = parse_story_memory_lossy(memory_opt.as_deref().unwrap_or("{}"));
        let memory_json = serde_json::to_string(&memory)
            .map_err(|e| format!("Errore serializzazione memory: {e}"))?;
        let updated_at = updated_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| now.to_string());

        conn.execute(
            "UPDATE stories SET title = ?1, scenario_id = ?2, user_persona_id = ?3, active_character_ids_json = ?4, settings_json = ?5, memory_json = ?6, updated_at = ?7 WHERE id = ?8",
            params![
                title,
                scenario_id,
                user_persona_id,
                active_json,
                settings_json,
                memory_json,
                updated_at,
                id
            ],
        )
        .map_err(|e| format!("Errore normalizzazione storia: {e}"))?;
    }

    // Normalizza messages
    let msg_rows: Vec<(i64, String, Option<i64>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<i64>, Option<String>, Option<String>)> = {
        let mut stmt = conn
            .prepare("SELECT rowid, id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label FROM messages ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura messages in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            })
            .map_err(|e| format!("Errore mappa messages: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga message: {e}"))?);
        }
        out
    };

    for (rowid, id, pos_opt, role_opt, spk_id_opt, spk_name_opt, init_opt, acc_opt, act_var_opt, vars_opt, ts_opt) in msg_rows {
        let position = pos_opt.unwrap_or(rowid);
        let role = match role_opt.as_deref().map(str::trim) {
            Some("user") => "user".to_string(),
            _ => "assistant".to_string(),
        };
        let speaker_id = spk_id_opt.unwrap_or_default();
        let speaker_name = spk_name_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| if role == "user" { "Utente".to_string() } else { "Personaggio".to_string() });
        let fallback_init = if role == "user" { "TU" } else { "AI" };
        let avatar_initials = init_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| compute_initials(&speaker_name, fallback_init));
        let fallback_acc = if role == "user" { PERSONA_COLORS[0] } else { CHAR_COLORS[0] };
        let avatar_accent = sanitize_accent(acc_opt.as_deref(), fallback_acc);
        let variants = parse_variants_lossy(vars_opt.as_deref().unwrap_or("[\"\"]"));
        let active_variant = match act_var_opt {
            Some(v) if v >= 0 => (v as usize).min(variants.len() - 1) as i64,
            _ => 0i64,
        };
        let variants_json = serde_json::to_string(&variants)
            .map_err(|e| format!("Errore serializzazione variants_json: {e}"))?;
        let timestamp_label = ts_opt.unwrap_or_default();

        conn.execute(
            "UPDATE messages SET position = ?1, role = ?2, speaker_id = ?3, speaker_name = ?4, avatar_initials = ?5, avatar_accent = ?6, active_variant = ?7, variants_json = ?8, timestamp_label = ?9 WHERE id = ?10",
            params![
                position,
                role,
                speaker_id,
                speaker_name,
                avatar_initials,
                avatar_accent,
                active_variant,
                variants_json,
                timestamp_label,
                id
            ],
        )
        .map_err(|e| format!("Errore normalizzazione messaggio: {e}"))?;
    }

    // Normalizza lorebook_entries
    let lore_rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<i64>, Option<i64>)> = {
        let mut stmt = conn
            .prepare("SELECT id, title, keywords_json, content, enabled, always_active FROM lorebook_entries ORDER BY rowid ASC")
            .map_err(|e| format!("Errore lettura lorebook in migrazione: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .map_err(|e| format!("Errore mappa lorebook: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Errore riga lorebook: {e}"))?);
        }
        out
    };

    for (id, title_opt, kw_opt, content_opt, en_opt, always_opt) in lore_rows {
        let title = title_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Voce Lorebook".to_string());
        let kw = parse_string_vec_lossy(kw_opt.as_deref().unwrap_or("[]"));
        let kw_json = serde_json::to_string(&kw)
            .map_err(|e| format!("Errore serializzazione keywords_json: {e}"))?;
        let content = content_opt.unwrap_or_default();
        let enabled = if en_opt.unwrap_or(1) != 0 { 1i64 } else { 0i64 };
        let always_active = if always_opt.unwrap_or(0) != 0 { 1i64 } else { 0i64 };

        conn.execute(
            "UPDATE lorebook_entries SET title = ?1, keywords_json = ?2, content = ?3, enabled = ?4, always_active = ?5 WHERE id = ?6",
            params![title, kw_json, content, enabled, always_active, id],
        )
        .map_err(|e| format!("Errore normalizzazione voce Lorebook: {e}"))?;
    }

    // Assicura preferenze minime valide
    let prefs = crate::db::get_preferences_conn(conn)?;
    let ui_json = json!({
        "theme": prefs.theme,
        "font_family": prefs.font_family,
        "font_size_px": prefs.font_size_px,
        "line_height": prefs.line_height,
    })
    .to_string();
    conn.execute(
        "INSERT OR REPLACE INTO preferences(key, value_json) VALUES ('ui_preferences', ?1)",
        params![ui_json],
    )
    .map_err(|e| format!("Errore salvataggio ui_preferences in migrazione: {e}"))?;

    let dir_enabled = crate::db::get_director_enabled_conn(conn)?;
    conn.execute(
        "INSERT OR REPLACE INTO preferences(key, value_json) VALUES ('director_enabled', ?1)",
        params![if dir_enabled { "true" } else { "false" }],
    )
    .map_err(|e| format!("Errore salvataggio director_enabled in migrazione: {e}"))?;

    Ok(())
}

fn migrate_v1_connection(
    conn: &mut Connection,
    source_db_name: &str,
    backup_display_path: &str,
) -> Result<MigrationReport, String> {
    let now = utc_now_iso();

    conn.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = OFF;")
        .map_err(|e| format!("Impossibile preparare la migrazione SQLite: {e}"))?;

    let migration_res: Result<MigrationReport, String> = (|| {
        conn.execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Impossibile avviare la transazione di migrazione V1: {e}"))?;

        upgrade_v1_schema_columns(conn)?;
        normalize_migrated_data(conn, &now)?;

        // Controllo integrità FK prima del commit
        let mut fk_stmt = conn
            .prepare("PRAGMA foreign_key_check;")
            .map_err(|e| format!("Errore verifica foreign_key_check: {e}"))?;
        let fk_violation: Option<String> = fk_stmt
            .query_row([], |r| r.get::<_, String>(0))
            .ok();
        drop(fk_stmt);
        if let Some(tbl) = fk_violation {
            return Err(format!(
                "Verifica integrità referenziale fallita sulla tabella {tbl} durante la migrazione V1."
            ));
        }

        let meta_json = json!({
            "status": "migrated_v1",
            "source_db": source_db_name,
            "backup_path": backup_display_path,
            "migrated_at": now,
        })
        .to_string();

        conn.execute(
            "INSERT OR REPLACE INTO preferences(key, value_json) VALUES ('v2_migration_meta', ?1)",
            params![meta_json],
        )
        .map_err(|e| format!("Errore salvataggio metadati migrazione V2: {e}"))?;

        conn.execute_batch("PRAGMA user_version = 2; COMMIT;")
            .map_err(|e| format!("Errore commit migrazione V1 -> V2: {e}"))?;

        let counts = count_records_conn(conn)?;
        Ok(MigrationReport {
            status: "migrated_v1".to_string(),
            source_db: Some(source_db_name.to_string()),
            backup_path: Some(backup_display_path.to_string()),
            migrated_at: Some(now.clone()),
            counts,
            message: format!(
                "Migrazione completata da «{source_db_name}» con copia di sicurezza automatica."
            ),
        })
    })();

    if migration_res.is_err() {
        let _ = conn.execute_batch("ROLLBACK;");
    }

    configure_connection(conn)?;
    migration_res
}

pub fn open_and_migrate(portable: &PortablePaths) -> Result<(Connection, MigrationReport), String> {
    portable
        .ensure_directories()
        .map_err(|e| format!("Impossibile creare le cartelle portatili: {e}"))?;

    let primary_path = &portable.db_path;
    let historical_path = portable.data_dir.join(LEGACY_DB_HISTORICAL);

    // Caso 1: esiste data/ai_chara_play.db non vuoto (size > 0)
    if is_non_empty_file(primary_path) {
        let conn = Connection::open(primary_path)
            .map_err(|e| format!("Impossibile aprire il database {}: {e}", primary_path.display()))?;
        conn.execute_batch("PRAGMA busy_timeout = 5000;")
            .map_err(|e| format!("Errore configurazione timeout database: {e}"))?;
        let user_version: i64 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .map_err(|e| {
                format!(
                    "Il file {} non è un database SQLite valido o è danneggiato: {e}",
                    primary_path.display()
                )
            })?;

        if user_version >= 2 {
            if table_columns(&conn, "story_snapshots")?.is_empty() {
                // Prima apertura con la versione nuova: si salva lo stato di prima, poi si aggiorna.
                crate::backups::create_backup_from(
                    &conn,
                    &portable.backups_dir,
                    crate::backups::BackupReason::Aggiornamento,
                )
                .map_err(|e| {
                    format!("Prima di aggiornare l'archivio serve una copia di sicurezza, ma non è riuscita. Controlla che ci sia spazio libero sul disco e riapri il programma. {e}")
                })?;
            }
            configure_connection(&conn)?;
            init_schema_conn(&conn)?;
            let counts = count_records_conn(&conn)?;
            return Ok((
                conn,
                MigrationReport {
                    status: "ready_v2".to_string(),
                    source_db: None,
                    backup_path: None,
                    migrated_at: None,
                    counts,
                    message: "Archivio SQLite pronto.".to_string(),
                },
            ));
        }

        // Chiude la connessione prima di copiare per il backup preventivo
        drop(conn);
        let backup_path =
            create_unique_backup(&portable.backups_dir, primary_path, "ai_chara_play_v1_backup")?;
        let backup_display = path_to_display_string(&backup_path);

        let mut conn = Connection::open(primary_path)
            .map_err(|e| format!("Impossibile riaprire il database V1 per la migrazione: {e}"))?;
        let report = migrate_v1_connection(&mut conn, LEGACY_DB_PRIMARY, &backup_display)?;
        return Ok((conn, report));
    }

    // Caso 2: ai_chara_play.db assente o 0 byte, mentre esiste project_master.db non vuoto
    if is_non_empty_file(&historical_path) {
        let backup_path = create_unique_backup(
            &portable.backups_dir,
            &historical_path,
            "project_master_v1_backup",
        )?;
        let backup_display = path_to_display_string(&backup_path);

        let migrating_path = portable.data_dir.join("ai_chara_play.db.migrating");
        if migrating_path.exists() {
            let _ = fs::remove_file(&migrating_path);
        }
        remove_sidecars_if_exist(&migrating_path);

        copy_sqlite_with_sidecars(&historical_path, &migrating_path)?;

        let mut mig_conn = Connection::open(&migrating_path)
            .map_err(|e| format!("Impossibile aprire la copia temporanea di migrazione: {e}"))?;
        let report = migrate_v1_connection(&mut mig_conn, LEGACY_DB_HISTORICAL, &backup_display)?;
        mig_conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| format!("Errore consolidamento WAL durante migrazione: {e}"))?;
        drop(mig_conn);

        remove_sidecars_if_exist(&migrating_path);
        remove_sidecars_if_exist(primary_path);
        fs::rename(&migrating_path, primary_path).map_err(|e| {
            format!("Impossibile finalizzare il database migrato ai_chara_play.db: {e}")
        })?;

        let final_conn = Connection::open(primary_path)
            .map_err(|e| format!("Impossibile aprire il database migrato: {e}"))?;
        configure_connection(&final_conn)?;
        return Ok((final_conn, report));
    }

    // Caso 3: nessun DB valido -> crea/inizializza e popola esempi iniziali V1
    remove_sidecars_if_exist(primary_path);
    let mut conn = Connection::open(primary_path)
        .map_err(|e| format!("Impossibile creare il database SQLite locale: {e}"))?;
    configure_connection(&conn)?;
    init_schema_conn(&conn)?;
    seed_if_empty_conn(&mut conn)?;
    conn.execute_batch("PRAGMA user_version = 2;")
        .map_err(|e| format!("Errore impostazione versione schema V2: {e}"))?;
    let counts = count_records_conn(&conn)?;

    Ok((
        conn,
        MigrationReport {
            status: "fresh_seed".to_string(),
            source_db: None,
            backup_path: None,
            migrated_at: None,
            counts,
            message: "Nuovo archivio locale inizializzato con le storie di esempio.".to_string(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("orologio valido")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ai_chara_play_mig_{label}_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn case3_fresh_seed_and_reopen_idempotency() {
        let root = unique_temp_root("fresh");
        let paths = PortablePaths::from_root(root.clone());

        let (conn, rep1) = open_and_migrate(&paths).expect("fresh seed");
        assert_eq!(rep1.status, "fresh_seed");
        assert_eq!(rep1.source_db, None);
        assert_eq!(rep1.backup_path, None);
        assert_eq!(rep1.counts.stories, 2);
        assert_eq!(rep1.counts.messages, 4);
        assert_eq!(rep1.counts.personas, 2);
        assert_eq!(rep1.counts.characters, 3);
        assert_eq!(rep1.counts.scenarios, 2);
        assert_eq!(rep1.counts.lorebook_entries, 3);
        drop(conn);

        // Secondo avvio -> ready_v2 senza backup
        let (_conn2, rep2) = open_and_migrate(&paths).expect("reopen v2");
        assert_eq!(rep2.status, "ready_v2");
        assert_eq!(rep2.backup_path, None);
        assert_eq!(rep2.counts.stories, 2);
        let backups: Vec<_> = fs::read_dir(&paths.backups_dir).unwrap().collect();
        assert!(backups.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn case1_migrates_dirty_v1_ai_chara_play_db_with_backup_and_zero_data_loss() {
        let root = unique_temp_root("dirty_v1");
        let paths = PortablePaths::from_root(root.clone());
        paths.ensure_directories().expect("dirs");

        // Crea un DB V1 parziale e sporco (manca installed_models, mancano alcune colonne, record orfani, NULL e JSON parziale)
        {
            let v1 = Connection::open(&paths.db_path).expect("create v1");
            v1.execute_batch(
                "
                PRAGMA user_version = 0;
                CREATE TABLE preferences (key TEXT PRIMARY KEY, value_json TEXT NOT NULL);
                CREATE TABLE personas (id TEXT PRIMARY KEY, name TEXT, is_default INTEGER);
                CREATE TABLE characters (id TEXT PRIMARY KEY, name TEXT, avatar_accent TEXT, opening_message TEXT);
                CREATE TABLE scenarios (id TEXT PRIMARY KEY, title TEXT, default_style TEXT);
                CREATE TABLE stories (id TEXT PRIMARY KEY, title TEXT, scenario_id TEXT, user_persona_id TEXT, settings_json TEXT, memory_json TEXT);
                CREATE TABLE messages (id TEXT PRIMARY KEY, story_id TEXT, position INTEGER, role TEXT, speaker_id TEXT, speaker_name TEXT, avatar_initials TEXT, avatar_accent TEXT, active_variant INTEGER, variants_json TEXT, timestamp_label TEXT);
                CREATE TABLE lorebook_entries (id TEXT PRIMARY KEY, story_id TEXT, title TEXT, content TEXT);

                INSERT INTO personas(id, name, is_default) VALUES ('p1', 'Luca', 0);
                INSERT INTO characters(id, name, avatar_accent, opening_message) VALUES ('c1', 'Aria', 'NOT_HEX', NULL);
                INSERT INTO scenarios(id, title, default_style) VALUES ('sc1', 'Torre', 'fantasy');
                INSERT INTO stories(id, title, scenario_id, user_persona_id, settings_json, memory_json)
                    VALUES ('st1', NULL, 'sc_missing', 'p_missing', '{\"literary_style\":\"fantasy\"}', NULL);
                INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                    VALUES ('m1', 'st1', 1, 'assistant', 'c1', NULL, NULL, 'bad', 9, '[\"Variante uno\", \"Variante due\"]', NULL);
                INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                    VALUES ('m_dup', 'st1', 1, 'user', 'p1', 'Luca', 'LU', '#112233', 0, '[\"Ciao\"]', '10:00');
                INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                    VALUES ('m_orphan', 'st_ghost', 0, 'user', 'p1', 'Luca', 'LU', '#112233', 0, '[\"Orfano\"]', '09:00');
                INSERT INTO lorebook_entries(id, story_id, title, content) VALUES ('l1', 'st1', 'Nota', NULL);
                INSERT INTO lorebook_entries(id, story_id, title, content) VALUES ('l_orphan', 'st_ghost', 'Orfano', 'x');
                ",
            )
            .expect("populate dirty v1");
        }

        let (conn, rep) = open_and_migrate(&paths).expect("migrate dirty v1");
        assert_eq!(rep.status, "migrated_v1");
        assert_eq!(rep.source_db.as_deref(), Some("ai_chara_play.db"));
        assert!(rep.backup_path.is_some());
        assert_eq!(rep.counts.stories, 1);
        assert_eq!(rep.counts.messages, 2); // orfano pulito, 2 validi conservati
        assert_eq!(rep.counts.lorebook_entries, 1);

        let uv: i64 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(uv, 2);

        let stories = crate::db::list_stories_conn(&conn).expect("list stories");
        assert_eq!(stories[0].title, "Storia senza titolo");
        assert_eq!(stories[0].scenario_id, None);
        assert_eq!(stories[0].user_persona_id, "p1");
        assert_eq!(stories[0].settings.literary_style, "fantasy_epico");
        assert_eq!(stories[0].messages.len(), 2);
        assert_eq!(stories[0].messages[0].variants.len(), 2);
        assert_eq!(stories[0].messages[0].active_variant, 1); // clamped safely
        assert!(crate::db::is_valid_hex_color(&stories[0].messages[0].avatar_accent));
        drop(conn);

        // Secondo avvio -> ready_v2 idempotente
        let (_conn2, rep2) = open_and_migrate(&paths).expect("reopen after migration");
        assert_eq!(rep2.status, "ready_v2");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn case2_migrates_project_master_db_over_zero_byte_placeholder() {
        let root = unique_temp_root("proj_master");
        let paths = PortablePaths::from_root(root.clone());
        paths.ensure_directories().expect("dirs");

        // Segnaposto 0 byte su ai_chara_play.db
        fs::write(&paths.db_path, b"").expect("0 byte placeholder");

        let hist_path = paths.data_dir.join(LEGACY_DB_HISTORICAL);
        {
            let mut v1 = Connection::open(&hist_path).expect("create project_master");
            init_schema_conn(&v1).expect("v1 schema");
            seed_if_empty_conn(&mut v1).expect("v1 seed");
            v1.execute(
                "INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
                 VALUES ('p_custom', 'Vittorio', '', '', '', 'VI', '#8E8578', 0, '2026-01-01T00:00:00Z')",
                [],
            )
            .expect("insert custom");
        }

        let hist_bytes_before = fs::read(&hist_path).expect("read hist");
        let (conn, rep) = open_and_migrate(&paths).expect("migrate project_master");
        assert_eq!(rep.status, "migrated_v1");
        assert_eq!(rep.source_db.as_deref(), Some("project_master.db"));
        assert!(rep.backup_path.is_some());
        assert_eq!(rep.counts.personas, 3);
        assert_eq!(rep.counts.stories, 2);
        drop(conn);

        // project_master.db originale intatto
        let hist_bytes_after = fs::read(&hist_path).expect("read hist after");
        assert_eq!(hist_bytes_before, hist_bytes_after);

        // Secondo avvio usa ai_chara_play.db (ready_v2)
        let (_conn2, rep2) = open_and_migrate(&paths).expect("reopen");
        assert_eq!(rep2.status, "ready_v2");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_db_returns_error_without_overwriting_existing_file() {
        let root = unique_temp_root("corrupt");
        let paths = PortablePaths::from_root(root.clone());
        paths.ensure_directories().expect("dirs");

        let garbage = b"questo non e un file sqlite valido";
        fs::write(&paths.db_path, garbage).expect("write garbage");

        let err = open_and_migrate(&paths).err().expect("must fail on corrupt db");
        assert!(!err.is_empty());
        assert_eq!(fs::read(&paths.db_path).expect("read after"), garbage);

        let _ = fs::remove_dir_all(&root);
    }
}
