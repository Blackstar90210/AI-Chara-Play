//! Cronologia sicura della storia: memoria legata ai turni, ritorno indietro annullabile,
//! testi parziali conservati e aggiornamenti del Regista che non sovrascrivono mai l'utente.
//!
//! Regole:
//! - ogni messaggio ha una fotografia della memoria «prima» (`variant_index = -1`);
//! - ogni variante dell'ultimo messaggio ha una fotografia della memoria «dopo»;
//! - le voci di Lorebook nate da un messaggio sono visibili solo finché quel messaggio
//!   (con quella variante) fa parte della storia, salvo che l'utente le abbia corrette.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::{
    get_message_by_id_conn, get_story_by_id_conn, load_story_lorebook_conn, new_id,
    parse_story_memory_lossy, parse_story_settings_lossy, parse_string_vec_lossy, utc_now_iso,
    DatabaseManager, LorebookEntry, LorebookInput, Message, Story, StoryMemory,
};

/// Indice convenzionale della fotografia «prima del messaggio».
const BEFORE: i64 = -1;

/// Punto della storia da cui il Regista ha iniziato a ragionare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectorBase {
    pub message_id: Option<String>,
    pub variant_index: usize,
    pub memory: StoryMemory,
}

impl DirectorBase {
    pub fn from_story(story: &Story) -> Self {
        let last = story.messages.iter().rev().find(|m| {
            m.variants
                .get(m.active_variant)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
        });
        Self {
            message_id: last.map(|m| m.id.clone()),
            variant_index: last.map(|m| m.active_variant).unwrap_or(0),
            memory: story.memory.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DirectorApplyOutcome {
    pub memory: Option<StoryMemory>,
    pub lore: Option<LorebookEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RewindResult {
    pub story: Story,
    pub removed_messages: usize,
    pub removed_memories: usize,
    pub memory_restored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TrashedMessage {
    id: String,
    position: i64,
    role: String,
    speaker_id: String,
    speaker_name: String,
    avatar_initials: String,
    avatar_accent: String,
    active_variant: i64,
    variants_json: String,
    timestamp_label: String,
    interrupted_json: String,
    event_title: String,
}

fn sql<T>(res: rusqlite::Result<T>, what: &str) -> Result<T, String> {
    res.map_err(|e| format!("Errore {what}: {e}"))
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = sql(
        conn.prepare(&format!("PRAGMA table_info({table});")),
        "ispezione archivio",
    )?;
    let names = sql(
        stmt.query_map([], |r| r.get::<_, String>(1)),
        "lettura colonne archivio",
    )?;
    for name in names {
        if sql(name, "colonna archivio")? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Aggiunge (senza toccare i dati esistenti) colonne, tabelle e trigger della cronologia sicura.
pub fn ensure_history_schema(conn: &Connection) -> Result<(), String> {
    for (table, column, def) in [
        ("messages", "interrupted_json", "TEXT NOT NULL DEFAULT '[]'"),
        ("messages", "event_title", "TEXT NOT NULL DEFAULT ''"),
        ("lorebook_entries", "origin_message_id", "TEXT"),
        ("lorebook_entries", "origin_variant", "INTEGER"),
    ] {
        if !has_column(conn, table, column)? {
            sql(
                conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {def};")),
                "aggiornamento archivio",
            )?;
        }
    }
    sql(
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS story_snapshots (
                message_id TEXT NOT NULL,
                variant_index INTEGER NOT NULL,
                story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
                memory_json TEXT NOT NULL,
                PRIMARY KEY (message_id, variant_index)
            );
            CREATE INDEX IF NOT EXISTS idx_snapshots_story ON story_snapshots(story_id);

            CREATE TABLE IF NOT EXISTS rewind_trash (
                story_id TEXT PRIMARY KEY REFERENCES stories(id) ON DELETE CASCADE,
                last_message_id TEXT NOT NULL,
                memory_json TEXT NOT NULL,
                messages_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TRIGGER IF NOT EXISTS trg_snapshot_before_message
            AFTER INSERT ON messages BEGIN
                INSERT OR IGNORE INTO story_snapshots(message_id, variant_index, story_id, memory_json)
                SELECT NEW.id, -1, NEW.story_id, memory_json FROM stories WHERE id = NEW.story_id;
            END;

            CREATE TRIGGER IF NOT EXISTS trg_snapshot_after_memory
            AFTER UPDATE OF memory_json ON stories BEGIN
                INSERT OR REPLACE INTO story_snapshots(message_id, variant_index, story_id, memory_json)
                SELECT m.id, m.active_variant, NEW.id, NEW.memory_json
                FROM messages m WHERE m.story_id = NEW.id
                ORDER BY m.position DESC, m.rowid DESC LIMIT 1;
            END;
            ",
        ),
        "preparazione cronologia sicura",
    )
}

/// Ripulisce i resti di una chiusura improvvisa: risposte vuote mai arrivate, varianti vuote,
/// ritorni indietro non più annullabili.
pub fn cleanup_after_restart(conn: &mut Connection) -> Result<usize, String> {
    let tx = sql(conn.transaction(), "avvio pulizia archivio")?;
    let rows: Vec<(String, String, i64, String, String)> = {
        let mut stmt = sql(
            tx.prepare(
                "SELECT id, story_id, active_variant, variants_json, interrupted_json FROM messages
                 WHERE role = 'assistant' AND (variants_json LIKE '%\"\"%' OR variants_json = '[]')",
            ),
            "ricerca risposte vuote",
        )?;
        let mapped = sql(
            stmt.query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            }),
            "lettura risposte vuote",
        )?;
        sql(mapped.collect::<rusqlite::Result<Vec<_>>>(), "righe risposte vuote")?
    };

    let mut cleaned = 0usize;
    for (id, story_id, active, variants_raw, interrupted_raw) in rows {
        let Ok(variants) = serde_json::from_str::<Vec<String>>(&variants_raw) else {
            continue;
        };
        let interrupted = parse_interrupted(&interrupted_raw);
        let kept: Vec<usize> = (0..variants.len())
            .filter(|i| !variants[*i].trim().is_empty())
            .collect();
        if kept.len() == variants.len() {
            continue;
        }
        cleaned += 1;
        if kept.is_empty() {
            sql(
                tx.execute("DELETE FROM messages WHERE id = ?1", params![id]),
                "rimozione risposta vuota",
            )?;
            continue;
        }
        let new_variants: Vec<&String> = kept.iter().map(|i| &variants[*i]).collect();
        let new_active = kept
            .iter()
            .position(|i| *i as i64 == active)
            .unwrap_or(kept.len() - 1);
        let new_interrupted: Vec<usize> = kept
            .iter()
            .enumerate()
            .filter(|(_, old)| interrupted.contains(old))
            .map(|(new, _)| new)
            .collect();
        sql(
            tx.execute(
                "UPDATE messages SET variants_json = ?1, active_variant = ?2, interrupted_json = ?3 WHERE id = ?4",
                params![to_json(&new_variants)?, new_active as i64, to_json(&new_interrupted)?, id],
            ),
            "riparazione varianti",
        )?;
        // Una riscrittura mai arrivata aveva riportato la memoria indietro: torna quella della versione rimasta.
        if kept[new_active] as i64 != active
            && last_message_id(&tx, &story_id)?.as_deref() == Some(id.as_str())
        {
            if let Some(memory) = snapshot(&tx, &id, kept[new_active] as i64)? {
                restore_memory(&tx, &story_id, &memory)?;
            }
        }
    }

    sql(tx.execute("DELETE FROM rewind_trash", []), "pulizia ritorni indietro")?;
    purge_orphans(&tx, None)?;
    sql(tx.commit(), "conferma pulizia archivio")?;
    Ok(cleaned)
}

/// Elimina ricordi e fotografie di messaggi che non esistono più.
fn purge_orphans(conn: &Connection, story_id: Option<&str>) -> Result<(), String> {
    sql(
        conn.execute(
            "DELETE FROM lorebook_entries
             WHERE origin_message_id IS NOT NULL AND origin_variant IS NOT NULL
               AND (?1 IS NULL OR story_id = ?1)
               AND origin_message_id NOT IN (SELECT id FROM messages)",
            params![story_id],
        ),
        "pulizia ricordi",
    )?;
    sql(
        conn.execute(
            "DELETE FROM story_snapshots
             WHERE (?1 IS NULL OR story_id = ?1) AND message_id NOT IN (SELECT id FROM messages)",
            params![story_id],
        ),
        "pulizia fotografie memoria",
    )?;
    Ok(())
}

fn to_json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| format!("Errore serializzazione: {e}"))
}

pub fn parse_interrupted(raw: &str) -> Vec<usize> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn last_message_id(conn: &Connection, story_id: &str) -> Result<Option<String>, String> {
    sql(
        conn.query_row(
            "SELECT id FROM messages WHERE story_id = ?1 ORDER BY position DESC, rowid DESC LIMIT 1",
            params![story_id],
            |r| r.get(0),
        )
        .optional(),
        "ricerca ultimo messaggio",
    )
}

fn snapshot(conn: &Connection, message_id: &str, variant: i64) -> Result<Option<String>, String> {
    sql(
        conn.query_row(
            "SELECT memory_json FROM story_snapshots WHERE message_id = ?1 AND variant_index = ?2",
            params![message_id, variant],
            |r| r.get(0),
        )
        .optional(),
        "lettura fotografia memoria",
    )
}

/// Riporta la memoria a una fotografia, a meno che l'utente non l'abbia bloccata.
fn restore_memory(conn: &Connection, story_id: &str, memory_json: &str) -> Result<bool, String> {
    let current: String = sql(
        conn.query_row(
            "SELECT memory_json FROM stories WHERE id = ?1",
            params![story_id],
            |r| r.get(0),
        ),
        "lettura memoria",
    )?;
    if parse_story_memory_lossy(&current).locked_by_user {
        return Ok(false);
    }
    let mut mem = parse_story_memory_lossy(memory_json);
    mem.locked_by_user = false;
    sql(
        conn.execute(
            "UPDATE stories SET memory_json = ?1 WHERE id = ?2",
            params![to_json(&mem)?, story_id],
        ),
        "ripristino memoria",
    )?;
    Ok(true)
}

fn touch_story(conn: &Connection, story_id: &str) -> Result<(), String> {
    sql(
        conn.execute(
            "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
            params![utc_now_iso(), story_id],
        ),
        "aggiornamento data storia",
    )?;
    Ok(())
}

fn interrupted_of(conn: &Connection, message_id: &str) -> Result<Vec<usize>, String> {
    let raw: String = sql(
        conn.query_row(
            "SELECT interrupted_json FROM messages WHERE id = ?1",
            params![message_id],
            |r| r.get(0),
        ),
        "lettura stato messaggio",
    )?;
    Ok(parse_interrupted(&raw))
}

/// Un testo corretto dall'utente è considerato completo.
pub fn mark_variant_complete(conn: &Connection, message_id: &str, variant: usize) -> Result<(), String> {
    let mut flags = interrupted_of(conn, message_id)?;
    flags.retain(|i| *i != variant);
    sql(
        conn.execute(
            "UPDATE messages SET interrupted_json = ?1 WHERE id = ?2",
            params![to_json(&flags)?, message_id],
        ),
        "aggiornamento stato messaggio",
    )?;
    Ok(())
}

/// Una correzione scritta dall'utente vale anche se poi fa riscrivere l'ultima risposta.
pub fn keep_user_memory_on_rewrite(conn: &Connection, story_id: &str, memory_json: &str) -> Result<(), String> {
    if let Some(last) = last_message_id(conn, story_id)? {
        sql(
            conn.execute(
                "UPDATE story_snapshots SET memory_json = ?1 WHERE message_id = ?2",
                params![memory_json, last],
            ),
            "conservazione memoria dell'utente",
        )?;
    }
    Ok(())
}

fn save_variants(conn: &Connection, story_id: &str, msg: &Message, interrupted: &[usize]) -> Result<(), String> {
    sql(
        conn.execute(
            "UPDATE messages SET variants_json = ?1, active_variant = ?2, interrupted_json = ?3
             WHERE id = ?4 AND story_id = ?5",
            params![
                to_json(&msg.variants)?,
                msg.active_variant as i64,
                to_json(&interrupted)?,
                msg.id,
                story_id
            ],
        ),
        "salvataggio messaggio",
    )?;
    Ok(())
}

fn require_message(conn: &Connection, story_id: &str, message_id: &str) -> Result<Message, String> {
    get_message_by_id_conn(conn, story_id, message_id)?
        .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())
}

/// Elenco leggero delle storie: impostazioni, numero di messaggi e solo l'ultimo messaggio.
pub fn list_story_cards_conn(conn: &Connection) -> Result<Vec<Story>, String> {
    let mut stmt = sql(
        conn.prepare(
            "SELECT s.id, COALESCE(s.title, 'Storia senza titolo'), s.scenario_id, COALESCE(s.user_persona_id, ''),
                    COALESCE(s.active_character_ids_json, '[]'), COALESCE(s.settings_json, '{}'), COALESCE(s.updated_at, ''),
                    (SELECT COUNT(*) FROM messages m WHERE m.story_id = s.id),
                    (SELECT m.id FROM messages m WHERE m.story_id = s.id ORDER BY m.position DESC, m.rowid DESC LIMIT 1)
             FROM stories s ORDER BY s.updated_at DESC, s.rowid DESC",
        ),
        "elenco storie",
    )?;
    let rows = sql(
        stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, Option<String>>(8)?,
            ))
        }),
        "lettura elenco storie",
    )?;
    let mut out = Vec::new();
    for row in rows {
        let (id, title, scenario_id, user_persona_id, active, settings, updated_at, count, last) =
            sql(row, "riga elenco storie")?;
        let messages = match last {
            Some(mid) => get_message_by_id_conn(conn, &id, &mid)?
                .map(|mut m| {
                    let text = m.variants.get(m.active_variant).cloned().unwrap_or_default();
                    m.variants = vec![text];
                    m.active_variant = 0;
                    vec![m]
                })
                .unwrap_or_default(),
            None => Vec::new(),
        };
        out.push(Story {
            id,
            title,
            updated_at,
            scenario_id,
            user_persona_id,
            active_character_ids: parse_string_vec_lossy(&active),
            settings: parse_story_settings_lossy(&settings),
            memory: StoryMemory::default(),
            lorebook: Vec::new(),
            messages,
            message_count: count.max(0) as usize,
        });
    }
    Ok(out)
}

impl DatabaseManager {
    pub fn list_story_cards(&self) -> Result<Vec<Story>, String> {
        self.with_conn(|c| list_story_cards_conn(c))
    }

    /// Salva il testo di una variante segnando se è rimasto a metà. Usato anche durante la scrittura,
    /// così una chiusura improvvisa non fa perdere ciò che si è già letto.
    pub fn save_variant_progress(
        &self,
        story_id: &str,
        message_id: &str,
        variant_index: usize,
        content: &str,
        interrupted: bool,
    ) -> Result<(), String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio salvataggio testo")?;
            let mut msg = require_message(&tx, story_id, message_id)?;
            if variant_index >= msg.variants.len() {
                return Err("Indice variante non valido.".to_string());
            }
            msg.variants[variant_index] = content.to_string();
            let mut flags = interrupted_of(&tx, message_id)?;
            flags.retain(|i| *i != variant_index);
            if interrupted {
                flags.push(variant_index);
            }
            save_variants(&tx, story_id, &msg, &flags)?;
            touch_story(&tx, story_id)?;
            sql(tx.commit(), "conferma salvataggio testo")
        })
    }

    pub fn set_message_event_title(&self, message_id: &str, title: &str) -> Result<(), String> {
        self.with_conn(|conn| {
            sql(
                conn.execute(
                    "UPDATE messages SET event_title = ?1 WHERE id = ?2",
                    params![title, message_id],
                ),
                "salvataggio colpo di scena",
            )?;
            Ok(())
        })
    }

    /// Prepara una nuova versione di un messaggio. Se è l'ultimo della storia, la memoria torna
    /// a com'era prima di quel messaggio, così la nuova versione non eredita fatti scartati.
    /// Restituisce il messaggio aggiornato e l'indice della versione precedente.
    pub fn begin_message_regeneration(
        &self,
        story_id: &str,
        message_id: &str,
    ) -> Result<(Message, usize), String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio riscrittura")?;
            let mut msg = require_message(&tx, story_id, message_id)?;
            let previous = msg.active_variant;
            msg.variants.push(String::new());
            msg.active_variant = msg.variants.len() - 1;
            let mut flags = interrupted_of(&tx, message_id)?;
            flags.push(msg.active_variant);
            if last_message_id(&tx, story_id)?.as_deref() == Some(message_id) {
                if let Some(before) = snapshot(&tx, message_id, BEFORE)? {
                    // Conserva la memoria della versione attuale prima di cambiarla.
                    sql(
                        tx.execute(
                            "INSERT OR IGNORE INTO story_snapshots(message_id, variant_index, story_id, memory_json)
                             SELECT ?1, ?2, id, memory_json FROM stories WHERE id = ?3",
                            params![message_id, previous as i64, story_id],
                        ),
                        "conservazione memoria",
                    )?;
                    save_variants(&tx, story_id, &msg, &flags)?;
                    restore_memory(&tx, story_id, &before)?;
                }
            }
            save_variants(&tx, story_id, &msg, &flags)?;
            touch_story(&tx, story_id)?;
            sql(tx.commit(), "conferma riscrittura")?;
            Ok((msg, previous))
        })
    }

    /// La riscrittura non ha prodotto testo: toglie la versione vuota e torna a quella precedente.
    pub fn discard_empty_regeneration(
        &self,
        story_id: &str,
        message_id: &str,
        variant_index: usize,
        previous: usize,
    ) -> Result<(), String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio annullamento riscrittura")?;
            let mut msg = require_message(&tx, story_id, message_id)?;
            if variant_index + 1 != msg.variants.len()
                || !msg.variants[variant_index].trim().is_empty()
                || previous >= variant_index
            {
                return Ok(());
            }
            msg.variants.pop();
            msg.active_variant = previous;
            let mut flags = interrupted_of(&tx, message_id)?;
            flags.retain(|i| *i != variant_index);
            save_variants(&tx, story_id, &msg, &flags)?;
            sql(
                tx.execute(
                    "DELETE FROM story_snapshots WHERE message_id = ?1 AND variant_index = ?2",
                    params![message_id, variant_index as i64],
                ),
                "pulizia fotografia memoria",
            )?;
            if last_message_id(&tx, story_id)?.as_deref() == Some(message_id) {
                if let Some(after) = snapshot(&tx, message_id, previous as i64)? {
                    restore_memory(&tx, story_id, &after)?;
                }
            }
            sql(tx.commit(), "conferma annullamento riscrittura")
        })
    }

    /// Cambia versione di un messaggio; se è l'ultimo, la memoria segue la versione scelta.
    pub fn switch_message_variant(
        &self,
        story_id: &str,
        message_id: &str,
        variant_index: usize,
    ) -> Result<Message, String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio cambio versione")?;
            let mut msg = require_message(&tx, story_id, message_id)?;
            if variant_index >= msg.variants.len() {
                return Err("Indice variante non valido.".to_string());
            }
            if variant_index == msg.active_variant {
                return Ok(msg);
            }
            let is_last = last_message_id(&tx, story_id)?.as_deref() == Some(message_id);
            if is_last {
                sql(
                    tx.execute(
                        "INSERT OR REPLACE INTO story_snapshots(message_id, variant_index, story_id, memory_json)
                         SELECT ?1, ?2, id, memory_json FROM stories WHERE id = ?3",
                        params![message_id, msg.active_variant as i64, story_id],
                    ),
                    "conservazione memoria",
                )?;
            }
            msg.active_variant = variant_index;
            sql(
                tx.execute(
                    "UPDATE messages SET active_variant = ?1 WHERE id = ?2 AND story_id = ?3",
                    params![variant_index as i64, message_id, story_id],
                ),
                "cambio versione",
            )?;
            if is_last {
                let target = match snapshot(&tx, message_id, variant_index as i64)? {
                    Some(after) => Some(after),
                    None => snapshot(&tx, message_id, BEFORE)?,
                };
                if let Some(memory) = target {
                    restore_memory(&tx, story_id, &memory)?;
                }
            }
            let msg = require_message(&tx, story_id, message_id)?;
            sql(tx.commit(), "conferma cambio versione")?;
            Ok(msg)
        })
    }

    /// Memoria com'era prima di un messaggio (per riscriverne uno in mezzo alla storia).
    pub fn memory_before_message(&self, message_id: &str) -> Result<Option<StoryMemory>, String> {
        self.with_conn(|conn| {
            Ok(snapshot(conn, message_id, BEFORE)?.map(|raw| parse_story_memory_lossy(&raw)))
        })
    }

    /// Torna a un punto della storia: messaggi, memoria e ricordi tornano insieme a quel momento.
    pub fn rewind_story_full(
        &self,
        story_id: &str,
        to_message_id: &str,
    ) -> Result<RewindResult, String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio ritorno indietro")?;
            let before = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;
            let target = before
                .messages
                .iter()
                .position(|m| m.id == to_message_id)
                .ok_or_else(|| {
                    "Messaggio di destinazione non trovato in questa storia.".to_string()
                })?;
            let removed: Vec<String> =
                before.messages[target + 1..].iter().map(|m| m.id.clone()).collect();
            if removed.is_empty() {
                return Ok(RewindResult {
                    story: before,
                    removed_messages: 0,
                    removed_memories: 0,
                    memory_restored: false,
                });
            }

            // Un ritorno indietro precedente non è più annullabile: libera i suoi resti.
            sql(
                tx.execute("DELETE FROM rewind_trash WHERE story_id = ?1", params![story_id]),
                "pulizia ritorno precedente",
            )?;
            purge_orphans(&tx, Some(story_id))?;

            let memory_json: String = sql(
                tx.query_row(
                    "SELECT memory_json FROM stories WHERE id = ?1",
                    params![story_id],
                    |r| r.get(0),
                ),
                "lettura memoria",
            )?;
            let mut trashed = Vec::with_capacity(removed.len());
            for id in &removed {
                trashed.push(sql(
                    tx.query_row(
                        "SELECT id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent,
                                active_variant, variants_json, timestamp_label, interrupted_json, event_title
                         FROM messages WHERE id = ?1",
                        params![id],
                        |r| {
                            Ok(TrashedMessage {
                                id: r.get(0)?,
                                position: r.get(1)?,
                                role: r.get(2)?,
                                speaker_id: r.get(3)?,
                                speaker_name: r.get(4)?,
                                avatar_initials: r.get(5)?,
                                avatar_accent: r.get(6)?,
                                active_variant: r.get(7)?,
                                variants_json: r.get(8)?,
                                timestamp_label: r.get(9)?,
                                interrupted_json: r.get(10)?,
                                event_title: r.get(11)?,
                            })
                        },
                    ),
                    "lettura messaggio da mettere da parte",
                )?);
            }
            sql(
                tx.execute(
                    "INSERT INTO rewind_trash(story_id, last_message_id, memory_json, messages_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![story_id, to_message_id, memory_json, to_json(&trashed)?, utc_now_iso()],
                ),
                "messa da parte dei messaggi",
            )?;

            let memory_then = snapshot(&tx, &removed[0], BEFORE)?;
            for id in &removed {
                sql(
                    tx.execute("DELETE FROM messages WHERE id = ?1", params![id]),
                    "ritorno indietro",
                )?;
            }
            let memory_restored = match memory_then {
                Some(raw) => restore_memory(&tx, story_id, &raw)?,
                None => false,
            };
            touch_story(&tx, story_id)?;
            let story = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata dopo il ritorno indietro.".to_string())?;
            sql(tx.commit(), "conferma ritorno indietro")?;
            Ok(RewindResult {
                removed_messages: removed.len(),
                removed_memories: before.lorebook.len().saturating_sub(story.lorebook.len()),
                memory_restored,
                story,
            })
        })
    }

    /// Annulla l'ultimo «Torna qui», se nel frattempo la storia non è proseguita.
    pub fn undo_rewind(&self, story_id: &str) -> Result<Story, String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio annullamento")?;
            let row: Option<(String, String, String)> = sql(
                tx.query_row(
                    "SELECT last_message_id, memory_json, messages_json FROM rewind_trash WHERE story_id = ?1",
                    params![story_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional(),
                "lettura ritorno da annullare",
            )?;
            let Some((last_id, memory_json, messages_json)) = row else {
                return Err("Non c'è nessun ritorno indietro da annullare.".to_string());
            };
            if last_message_id(&tx, story_id)?.as_deref() != Some(last_id.as_str()) {
                return Err(
                    "La storia è già proseguita: il ritorno indietro non si può più annullare."
                        .to_string(),
                );
            }
            let messages: Vec<TrashedMessage> = serde_json::from_str(&messages_json)
                .map_err(|e| format!("Errore lettura messaggi da ripristinare: {e}"))?;
            for m in &messages {
                sql(
                    tx.execute(
                        "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials,
                                              avatar_accent, active_variant, variants_json, timestamp_label, interrupted_json, event_title)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![
                            m.id, story_id, m.position, m.role, m.speaker_id, m.speaker_name,
                            m.avatar_initials, m.avatar_accent, m.active_variant, m.variants_json,
                            m.timestamp_label, m.interrupted_json, m.event_title
                        ],
                    ),
                    "ripristino messaggio",
                )?;
            }
            sql(
                tx.execute(
                    "UPDATE stories SET memory_json = ?1, updated_at = ?2 WHERE id = ?3",
                    params![memory_json, utc_now_iso(), story_id],
                ),
                "ripristino memoria",
            )?;
            sql(
                tx.execute("DELETE FROM rewind_trash WHERE story_id = ?1", params![story_id]),
                "chiusura annullamento",
            )?;
            let story = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;
            sql(tx.commit(), "conferma annullamento")?;
            Ok(story)
        })
    }

    /// Applica il lavoro del Regista solo se la storia è ancora quella che aveva letto:
    /// il messaggio di partenza deve esserci ancora e l'utente non deve aver toccato la memoria.
    pub fn apply_director_result(
        &self,
        story_id: &str,
        base: &DirectorBase,
        summary: &str,
        director_notes: &str,
        lore: Option<LorebookInput>,
    ) -> Result<DirectorApplyOutcome, String> {
        self.with_conn(|conn| {
            let tx = sql(conn.transaction(), "avvio aggiornamento Regista")?;
            let mut out = DirectorApplyOutcome::default();
            let Some(story) = get_story_by_id_conn(&tx, story_id)? else {
                return Ok(out);
            };
            let base_pos = match base.message_id.as_deref() {
                Some(id) => match story.messages.iter().position(|m| m.id == id) {
                    Some(pos) if story.messages[pos].active_variant == base.variant_index => Some(pos),
                    _ => return Ok(out),
                },
                None => None,
            };

            if story.memory == base.memory && !story.memory.locked_by_user {
                let next = StoryMemory {
                    summary: summary.trim().to_string(),
                    director_notes: director_notes.trim().to_string(),
                    locked_by_user: false,
                    updated_at: utc_now_iso(),
                    seen_until: base.message_id.clone().or(story.memory.seen_until.clone()),
                };
                let raw = to_json(&next)?;
                sql(
                    tx.execute(
                        "UPDATE stories SET memory_json = ?1, updated_at = ?2 WHERE id = ?3",
                        params![raw, next.updated_at, story_id],
                    ),
                    "aggiornamento memoria Regista",
                )?;
                if let Some(pos) = base_pos {
                    // Il risultato riguarda il messaggio di partenza anche se la storia è già andata avanti.
                    sql(
                        tx.execute(
                            "INSERT OR REPLACE INTO story_snapshots(message_id, variant_index, story_id, memory_json)
                             VALUES (?1, ?2, ?3, ?4)",
                            params![story.messages[pos].id, base.variant_index as i64, story_id, raw],
                        ),
                        "fotografia memoria",
                    )?;
                    for later in &story.messages[pos + 1..] {
                        sql(
                            tx.execute(
                                "UPDATE story_snapshots SET memory_json = ?1 WHERE message_id = ?2 AND variant_index = -1",
                                params![raw, later.id],
                            ),
                            "fotografia memoria successiva",
                        )?;
                    }
                }
                out.memory = Some(next);
            }

            if let Some(input) = lore {
                let origin = base
                    .message_id
                    .as_deref()
                    .map(|id| (id.to_string(), base.variant_index));
                out.lore = Some(insert_lore_conn(&tx, story_id, input, origin)?);
            }
            sql(tx.commit(), "conferma aggiornamento Regista")?;
            Ok(out)
        })
    }

    /// Crea un ricordo nato da un preciso messaggio: sparisce se si torna indietro oltre quel punto.
    pub fn create_lore_from_message(
        &self,
        story_id: &str,
        input: LorebookInput,
        message_id: &str,
    ) -> Result<LorebookEntry, String> {
        self.with_conn(|conn| {
            let msg = require_message(conn, story_id, message_id)?;
            insert_lore_conn(conn, story_id, input, Some((msg.id, msg.active_variant)))
        })
    }

    pub fn cleanup_after_restart(&self) -> Result<usize, String> {
        self.with_conn(cleanup_after_restart)
    }
}

fn insert_lore_conn(
    conn: &Connection,
    story_id: &str,
    input: LorebookInput,
    origin: Option<(String, usize)>,
) -> Result<LorebookEntry, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("Il titolo della voce Lorebook è obbligatorio.".to_string());
    }
    if title.chars().count() > 160 {
        return Err("Il titolo della voce Lorebook non può superare 160 caratteri.".to_string());
    }
    let keywords: Vec<String> = input
        .keywords
        .iter()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();
    let id = new_id("lore");
    let (origin_id, origin_variant) = match origin {
        Some((mid, variant)) => (Some(mid), Some(variant as i64)),
        None => (None, None),
    };
    sql(
        conn.execute(
            "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active, origin_message_id, origin_variant)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                story_id,
                title,
                to_json(&keywords)?,
                input.content.trim(),
                input.enabled as i64,
                input.always_active as i64,
                origin_id,
                origin_variant
            ],
        ),
        "creazione voce Lorebook",
    )?;
    load_story_lorebook_conn(conn, story_id)?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| "Voce Lorebook appena creata non trovata.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{configure_connection, init_schema_conn, seed_if_empty_conn, MemoryUpdateInput};

    const STORY: &str = "story_venezia_01";

    fn db() -> DatabaseManager {
        let mut conn = Connection::open_in_memory().unwrap();
        configure_connection(&conn).unwrap();
        init_schema_conn(&conn).unwrap();
        seed_if_empty_conn(&mut conn).unwrap();
        DatabaseManager::from_connection(conn)
    }

    fn say(db: &DatabaseManager, role: &str, text: &str) -> Message {
        db.append_message(STORY, role, "x", "Elena", "E", "#D4A359", text).unwrap()
    }

    fn lore(title: &str) -> LorebookInput {
        LorebookInput {
            title: title.to_string(),
            keywords: vec![],
            content: "x".to_string(),
            enabled: true,
            always_active: false,
        }
    }

    fn director(db: &DatabaseManager, summary: &str, title: Option<&str>) -> DirectorApplyOutcome {
        let base = DirectorBase::from_story(&db.get_story(STORY).unwrap());
        db.apply_director_result(STORY, &base, summary, "note", title.map(lore)).unwrap()
    }

    #[test]
    fn rewind_restores_memory_and_lore_and_can_be_undone() {
        let db = db();
        let start = db.get_story(STORY).unwrap();
        say(&db, "user", "Prima domanda");
        let kept = say(&db, "assistant", "Prima risposta");
        director(&db, "Elena possiede il diario.", None);
        say(&db, "user", "Lo bruci?");
        say(&db, "assistant", "Elena brucia il diario.");
        director(&db, "Elena ha bruciato il diario.", Some("Diario bruciato"));
        let full = db.get_story(STORY).unwrap();
        assert_eq!(full.lorebook.len(), start.lorebook.len() + 1);

        let res = db.rewind_story_full(STORY, &kept.id).unwrap();
        assert_eq!((res.removed_messages, res.removed_memories), (2, 1));
        assert!(res.memory_restored);
        assert_eq!(res.story.memory.summary, "Elena possiede il diario.");
        assert_eq!(res.story.lorebook, start.lorebook);

        let undone = db.undo_rewind(STORY).unwrap();
        assert_eq!(undone.messages, full.messages);
        assert_eq!(undone.memory, full.memory);
        assert_eq!(undone.lorebook, full.lorebook);
        assert!(db.undo_rewind(STORY).is_err());
    }

    #[test]
    fn rewind_cannot_be_undone_after_the_story_moves_on() {
        let db = db();
        let kept = say(&db, "assistant", "Uno");
        say(&db, "user", "Due");
        db.rewind_story_full(STORY, &kept.id).unwrap();
        say(&db, "user", "Altra strada");
        assert!(db.undo_rewind(STORY).is_err());
    }

    #[test]
    fn locked_memory_and_user_lore_survive_rewind() {
        let db = db();
        let kept = say(&db, "assistant", "Uno");
        say(&db, "user", "Due");
        db.create_lorebook_entry(STORY, lore("Scritto da me")).unwrap();
        db.update_memory(STORY, MemoryUpdateInput {
            summary: "Decido io.".into(),
            director_notes: String::new(),
            locked_by_user: Some(true),
        }).unwrap();
        let res = db.rewind_story_full(STORY, &kept.id).unwrap();
        assert!(!res.memory_restored);
        assert_eq!(res.story.memory.summary, "Decido io.");
        assert!(res.story.lorebook.iter().any(|e| e.title == "Scritto da me"));
    }

    #[test]
    fn director_never_overwrites_a_user_correction_or_a_changed_story() {
        let db = db();
        let msg = say(&db, "assistant", "Uno");
        let base = DirectorBase::from_story(&db.get_story(STORY).unwrap());
        db.update_memory(STORY, MemoryUpdateInput {
            summary: "Correzione mia.".into(),
            director_notes: String::new(),
            locked_by_user: None,
        }).unwrap();
        let out = db.apply_director_result(STORY, &base, "Vecchio", "n", None).unwrap();
        assert!(out.memory.is_none());
        let memory = db.get_story(STORY).unwrap().memory;
        assert_eq!(memory.summary, "Correzione mia.");
        assert_eq!(memory.seen_until.as_deref(), Some(msg.id.as_str()));

        let base = DirectorBase::from_story(&db.get_story(STORY).unwrap());
        db.begin_message_regeneration(STORY, &msg.id).unwrap();
        let out = db.apply_director_result(STORY, &base, "Vecchio", "n", Some(lore("Falso"))).unwrap();
        assert!(out.memory.is_none() && out.lore.is_none());
    }

    #[test]
    fn late_director_result_reaches_the_right_turn() {
        let db = db();
        let first = say(&db, "assistant", "Uno");
        let base = DirectorBase::from_story(&db.get_story(STORY).unwrap());
        say(&db, "user", "Due");
        db.apply_director_result(STORY, &base, "Fatto del turno uno.", "n", None).unwrap();
        say(&db, "assistant", "Tre");
        director(&db, "Fatto del turno tre.", None);
        let res = db.rewind_story_full(STORY, &first.id).unwrap();
        assert_eq!(res.story.memory.summary, "Fatto del turno uno.");
    }

    #[test]
    fn regeneration_and_variant_switch_carry_their_own_memory() {
        let db = db();
        say(&db, "user", "Domanda");
        director(&db, "Prima.", None);
        let msg = say(&db, "assistant", "Versione A");
        director(&db, "Memoria A.", Some("Solo in A"));

        let (updated, previous) = db.begin_message_regeneration(STORY, &msg.id).unwrap();
        assert_eq!((updated.active_variant, previous), (1, 0));
        let story = db.get_story(STORY).unwrap();
        assert_eq!(story.memory.summary, "Prima.");
        assert!(!story.lorebook.iter().any(|e| e.title == "Solo in A"));

        db.save_variant_progress(STORY, &msg.id, 1, "Versione B", false).unwrap();
        director(&db, "Memoria B.", None);
        db.switch_message_variant(STORY, &msg.id, 0).unwrap();
        let story = db.get_story(STORY).unwrap();
        assert_eq!(story.memory.summary, "Memoria A.");
        assert!(story.lorebook.iter().any(|e| e.title == "Solo in A"));
        db.switch_message_variant(STORY, &msg.id, 1).unwrap();
        assert_eq!(db.get_story(STORY).unwrap().memory.summary, "Memoria B.");
    }

    #[test]
    fn failed_regeneration_returns_to_the_original() {
        let db = db();
        let msg = say(&db, "assistant", "Originale");
        director(&db, "Memoria originale.", None);
        let (updated, previous) = db.begin_message_regeneration(STORY, &msg.id).unwrap();
        db.discard_empty_regeneration(STORY, &msg.id, updated.active_variant, previous).unwrap();
        let story = db.get_story(STORY).unwrap();
        let last = story.messages.last().unwrap();
        assert_eq!(last.variants, vec!["Originale".to_string()]);
        assert_eq!(story.memory.summary, "Memoria originale.");
    }

    #[test]
    fn partial_text_is_kept_and_restart_removes_only_empty_leftovers() {
        let db = db();
        let a = say(&db, "assistant", "");
        db.save_variant_progress(STORY, &a.id, 0, "Mezza pagina", true).unwrap();
        let b = say(&db, "assistant", "");
        assert_eq!(db.cleanup_after_restart().unwrap(), 1);
        let story = db.get_story(STORY).unwrap();
        assert!(!story.messages.iter().any(|m| m.id == b.id));
        let kept = story.messages.iter().find(|m| m.id == a.id).unwrap();
        assert!(kept.interrupted);
        assert_eq!(kept.variants[0], "Mezza pagina");
    }

    #[test]
    fn story_cards_are_light() {
        let db = db();
        let full = db.list_stories().unwrap();
        let cards = db.list_story_cards().unwrap();
        assert_eq!(full.len(), cards.len());
        for (f, c) in full.iter().zip(&cards) {
            assert_eq!((f.id.as_str(), f.messages.len()), (c.id.as_str(), c.message_count));
            assert!(c.messages.len() <= 1);
        }
    }
}
