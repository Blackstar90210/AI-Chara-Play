use chrono::{Local, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

pub const PERSONA_COLORS: [&str; 5] = ["#8E8578", "#A88B6E", "#7B8FA1", "#9C7A8E", "#7F9B82"];
pub const CHAR_COLORS: [&str; 5] = ["#D4A359", "#7EA6B8", "#C97D8A", "#9B8AC4", "#7BB392"];

pub const VALID_STYLES: [&str; 8] = [
    "classico",
    "gotico",
    "noir",
    "fantasy_epico",
    "intimista",
    "contemporaneo",
    "erotico",
    "personalizzato",
];

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn utc_now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn local_hhmm() -> String {
    Local::now().format("%H:%M").to_string()
}

pub fn new_id(prefix: &str) -> String {
    let millis = Utc::now().timestamp_millis().max(0) as u64;
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{millis}_{seq}")
}

pub fn compute_initials(name: &str, fallback: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return fallback.to_string();
    }
    if words.len() == 1 {
        return words[0]
            .chars()
            .take(2)
            .flat_map(|c| c.to_uppercase())
            .collect();
    }
    let first = words[0].chars().next();
    let second = words[1].chars().next();
    match (first, second) {
        (Some(a), Some(b)) => a
            .to_uppercase()
            .chain(b.to_uppercase())
            .collect(),
        _ => fallback.to_string(),
    }
}

pub fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub fn sanitize_accent(value: Option<&str>, fallback: &str) -> String {
    match value.map(str::trim) {
        Some(v) if is_valid_hex_color(v) => v.to_string(),
        _ => fallback.to_string(),
    }
}

pub fn validate_optional_accent(value: Option<&str>) -> Result<Option<String>, String> {
    match value.map(str::trim) {
        None | Some("") => Ok(None),
        Some(v) if is_valid_hex_color(v) => Ok(Some(v.to_string())),
        Some(_) => Err("Colore avatar non valido: usa il formato esadecimale #RRGGBB.".to_string()),
    }
}

pub fn normalize_literary_style(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let mapped = if trimmed == "fantasy" {
        "fantasy_epico"
    } else {
        trimmed.as_str()
    };
    if VALID_STYLES.contains(&mapped) {
        Ok(mapped.to_string())
    } else {
        Err(format!("Stile letterario non valido: {raw}"))
    }
}

pub fn normalize_literary_style_lossy(raw: Option<&str>, default_style: &str) -> String {
    match raw.map(str::trim) {
        Some(s) if !s.is_empty() => normalize_literary_style(s).unwrap_or_else(|_| default_style.to_string()),
        _ => default_style.to_string(),
    }
}

fn validate_pov(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    match trimmed {
        "third_person" | "first_person" => Ok(trimmed.to_string()),
        _ => Err(format!("Punto di vista non valido: {raw}")),
    }
}

fn validate_response_length(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    match trimmed {
        "short" | "medium" | "long" => Ok(trimmed.to_string()),
        _ => Err(format!("Lunghezza risposta non valida: {raw}")),
    }
}

fn validate_creativity(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    match trimmed {
        "precise" | "balanced" | "vivid" => Ok(trimmed.to_string()),
        _ => Err(format!("Livello di creatività non valido: {raw}")),
    }
}

pub fn validate_lore_events_frequency(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    match trimmed.as_str() {
        "low" | "medium" | "high" => Ok(trimmed),
        _ => Err(format!("Ritmo eventi Lorebook non valido: {raw}")),
    }
}

fn default_lore_events_frequency() -> String {
    "medium".to_string()
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiPreferences {
    pub theme: String,
    pub font_family: String,
    pub font_size_px: i64,
    pub line_height: f64,
    pub left_collapsed: bool,
    pub right_collapsed: bool,
    pub active_story_id: Option<String>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            font_family: "serif".to_string(),
            font_size_px: 17,
            line_height: 1.75,
            left_collapsed: false,
            right_collapsed: false,
            active_story_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UiPreferencesPatch {
    pub theme: Option<String>,
    pub font_family: Option<String>,
    pub font_size_px: Option<i64>,
    pub line_height: Option<f64>,
    pub left_collapsed: Option<bool>,
    pub right_collapsed: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub active_story_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredUiPreferences {
    pub theme: Option<String>,
    pub font_family: Option<String>,
    pub font_size_px: Option<i64>,
    pub line_height: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredUiLayout {
    pub left_collapsed: Option<bool>,
    pub right_collapsed: Option<bool>,
    pub active_story_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Persona {
    pub id: String,
    pub name: String,
    pub role_summary: String,
    pub appearance: String,
    pub notes: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaInput {
    pub name: String,
    #[serde(default)]
    pub role_summary: String,
    #[serde(default)]
    pub appearance: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub avatar_accent: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredLanPairedDevice {
    pub device_id: String,
    pub device_name: String,
    pub client_ip: String,
    pub token_salt_hex: String,
    pub token_hash_hex: String,
    pub paired_at: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
    pub appearance: String,
    pub personality: String,
    pub speech_style: String,
    pub boundaries: String,
    pub opening_message: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInput {
    pub name: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub avatar_accent: Option<String>,
    #[serde(default)]
    pub appearance: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub speech_style: String,
    #[serde(default)]
    pub boundaries: String,
    #[serde(default)]
    pub opening_message: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub setting: String,
    pub atmosphere: String,
    pub opening_premise: String,
    pub default_style: String,
    pub default_explicit: bool,
    pub recommended_character_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioInput {
    pub title: String,
    #[serde(default)]
    pub setting: String,
    #[serde(default)]
    pub atmosphere: String,
    #[serde(default)]
    pub opening_premise: String,
    #[serde(default = "default_gotico")]
    pub default_style: String,
    #[serde(default)]
    pub default_explicit: bool,
    #[serde(default)]
    pub recommended_character_ids: Vec<String>,
}

fn default_gotico() -> String {
    "gotico".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StorySettings {
    pub explicit_mode: bool,
    pub literary_style: String,
    pub custom_style_prompt: String,
    pub pov: String,
    pub response_length: String,
    pub creativity: String,
    pub director_enabled: bool,
    #[serde(default = "default_true")]
    pub pre_turn_director: bool,
    #[serde(default = "default_true")]
    pub lore_events_enabled: bool,
    #[serde(default = "default_lore_events_frequency")]
    pub lore_events_frequency: String,
    #[serde(default = "default_true")]
    pub auto_lore_archive: bool,
}

impl Default for StorySettings {
    fn default() -> Self {
        Self {
            explicit_mode: false,
            literary_style: "gotico".to_string(),
            custom_style_prompt: String::new(),
            pov: "third_person".to_string(),
            response_length: "medium".to_string(),
            creativity: "balanced".to_string(),
            director_enabled: true,
            pre_turn_director: true,
            lore_events_enabled: true,
            lore_events_frequency: default_lore_events_frequency(),
            auto_lore_archive: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StorySettingsPatch {
    pub title: Option<String>,
    pub user_persona_id: Option<String>,
    pub active_character_ids: Option<Vec<String>>,
    pub explicit_mode: Option<bool>,
    pub literary_style: Option<String>,
    pub custom_style_prompt: Option<String>,
    pub pov: Option<String>,
    pub response_length: Option<String>,
    pub creativity: Option<String>,
    pub director_enabled: Option<bool>,
    pub pre_turn_director: Option<bool>,
    pub lore_events_enabled: Option<bool>,
    pub lore_events_frequency: Option<String>,
    pub auto_lore_archive: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoryMemory {
    pub summary: String,
    pub director_notes: String,
    pub locked_by_user: bool,
    pub updated_at: String,
    /// Ultimo messaggio raccolto nel riassunto: se il Regista salta dei turni, riparte da qui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_until: Option<String>,
}

impl Default for StoryMemory {
    fn default() -> Self {
        Self {
            summary: String::new(),
            director_notes: String::new(),
            locked_by_user: false,
            updated_at: utc_now_iso(),
            seen_until: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LorebookEntry {
    pub id: String,
    pub title: String,
    pub keywords: Vec<String>,
    pub content: String,
    pub enabled: bool,
    pub always_active: bool,
    /// Messaggio da cui è nato il ricordo, se non è stato scritto dall'utente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_message_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LorebookInput {
    pub title: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub content: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub always_active: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub role: String,
    pub speaker_id: String,
    pub speaker_name: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
    pub active_variant: usize,
    pub variants: Vec<String>,
    pub timestamp: String,
    /// La versione attiva è rimasta a metà (interrotta dall'utente o da un errore).
    #[serde(default)]
    pub interrupted: bool,
    /// Titolo del colpo di scena che ha generato il messaggio, se presente.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub event_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Story {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub scenario_id: Option<String>,
    pub user_persona_id: String,
    pub active_character_ids: Vec<String>,
    pub settings: StorySettings,
    pub memory: StoryMemory,
    pub lorebook: Vec<LorebookEntry>,
    pub messages: Vec<Message>,
    /// Numero reale di messaggi: negli elenchi `messages` contiene solo l'ultimo.
    #[serde(default)]
    pub message_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoryCreateInput {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub scenario_id: Option<String>,
    #[serde(default)]
    pub user_persona_id: Option<String>,
    #[serde(default)]
    pub active_character_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ImportedMessageInsert {
    pub role: String,
    pub speaker_id: String,
    pub speaker_name: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
    pub active_variant: usize,
    pub variants: Vec<String>,
    pub timestamp: String,
}

#[derive(Debug, Clone)]
pub struct ImportedStoryInsert {
    pub title: String,
    pub scenario_id: Option<String>,
    pub user_persona_id: Option<String>,
    pub active_character_ids: Vec<String>,
    pub settings: StorySettings,
    pub memory: StoryMemory,
    pub lorebook: Vec<LorebookInput>,
    pub messages: Vec<ImportedMessageInsert>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SendMessageInput {
    pub content: String,
    #[serde(default)]
    pub user_persona_id: Option<String>,
    #[serde(default)]
    pub target_character_id: Option<String>,
    #[serde(default)]
    pub use_simulation: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledModel {
    pub id: String,
    pub role: String,
    pub name: String,
    pub file_path: String,
    #[serde(default)]
    pub mmproj_path: String,
    pub size_bytes: u64,
    pub mem_estimated_mb: u64,
    pub source: String,
    pub is_active: bool,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryUpdateInput {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub director_notes: String,
    #[serde(default)]
    pub locked_by_user: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteResult {
    pub deleted: bool,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct MigrationCounts {
    pub personas: usize,
    pub characters: usize,
    pub scenarios: usize,
    pub stories: usize,
    pub messages: usize,
    pub lorebook_entries: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MigrationReport {
    pub status: String,
    pub source_db: Option<String>,
    pub backup_path: Option<String>,
    pub migrated_at: Option<String>,
    pub counts: MigrationCounts,
    pub message: String,
}

pub struct DatabaseManager {
    conn: Mutex<Connection>,
}

impl Drop for DatabaseManager {
    fn drop(&mut self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
}

impl DatabaseManager {
    pub fn checkpoint_wal(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
    pub fn open_and_migrate(
        portable: &crate::portable::PortablePaths,
    ) -> Result<(Self, MigrationReport), String> {
        let (conn, report) = crate::migration::open_and_migrate(portable)?;
        Ok((Self::from_connection(conn), report))
    }

    pub fn from_connection(conn: Connection) -> Self {
        Self {
            conn: Mutex::new(conn),
        }
    }

    /// Sostituisce il file dell'archivio con `staged` e lo riapre. Se qualcosa va storto rimette
    /// al suo posto l'archivio di prima.
    pub fn replace_database_file(
        &self,
        db_path: &std::path::Path,
        staged: &std::path::Path,
    ) -> Result<(), String> {
        let reopen = || -> Result<Connection, String> {
            let conn = Connection::open(db_path)
                .map_err(|e| format!("Impossibile riaprire l'archivio: {e}"))?;
            configure_connection(&conn)?;
            init_schema_conn(&conn)?;
            Ok(conn)
        };
        self.with_conn(|conn| {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            // Chiude il file attuale lasciando temporaneamente un archivio vuoto in memoria.
            *conn = Connection::open_in_memory()
                .map_err(|e| format!("Impossibile preparare il ripristino: {e}"))?;
            for suffix in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", db_path.display()));
            }
            let previous = db_path.with_extension("db.precedente");
            let _ = std::fs::remove_file(&previous);
            let swapped = std::fs::rename(db_path, &previous)
                .and_then(|_| std::fs::rename(staged, db_path))
                .map_err(|e| format!("Impossibile sostituire l'archivio: {e}"))
                .and_then(|_| reopen());
            match swapped {
                Ok(new_conn) => {
                    *conn = new_conn;
                    let _ = std::fs::remove_file(&previous);
                    Ok(())
                }
                Err(err) => {
                    if previous.exists() {
                        let _ = std::fs::remove_file(db_path);
                        let _ = std::fs::rename(&previous, db_path);
                    }
                    *conn = reopen()?;
                    Err(err)
                }
            }
        })
    }

    pub fn with_conn<T, F>(&self, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut Connection) -> Result<T, String>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| "Errore interno di accesso al database locale (lock interrotto).".to_string())?;
        f(&mut guard)
    }

    // ------------------------------------------------------------------
    // Preferenze & Regista
    // ------------------------------------------------------------------
    pub fn get_preferences(&self) -> Result<UiPreferences, String> {
        self.with_conn(|c| get_preferences_conn(c))
    }

    pub fn update_preferences(&self, patch: UiPreferencesPatch) -> Result<UiPreferences, String> {
        self.with_conn(|conn| {
            let mut prefs = get_preferences_conn(conn)?;

            if let Some(theme) = patch.theme {
                let t = theme.trim().to_ascii_lowercase();
                if t != "dark" && t != "light" && t != "auto" {
                    return Err("Tema non valido: scegli 'auto', 'dark' oppure 'light'.".to_string());
                }
                prefs.theme = t;
            }
            if let Some(font) = patch.font_family {
                let f = font.trim().to_ascii_lowercase();
                if f != "serif" && f != "sans" {
                    return Err("Carattere non valido: scegli 'serif' oppure 'sans'.".to_string());
                }
                prefs.font_family = f;
            }
            if let Some(size) = patch.font_size_px {
                prefs.font_size_px = size.clamp(14, 22);
            }
            if let Some(lh) = patch.line_height {
                if !lh.is_finite() {
                    return Err("Interlinea non valida.".to_string());
                }
                prefs.line_height = lh.clamp(1.2, 2.4);
            }
            if let Some(left) = patch.left_collapsed {
                prefs.left_collapsed = left;
            }
            if let Some(right) = patch.right_collapsed {
                prefs.right_collapsed = right;
            }
            if let Some(active_opt) = patch.active_story_id {
                prefs.active_story_id = active_opt
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }

            let ui_json = serde_json::to_string(&StoredUiPreferences {
                theme: Some(prefs.theme.clone()),
                font_family: Some(prefs.font_family.clone()),
                font_size_px: Some(prefs.font_size_px),
                line_height: Some(prefs.line_height),
            })
            .map_err(|e| format!("Errore serializzazione preferenze UI: {e}"))?;

            let layout_json = serde_json::to_string(&StoredUiLayout {
                left_collapsed: Some(prefs.left_collapsed),
                right_collapsed: Some(prefs.right_collapsed),
                active_story_id: prefs.active_story_id.clone(),
            })
            .map_err(|e| format!("Errore serializzazione layout UI: {e}"))?;

            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
                params!["ui_preferences", ui_json],
            )
            .map_err(|e| format!("Impossibile salvare le preferenze UI: {e}"))?;

            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
                params!["ui_layout", layout_json],
            )
            .map_err(|e| format!("Impossibile salvare il layout UI: {e}"))?;

            Ok(prefs)
        })
    }

    pub fn get_director_enabled(&self) -> Result<bool, String> {
        self.with_conn(|c| get_director_enabled_conn(c))
    }

    pub fn set_director_enabled(&self, enabled: bool) -> Result<bool, String> {
        self.with_conn(|conn| {
            let val = serde_json::to_string(&enabled)
                .map_err(|e| format!("Errore serializzazione stato Regista: {e}"))?;
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
                params!["director_enabled", val],
            )
            .map_err(|e| format!("Impossibile salvare stato AI Regista: {e}"))?;
            Ok(enabled)
        })
    }

    pub fn get_json_preference(&self, key: &str) -> Result<Option<serde_json::Value>, String> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err("Chiave preferenza JSON non valida.".to_string());
        }
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value_json FROM preferences WHERE key = ?1",
                    params![trimmed],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("Errore lettura preferenza '{trimmed}': {e}"))?;
            match raw {
                Some(json_str) => {
                    let parsed = serde_json::from_str::<serde_json::Value>(&json_str)
                        .map_err(|e| format!("Errore parsing JSON preferenza '{trimmed}': {e}"))?;
                    Ok(Some(parsed))
                }
                None => Ok(None),
            }
        })
    }

    pub fn set_json_preference(&self, key: &str, val: &serde_json::Value) -> Result<(), String> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err("Chiave preferenza JSON non valida.".to_string());
        }
        let json_str = serde_json::to_string(val)
            .map_err(|e| format!("Errore serializzazione preferenza '{trimmed}': {e}"))?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
                params![trimmed, json_str],
            )
            .map_err(|e| format!("Impossibile salvare preferenza '{trimmed}': {e}"))?;
            Ok(())
        })
    }

    // ------------------------------------------------------------------
    // Dispositivi Smartphone abbinati (solo impronta crittografica token)
    // ------------------------------------------------------------------
    pub fn list_lan_paired_devices(&self) -> Result<Vec<StoredLanPairedDevice>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT device_id, device_name, client_ip, token_salt_hex, token_hash_hex, paired_at, last_seen_at
                     FROM lan_paired_devices
                     ORDER BY paired_at ASC",
                )
                .map_err(|e| format!("Errore lettura dispositivi abbinati: {e}"))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(StoredLanPairedDevice {
                        device_id: r.get(0)?,
                        device_name: r.get(1)?,
                        client_ip: r.get(2)?,
                        token_salt_hex: r.get(3)?,
                        token_hash_hex: r.get(4)?,
                        paired_at: r.get(5)?,
                        last_seen_at: r.get(6)?,
                    })
                })
                .map_err(|e| format!("Errore query dispositivi abbinati: {e}"))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| format!("Errore riga dispositivo abbinato: {e}"))?);
            }
            Ok(out)
        })
    }

    pub fn upsert_lan_paired_device(&self, dev: &StoredLanPairedDevice) -> Result<(), String> {
        self.with_conn(|conn| upsert_lan_paired_device_conn(conn, dev))
    }

    pub fn touch_lan_paired_device(
        &self,
        device_id: &str,
        client_ip: &str,
        last_seen_at: &str,
    ) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE lan_paired_devices SET client_ip = ?2, last_seen_at = ?3 WHERE device_id = ?1",
                params![device_id, client_ip, last_seen_at],
            )
            .map_err(|e| format!("Impossibile aggiornare ultima attività dispositivo: {e}"))?;
            Ok(())
        })
    }

    pub fn delete_lan_paired_device(&self, device_id: &str) -> Result<bool, String> {
        self.with_conn(|conn| {
            let n = conn
                .execute(
                    "DELETE FROM lan_paired_devices WHERE device_id = ?1",
                    params![device_id],
                )
                .map_err(|e| format!("Impossibile rimuovere il dispositivo abbinato: {e}"))?;
            Ok(n > 0)
        })
    }

    pub fn delete_all_lan_paired_devices(&self) -> Result<usize, String> {
        self.with_conn(|conn| {
            let n = conn
                .execute("DELETE FROM lan_paired_devices", [])
                .map_err(|e| format!("Impossibile rimuovere i dispositivi abbinati: {e}"))?;
            Ok(n)
        })
    }

    // ------------------------------------------------------------------
    // Personas
    // ------------------------------------------------------------------
    pub fn list_personas(&self) -> Result<Vec<Persona>, String> {
        self.with_conn(|c| list_personas_conn(c))
    }

    pub fn create_persona(&self, input: PersonaInput) -> Result<Persona, String> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("Il nome del personaggio utente è obbligatorio.".to_string());
        }
        if name.chars().count() > 120 {
            return Err("Il nome del personaggio utente non può superare 120 caratteri.".to_string());
        }
        let requested_accent = validate_optional_accent(input.avatar_accent.as_deref())?;

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let count: i64 = tx
                .query_row("SELECT COUNT(*) FROM personas", [], |r| r.get(0))
                .map_err(|e| format!("Errore conteggio personaggi utente: {e}"))?;
            let pid = new_id("persona");
            let is_default = input.is_default || count == 0;
            if is_default {
                tx.execute("UPDATE personas SET is_default = 0", [])
                    .map_err(|e| format!("Errore aggiornamento persona predefinita: {e}"))?;
            }
            let accent = requested_accent
                .unwrap_or_else(|| PERSONA_COLORS[(count as usize) % PERSONA_COLORS.len()].to_string());
            let notes = if input.notes.trim().is_empty() {
                "L'AI non deve mai parlare o agire al posto di questo personaggio.".to_string()
            } else {
                input.notes.trim().to_string()
            };
            let initials = compute_initials(&name, "TU");
            let now = utc_now_iso();

            tx.execute(
                "INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    pid,
                    name,
                    input.role_summary.trim(),
                    input.appearance.trim(),
                    notes,
                    initials,
                    accent,
                    if is_default { 1 } else { 0 },
                    now
                ],
            )
            .map_err(|e| format!("Impossibile creare il personaggio utente: {e}"))?;

            let created = get_persona_by_id_conn(&tx, &pid)?
                .ok_or_else(|| "Personaggio utente appena creato non trovato.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit persona: {e}"))?;
            Ok(created)
        })
    }

    pub fn update_persona(&self, persona_id: &str, input: PersonaInput) -> Result<Persona, String> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("Il nome del personaggio utente è obbligatorio.".to_string());
        }
        if name.chars().count() > 120 {
            return Err("Il nome del personaggio utente non può superare 120 caratteri.".to_string());
        }
        let requested_accent = validate_optional_accent(input.avatar_accent.as_deref())?;

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let existing = get_persona_by_id_conn(&tx, persona_id)?
                .ok_or_else(|| "Personaggio utente non trovato.".to_string())?;

            if input.is_default {
                tx.execute("UPDATE personas SET is_default = 0", [])
                    .map_err(|e| format!("Errore aggiornamento predefinito: {e}"))?;
            }

            let accent = requested_accent.unwrap_or(existing.avatar_accent);
            let initials = compute_initials(&name, "TU");
            let is_default_flag = if input.is_default { 1 } else { 0 };

            tx.execute(
                "UPDATE personas SET name = ?1, role_summary = ?2, appearance = ?3, notes = ?4, avatar_initials = ?5, avatar_accent = ?6, is_default = ?7 WHERE id = ?8",
                params![
                    name,
                    input.role_summary.trim(),
                    input.appearance.trim(),
                    input.notes.trim(),
                    initials,
                    accent,
                    is_default_flag,
                    persona_id
                ],
            )
            .map_err(|e| format!("Impossibile aggiornare il personaggio utente: {e}"))?;

            let has_default: i64 = tx
                .query_row("SELECT COUNT(*) FROM personas WHERE is_default = 1", [], |r| r.get(0))
                .map_err(|e| format!("Errore verifica predefinito: {e}"))?;
            if has_default == 0 {
                tx.execute(
                    "UPDATE personas SET is_default = 1 WHERE id = (SELECT id FROM personas ORDER BY created_at ASC, rowid ASC LIMIT 1)",
                    [],
                )
                .map_err(|e| format!("Errore ripristino predefinito: {e}"))?;
            }

            let updated = get_persona_by_id_conn(&tx, persona_id)?
                .ok_or_else(|| "Personaggio utente non trovato dopo l'aggiornamento.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit aggiornamento persona: {e}"))?;
            Ok(updated)
        })
    }

    pub fn set_default_persona(&self, persona_id: &str) -> Result<Persona, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;
            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM personas WHERE id = ?1",
                    params![persona_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("Errore verifica personaggio utente: {e}"))?;
            if exists.is_none() {
                return Err("Personaggio utente non trovato.".to_string());
            }
            tx.execute("UPDATE personas SET is_default = 0", [])
                .map_err(|e| format!("Errore reset predefinito: {e}"))?;
            tx.execute(
                "UPDATE personas SET is_default = 1 WHERE id = ?1",
                params![persona_id],
            )
            .map_err(|e| format!("Impossibile impostare predefinito: {e}"))?;
            let updated = get_persona_by_id_conn(&tx, persona_id)?
                .ok_or_else(|| "Personaggio utente non trovato.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit predefinito: {e}"))?;
            Ok(updated)
        })
    }

    pub fn delete_persona(&self, persona_id: &str) -> Result<DeleteResult, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let total: i64 = tx
                .query_row("SELECT COUNT(*) FROM personas", [], |r| r.get(0))
                .map_err(|e| format!("Errore conteggio personaggi utente: {e}"))?;
            if total <= 1 {
                return Err("Devi mantenere almeno un personaggio utente.".to_string());
            }

            let target = get_persona_by_id_conn(&tx, persona_id)?
                .ok_or_else(|| "Personaggio utente non trovato.".to_string())?;

            tx.execute("DELETE FROM personas WHERE id = ?1", params![persona_id])
                .map_err(|e| format!("Impossibile eliminare il personaggio utente: {e}"))?;

            if target.is_default {
                tx.execute(
                    "UPDATE personas SET is_default = 1 WHERE id = (SELECT id FROM personas ORDER BY created_at ASC, rowid ASC LIMIT 1)",
                    [],
                )
                .map_err(|e| format!("Errore assegnazione predefinito superstite: {e}"))?;
            }

            let fallback_id: String = tx
                .query_row(
                    "SELECT id FROM personas ORDER BY is_default DESC, created_at ASC, rowid ASC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Errore recupero persona predefinita: {e}"))?;

            tx.execute(
                "UPDATE stories SET user_persona_id = ?1 WHERE user_persona_id = ?2",
                params![fallback_id, persona_id],
            )
            .map_err(|e| format!("Errore riassegnazione storie: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit eliminazione persona: {e}"))?;
            Ok(DeleteResult {
                deleted: true,
                id: persona_id.to_string(),
            })
        })
    }

    // ------------------------------------------------------------------
    // Characters
    // ------------------------------------------------------------------
    pub fn list_characters(&self) -> Result<Vec<Character>, String> {
        self.with_conn(|c| list_characters_conn(c))
    }

    pub fn create_character(&self, input: CharacterInput) -> Result<Character, String> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("Il nome del personaggio AI è obbligatorio.".to_string());
        }
        if name.chars().count() > 120 {
            return Err("Il nome del personaggio AI non può superare 120 caratteri.".to_string());
        }
        let requested_accent = validate_optional_accent(input.avatar_accent.as_deref())?;

        self.with_conn(|conn| {
            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM characters", [], |r| r.get(0))
                .map_err(|e| format!("Errore conteggio personaggi AI: {e}"))?;
            let cid = new_id("char");
            let accent = requested_accent
                .unwrap_or_else(|| CHAR_COLORS[(count as usize) % CHAR_COLORS.len()].to_string());
            let tags: Vec<String> = input
                .tags
                .into_iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            let tags_json = serde_json::to_string(&tags)
                .map_err(|e| format!("Errore serializzazione tag: {e}"))?;
            let initials = compute_initials(&name, "AI");
            let now = utc_now_iso();

            conn.execute(
                "INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    cid,
                    name,
                    input.subtitle.trim(),
                    initials,
                    accent,
                    input.appearance.trim(),
                    input.personality.trim(),
                    input.speech_style.trim(),
                    input.boundaries.trim(),
                    input.opening_message.trim(),
                    tags_json,
                    now
                ],
            )
            .map_err(|e| format!("Impossibile creare il personaggio AI: {e}"))?;

            get_character_by_id_conn(conn, &cid)?
                .ok_or_else(|| "Personaggio AI appena creato non trovato.".to_string())
        })
    }

    pub fn update_character(&self, character_id: &str, input: CharacterInput) -> Result<Character, String> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err("Il nome del personaggio AI è obbligatorio.".to_string());
        }
        if name.chars().count() > 120 {
            return Err("Il nome del personaggio AI non può superare 120 caratteri.".to_string());
        }
        let requested_accent = validate_optional_accent(input.avatar_accent.as_deref())?;

        self.with_conn(|conn| {
            let existing = get_character_by_id_conn(conn, character_id)?
                .ok_or_else(|| "Personaggio AI non trovato.".to_string())?;
            let accent = requested_accent.unwrap_or(existing.avatar_accent);
            let tags: Vec<String> = input
                .tags
                .into_iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            let tags_json = serde_json::to_string(&tags)
                .map_err(|e| format!("Errore serializzazione tag: {e}"))?;
            let initials = compute_initials(&name, "AI");

            conn.execute(
                "UPDATE characters SET name = ?1, subtitle = ?2, avatar_initials = ?3, avatar_accent = ?4, appearance = ?5, personality = ?6, speech_style = ?7, boundaries = ?8, opening_message = ?9, tags_json = ?10 WHERE id = ?11",
                params![
                    name,
                    input.subtitle.trim(),
                    initials,
                    accent,
                    input.appearance.trim(),
                    input.personality.trim(),
                    input.speech_style.trim(),
                    input.boundaries.trim(),
                    input.opening_message.trim(),
                    tags_json,
                    character_id
                ],
            )
            .map_err(|e| format!("Impossibile aggiornare il personaggio AI: {e}"))?;

            get_character_by_id_conn(conn, character_id)?
                .ok_or_else(|| "Personaggio AI non trovato dopo l'aggiornamento.".to_string())
        })
    }

    pub fn delete_character(&self, character_id: &str) -> Result<DeleteResult, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let affected = tx
                .execute("DELETE FROM characters WHERE id = ?1", params![character_id])
                .map_err(|e| format!("Impossibile eliminare il personaggio AI: {e}"))?;
            if affected == 0 {
                return Err("Personaggio AI non trovato.".to_string());
            }

            // Rimuove eventuali riferimenti pendenti in stories e scenarios
            let story_rows: Vec<(String, String)> = {
                let mut stmt = tx
                    .prepare("SELECT id, active_character_ids_json FROM stories")
                    .map_err(|e| format!("Errore lettura storie: {e}"))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .map_err(|e| format!("Errore lettura storie: {e}"))?;
                let mut out = Vec::new();
                for r in rows {
                    out.push(r.map_err(|e| format!("Errore riga storia: {e}"))?);
                }
                out
            };

            for (sid, raw_json) in story_rows {
                let mut ids = parse_string_vec_lossy(&raw_json);
                let before = ids.len();
                ids.retain(|id| id != character_id);
                if ids.len() != before {
                    let next_json = serde_json::to_string(&ids)
                        .map_err(|e| format!("Errore serializzazione active_character_ids: {e}"))?;
                    tx.execute(
                        "UPDATE stories SET active_character_ids_json = ?1 WHERE id = ?2",
                        params![next_json, sid],
                    )
                    .map_err(|e| format!("Errore pulizia personaggio dalla storia: {e}"))?;
                }
            }

            let scenario_rows: Vec<(String, String)> = {
                let mut stmt = tx
                    .prepare("SELECT id, recommended_character_ids_json FROM scenarios")
                    .map_err(|e| format!("Errore lettura scenari: {e}"))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .map_err(|e| format!("Errore lettura scenari: {e}"))?;
                let mut out = Vec::new();
                for r in rows {
                    out.push(r.map_err(|e| format!("Errore riga scenario: {e}"))?);
                }
                out
            };

            for (scid, raw_json) in scenario_rows {
                let mut ids = parse_string_vec_lossy(&raw_json);
                let before = ids.len();
                ids.retain(|id| id != character_id);
                if ids.len() != before {
                    let next_json = serde_json::to_string(&ids)
                        .map_err(|e| format!("Errore serializzazione recommended_character_ids: {e}"))?;
                    tx.execute(
                        "UPDATE scenarios SET recommended_character_ids_json = ?1 WHERE id = ?2",
                        params![next_json, scid],
                    )
                    .map_err(|e| format!("Errore pulizia personaggio dallo scenario: {e}"))?;
                }
            }

            tx.commit()
                .map_err(|e| format!("Errore commit eliminazione personaggio: {e}"))?;
            Ok(DeleteResult {
                deleted: true,
                id: character_id.to_string(),
            })
        })
    }

    // ------------------------------------------------------------------
    // Scenarios
    // ------------------------------------------------------------------
    pub fn list_scenarios(&self) -> Result<Vec<Scenario>, String> {
        self.with_conn(|c| list_scenarios_conn(c))
    }

    pub fn create_scenario(&self, input: ScenarioInput) -> Result<Scenario, String> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err("Il titolo dello scenario è obbligatorio.".to_string());
        }
        if title.chars().count() > 160 {
            return Err("Il titolo dello scenario non può superare 160 caratteri.".to_string());
        }
        let default_style = normalize_literary_style(&input.default_style)?;

        self.with_conn(|conn| {
            let sid = new_id("scen");
            let valid_chars = existing_character_ids_set(conn)?;
            let mut rec: Vec<String> = input
                .recommended_character_ids
                .into_iter()
                .filter(|cid| valid_chars.contains(cid))
                .collect();
            if rec.is_empty() {
                if let Some(first_id) = first_character_id_conn(conn)? {
                    rec.push(first_id);
                }
            }
            let rec_json = serde_json::to_string(&rec)
                .map_err(|e| format!("Errore serializzazione personaggi consigliati: {e}"))?;
            let now = utc_now_iso();

            conn.execute(
                "INSERT INTO scenarios(id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    sid,
                    title,
                    input.setting.trim(),
                    input.atmosphere.trim(),
                    input.opening_premise.trim(),
                    default_style,
                    if input.default_explicit { 1 } else { 0 },
                    rec_json,
                    now
                ],
            )
            .map_err(|e| format!("Impossibile creare lo scenario: {e}"))?;

            get_scenario_by_id_conn(conn, &sid)?
                .ok_or_else(|| "Scenario appena creato non trovato.".to_string())
        })
    }

    pub fn update_scenario(&self, scenario_id: &str, input: ScenarioInput) -> Result<Scenario, String> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err("Il titolo dello scenario è obbligatorio.".to_string());
        }
        if title.chars().count() > 160 {
            return Err("Il titolo dello scenario non può superare 160 caratteri.".to_string());
        }
        let default_style = normalize_literary_style(&input.default_style)?;

        self.with_conn(|conn| {
            let _existing = get_scenario_by_id_conn(conn, scenario_id)?
                .ok_or_else(|| "Scenario non trovato.".to_string())?;
            let valid_chars = existing_character_ids_set(conn)?;
            let rec: Vec<String> = input
                .recommended_character_ids
                .into_iter()
                .filter(|cid| valid_chars.contains(cid))
                .collect();
            let rec_json = serde_json::to_string(&rec)
                .map_err(|e| format!("Errore serializzazione personaggi consigliati: {e}"))?;

            conn.execute(
                "UPDATE scenarios SET title = ?1, setting = ?2, atmosphere = ?3, opening_premise = ?4, default_style = ?5, default_explicit = ?6, recommended_character_ids_json = ?7 WHERE id = ?8",
                params![
                    title,
                    input.setting.trim(),
                    input.atmosphere.trim(),
                    input.opening_premise.trim(),
                    default_style,
                    if input.default_explicit { 1 } else { 0 },
                    rec_json,
                    scenario_id
                ],
            )
            .map_err(|e| format!("Impossibile aggiornare lo scenario: {e}"))?;

            get_scenario_by_id_conn(conn, scenario_id)?
                .ok_or_else(|| "Scenario non trovato dopo l'aggiornamento.".to_string())
        })
    }

    pub fn delete_scenario(&self, scenario_id: &str) -> Result<DeleteResult, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;
            let affected = tx
                .execute("DELETE FROM scenarios WHERE id = ?1", params![scenario_id])
                .map_err(|e| format!("Impossibile eliminare lo scenario: {e}"))?;
            if affected == 0 {
                return Err("Scenario non trovato.".to_string());
            }
            tx.execute(
                "UPDATE stories SET scenario_id = NULL WHERE scenario_id = ?1",
                params![scenario_id],
            )
            .map_err(|e| format!("Errore scollegamento scenario dalle storie: {e}"))?;
            tx.commit()
                .map_err(|e| format!("Errore commit eliminazione scenario: {e}"))?;
            Ok(DeleteResult {
                deleted: true,
                id: scenario_id.to_string(),
            })
        })
    }

    // ------------------------------------------------------------------
    // Stories & Messages
    // ------------------------------------------------------------------
    pub fn list_stories(&self) -> Result<Vec<Story>, String> {
        self.with_conn(|c| list_stories_conn(c))
    }

    pub fn get_story(&self, story_id: &str) -> Result<Story, String> {
        self.with_conn(|conn| {
            get_story_by_id_conn(conn, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())
        })
    }

    pub fn create_story(&self, input: StoryCreateInput) -> Result<Story, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let scen = match input.scenario_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(scid) => get_scenario_by_id_conn(&tx, scid)?,
                None => None,
            };

            let persona = match input.user_persona_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(pid) => match get_persona_by_id_conn(&tx, pid)? {
                    Some(p) => p,
                    None => ensure_default_persona_conn(&tx)?,
                },
                None => ensure_default_persona_conn(&tx)?,
            };

            let valid_chars = existing_character_ids_set(&tx)?;
            let mut active_ids: Vec<String> = Vec::new();
            let mut seen = HashSet::new();

            for cid in input.active_character_ids {
                if valid_chars.contains(&cid) && seen.insert(cid.clone()) {
                    active_ids.push(cid);
                }
            }

            if active_ids.is_empty() {
                if let Some(ref sc) = scen {
                    for cid in &sc.recommended_character_ids {
                        if valid_chars.contains(cid) && seen.insert(cid.clone()) {
                            active_ids.push(cid.clone());
                        }
                    }
                }
            }

            if active_ids.is_empty() {
                if let Some(first_cid) = first_character_id_conn(&tx)? {
                    active_ids.push(first_cid);
                }
            }

            let now = utc_now_iso();
            let sid = new_id("story");
            let trimmed_title = input.title.trim();
            let title = if !trimmed_title.is_empty() {
                trimmed_title.to_string()
            } else if let Some(ref sc) = scen {
                sc.title.clone()
            } else {
                "Nuova Storia".to_string()
            };

            let settings = StorySettings {
                explicit_mode: scen.as_ref().map(|s| s.default_explicit).unwrap_or(false),
                literary_style: scen
                    .as_ref()
                    .map(|s| normalize_literary_style_lossy(Some(&s.default_style), "gotico"))
                    .unwrap_or_else(|| "gotico".to_string()),
                custom_style_prompt: String::new(),
                pov: "third_person".to_string(),
                response_length: "medium".to_string(),
                creativity: "balanced".to_string(),
                director_enabled: true,
                pre_turn_director: true,
                lore_events_enabled: true,
                lore_events_frequency: default_lore_events_frequency(),
                auto_lore_archive: true,
            };

            let memory = StoryMemory {
                summary: scen
                    .as_ref()
                    .map(|s| s.opening_premise.clone())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "La storia è appena iniziata.".to_string()),
                director_notes: "Seguire con precisione la voce dei personaggi e rispettare sempre i paletti impostati.".to_string(),
                locked_by_user: false,
                updated_at: now.clone(),
                seen_until: None,
            };

            let active_ids_json = serde_json::to_string(&active_ids)
                .map_err(|e| format!("Errore serializzazione personaggi attivi: {e}"))?;
            let settings_json = serde_json::to_string(&settings)
                .map_err(|e| format!("Errore serializzazione impostazioni storia: {e}"))?;
            let memory_json = serde_json::to_string(&memory)
                .map_err(|e| format!("Errore serializzazione memoria storia: {e}"))?;

            tx.execute(
                "INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    sid,
                    title,
                    scen.as_ref().map(|s| s.id.as_str()),
                    persona.id,
                    active_ids_json,
                    settings_json,
                    memory_json,
                    now
                ],
            )
            .map_err(|e| format!("Impossibile creare la storia: {e}"))?;

            let created = get_story_by_id_conn(&tx, &sid)?
                .ok_or_else(|| "Storia appena creata non trovata.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit nuova storia: {e}"))?;
            Ok(created)
        })
    }

    pub fn import_story(&self, input: ImportedStoryInsert) -> Result<Story, String> {
        const MAX_IMPORT_MESSAGES: usize = 10_000;
        const MAX_IMPORT_LOREBOOK: usize = 500;

        if input.messages.len() > MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
            ));
        }
        if input.lorebook.len() > MAX_IMPORT_LOREBOOK {
            return Err(format!(
                "Il Lorebook supera il limite massimo di {MAX_IMPORT_LOREBOOK} voci."
            ));
        }

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione importazione storia: {e}"))?;

            let scen = match input
                .scenario_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(scid) => get_scenario_by_id_conn(&tx, scid)?,
                None => None,
            };

            let persona = match input
                .user_persona_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(pid) => match get_persona_by_id_conn(&tx, pid)? {
                    Some(p) => p,
                    None => ensure_default_persona_conn(&tx)?,
                },
                None => ensure_default_persona_conn(&tx)?,
            };

            let valid_chars = existing_character_ids_set(&tx)?;
            let mut active_ids: Vec<String> = Vec::new();
            let mut seen = HashSet::new();

            for cid in input.active_character_ids {
                let trimmed = cid.trim().to_string();
                if valid_chars.contains(&trimmed) && seen.insert(trimmed.clone()) {
                    active_ids.push(trimmed);
                }
            }

            if active_ids.is_empty() {
                if let Some(first_cid) = first_character_id_conn(&tx)? {
                    active_ids.push(first_cid);
                }
            }

            let now = utc_now_iso();
            let sid = new_id("story");
            let trimmed_title = input.title.trim();
            let title = if trimmed_title.is_empty() {
                "Storia Importata".to_string()
            } else {
                trimmed_title.to_string()
            };

            let settings = StorySettings {
                explicit_mode: input.settings.explicit_mode,
                literary_style: normalize_literary_style_lossy(
                    Some(&input.settings.literary_style),
                    "gotico",
                ),
                custom_style_prompt: input.settings.custom_style_prompt,
                pov: validate_pov(&input.settings.pov)
                    .unwrap_or_else(|_| "third_person".to_string()),
                response_length: validate_response_length(&input.settings.response_length)
                    .unwrap_or_else(|_| "medium".to_string()),
                creativity: validate_creativity(&input.settings.creativity)
                    .unwrap_or_else(|_| "balanced".to_string()),
                director_enabled: true,
                pre_turn_director: input.settings.pre_turn_director,
                lore_events_enabled: input.settings.lore_events_enabled,
                lore_events_frequency: validate_lore_events_frequency(
                    &input.settings.lore_events_frequency,
                )
                .unwrap_or_else(|_| default_lore_events_frequency()),
                auto_lore_archive: input.settings.auto_lore_archive,
            };

            let memory = StoryMemory {
                summary: input.memory.summary,
                director_notes: input.memory.director_notes,
                locked_by_user: input.memory.locked_by_user,
                updated_at: if input.memory.updated_at.trim().is_empty() {
                    now.clone()
                } else {
                    input.memory.updated_at
                },
                seen_until: None,
            };

            let active_ids_json = serde_json::to_string(&active_ids)
                .map_err(|e| format!("Errore serializzazione personaggi attivi: {e}"))?;
            let settings_json = serde_json::to_string(&settings)
                .map_err(|e| format!("Errore serializzazione impostazioni storia: {e}"))?;
            let memory_json = serde_json::to_string(&memory)
                .map_err(|e| format!("Errore serializzazione memoria storia: {e}"))?;

            tx.execute(
                "INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    sid,
                    title,
                    scen.as_ref().map(|s| s.id.as_str()),
                    persona.id,
                    active_ids_json,
                    settings_json,
                    memory_json,
                    now
                ],
            )
            .map_err(|e| format!("Impossibile salvare la storia importata: {e}"))?;

            for entry in input.lorebook {
                let mut lore_title = entry.title.trim().to_string();
                if lore_title.is_empty() {
                    lore_title = "Voce Lorebook".to_string();
                }
                if lore_title.chars().count() > 160 {
                    lore_title = lore_title.chars().take(160).collect();
                }
                let eid = new_id("lore");
                let keywords: Vec<String> = entry
                    .keywords
                    .into_iter()
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                let kw_json = serde_json::to_string(&keywords)
                    .map_err(|e| format!("Errore serializzazione parole chiave Lorebook: {e}"))?;
                let content = entry.content.trim().to_string();

                tx.execute(
                    "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        eid,
                        sid,
                        lore_title,
                        kw_json,
                        content,
                        if entry.enabled { 1 } else { 0 },
                        if entry.always_active { 1 } else { 0 }
                    ],
                )
                .map_err(|e| format!("Impossibile importare voce Lorebook: {e}"))?;
            }

            let fallback_char_id = active_ids
                .first()
                .cloned()
                .unwrap_or_else(|| "char_imported".to_string());
            let fallback_ts = local_hhmm();

            for (pos, msg) in input.messages.into_iter().enumerate() {
                if msg.role != "user" && msg.role != "assistant" {
                    return Err(format!(
                        "Ruolo messaggio non valido durante l'importazione: «{}».",
                        msg.role
                    ));
                }
                if msg.variants.is_empty() {
                    return Err(
                        "Messaggio importato privo di testo (varianti vuote).".to_string()
                    );
                }

                let active_variant = if msg.active_variant < msg.variants.len() {
                    msg.active_variant
                } else {
                    0
                };
                let mid = new_id("msg");
                let speaker_name = {
                    let trimmed = msg.speaker_name.trim();
                    if trimmed.is_empty() {
                        if msg.role == "user" {
                            persona.name.clone()
                        } else {
                            "Personaggio".to_string()
                        }
                    } else {
                        trimmed.to_string()
                    }
                };
                let speaker_id = {
                    let trimmed = msg.speaker_id.trim();
                    if trimmed.is_empty() {
                        if msg.role == "user" {
                            persona.id.clone()
                        } else {
                            fallback_char_id.clone()
                        }
                    } else {
                        trimmed.to_string()
                    }
                };
                let initials = {
                    let trimmed = msg.avatar_initials.trim();
                    if trimmed.is_empty() {
                        compute_initials(
                            &speaker_name,
                            if msg.role == "user" { "TU" } else { "AI" },
                        )
                    } else {
                        trimmed.to_string()
                    }
                };
                let accent = sanitize_accent(
                    Some(&msg.avatar_accent),
                    if msg.role == "user" {
                        &persona.avatar_accent
                    } else {
                        CHAR_COLORS[0]
                    },
                );
                let timestamp = {
                    let trimmed = msg.timestamp.trim();
                    if trimmed.is_empty() {
                        fallback_ts.clone()
                    } else {
                        trimmed.to_string()
                    }
                };
                let variants_json = serde_json::to_string(&msg.variants)
                    .map_err(|e| format!("Errore serializzazione varianti messaggio: {e}"))?;

                tx.execute(
                    "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        mid,
                        sid,
                        pos as i64,
                        msg.role,
                        speaker_id,
                        speaker_name,
                        initials,
                        accent,
                        active_variant as i64,
                        variants_json,
                        timestamp
                    ],
                )
                .map_err(|e| format!("Impossibile importare il messaggio: {e}"))?;
            }

            let created = get_story_by_id_conn(&tx, &sid)?
                .ok_or_else(|| "Storia importata non trovata dopo il salvataggio.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit importazione storia: {e}"))?;
            Ok(created)
        })
    }

    pub fn update_story_settings(&self, story_id: &str, patch: StorySettingsPatch) -> Result<Story, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let mut story = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;

            if let Some(title) = patch.title {
                let t = title.trim().to_string();
                if t.is_empty() {
                    return Err("Il titolo della storia non può essere vuoto.".to_string());
                }
                story.title = t;
            }

            if let Some(pid) = patch.user_persona_id {
                let pid_trimmed = pid.trim().to_string();
                if get_persona_by_id_conn(&tx, &pid_trimmed)?.is_none() {
                    return Err("Personaggio utente selezionato non trovato.".to_string());
                }
                story.user_persona_id = pid_trimmed;
            }

            if let Some(char_ids) = patch.active_character_ids {
                if char_ids.is_empty() {
                    return Err("Seleziona almeno un personaggio AI per la scena.".to_string());
                }
                let valid_chars = existing_character_ids_set(&tx)?;
                let mut dedup = Vec::new();
                let mut seen = HashSet::new();
                for cid in char_ids {
                    if !valid_chars.contains(&cid) {
                        return Err(format!("Personaggio AI inesistente: {cid}"));
                    }
                    if seen.insert(cid.clone()) {
                        dedup.push(cid);
                    }
                }
                story.active_character_ids = dedup;
            }

            if let Some(explicit_mode) = patch.explicit_mode {
                story.settings.explicit_mode = explicit_mode;
            }
            if let Some(style) = patch.literary_style {
                story.settings.literary_style = normalize_literary_style(&style)?;
            }
            if let Some(custom_prompt) = patch.custom_style_prompt {
                story.settings.custom_style_prompt = custom_prompt;
            }
            if let Some(pov) = patch.pov {
                story.settings.pov = validate_pov(&pov)?;
            }
            if let Some(resp_len) = patch.response_length {
                story.settings.response_length = validate_response_length(&resp_len)?;
            }
            if let Some(creativity) = patch.creativity {
                story.settings.creativity = validate_creativity(&creativity)?;
            }
            if let Some(pre_turn) = patch.pre_turn_director {
                story.settings.pre_turn_director = pre_turn;
            }
            if let Some(lore_ev) = patch.lore_events_enabled {
                story.settings.lore_events_enabled = lore_ev;
            }
            if let Some(freq) = patch.lore_events_frequency {
                story.settings.lore_events_frequency = validate_lore_events_frequency(&freq)?;
            }
            if let Some(auto_lore) = patch.auto_lore_archive {
                story.settings.auto_lore_archive = auto_lore;
            }

            let now = utc_now_iso();
            let active_json = serde_json::to_string(&story.active_character_ids)
                .map_err(|e| format!("Errore serializzazione personaggi attivi: {e}"))?;
            let settings_json = serde_json::to_string(&story.settings)
                .map_err(|e| format!("Errore serializzazione impostazioni: {e}"))?;

            tx.execute(
                "UPDATE stories SET title = ?1, user_persona_id = ?2, active_character_ids_json = ?3, settings_json = ?4, updated_at = ?5 WHERE id = ?6",
                params![
                    story.title,
                    story.user_persona_id,
                    active_json,
                    settings_json,
                    now,
                    story_id
                ],
            )
            .map_err(|e| format!("Impossibile aggiornare le impostazioni della storia: {e}"))?;

            let updated = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata dopo aggiornamento.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit impostazioni storia: {e}"))?;
            Ok(updated)
        })
    }

    pub fn delete_story(&self, story_id: &str) -> Result<DeleteResult, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let exists: Option<String> = tx
                .query_row("SELECT id FROM stories WHERE id = ?1", params![story_id], |r| r.get(0))
                .optional()
                .map_err(|e| format!("Errore verifica storia: {e}"))?;
            if exists.is_none() {
                return Err("Storia non trovata.".to_string());
            }

            let total: i64 = tx
                .query_row("SELECT COUNT(*) FROM stories", [], |r| r.get(0))
                .map_err(|e| format!("Errore conteggio storie: {e}"))?;
            if total <= 1 {
                return Err("Impossibile eliminare l'ultima storia rimasta.".to_string());
            }

            tx.execute("DELETE FROM stories WHERE id = ?1", params![story_id])
                .map_err(|e| format!("Impossibile eliminare la storia: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit eliminazione storia: {e}"))?;
            Ok(DeleteResult {
                deleted: true,
                id: story_id.to_string(),
            })
        })
    }

    pub fn edit_message(&self, story_id: &str, message_id: &str, content: &str) -> Result<Message, String> {
        let trimmed = content.trim().to_string();
        if trimmed.is_empty() {
            return Err("Il contenuto del messaggio non può essere vuoto.".to_string());
        }

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let mut msg = get_message_by_id_conn(&tx, story_id, message_id)?
                .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

            if msg.variants.is_empty() {
                msg.variants.push(trimmed);
                msg.active_variant = 0;
            } else {
                let idx = msg.active_variant.min(msg.variants.len() - 1);
                msg.variants[idx] = trimmed;
                msg.active_variant = idx;
            }

            let variants_json = serde_json::to_string(&msg.variants)
                .map_err(|e| format!("Errore serializzazione varianti: {e}"))?;
            tx.execute(
                "UPDATE messages SET variants_json = ?1, active_variant = ?2 WHERE id = ?3 AND story_id = ?4",
                params![variants_json, msg.active_variant as i64, message_id, story_id],
            )
            .map_err(|e| format!("Impossibile modificare il messaggio: {e}"))?;
            crate::story_history::mark_variant_complete(&tx, message_id, msg.active_variant)?;
            msg.interrupted = false;

            tx.execute(
                "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                params![utc_now_iso(), story_id],
            )
            .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit modifica messaggio: {e}"))?;
            Ok(msg)
        })
    }

    pub fn set_message_variant(
        &self,
        story_id: &str,
        message_id: &str,
        variant_index: usize,
    ) -> Result<Message, String> {
        self.switch_message_variant(story_id, message_id, variant_index)
    }

    pub fn rewind_story(&self, story_id: &str, to_message_id: &str) -> Result<Story, String> {
        Ok(self.rewind_story_full(story_id, to_message_id)?.story)
    }

    // ------------------------------------------------------------------
    // Memoria & Lorebook
    // ------------------------------------------------------------------
    pub fn update_memory(&self, story_id: &str, input: MemoryUpdateInput) -> Result<StoryMemory, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione SQLite: {e}"))?;

            let story = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;

            let now = utc_now_iso();
            let next_mem = StoryMemory {
                summary: input.summary,
                director_notes: input.director_notes,
                locked_by_user: input.locked_by_user.unwrap_or(story.memory.locked_by_user),
                updated_at: now.clone(),
                // Gli appunti corretti a mano valgono fin qui: il Regista riparte da adesso.
                seen_until: story.messages.last().map(|m| m.id.clone()),
            };
            let mem_json = serde_json::to_string(&next_mem)
                .map_err(|e| format!("Errore serializzazione memoria: {e}"))?;

            tx.execute(
                "UPDATE stories SET memory_json = ?1, updated_at = ?2 WHERE id = ?3",
                params![mem_json, now, story_id],
            )
            .map_err(|e| format!("Impossibile salvare la memoria della storia: {e}"))?;
            crate::story_history::keep_user_memory_on_rewrite(&tx, story_id, &mem_json)?;

            tx.commit()
                .map_err(|e| format!("Errore commit memoria: {e}"))?;
            Ok(next_mem)
        })
    }

    pub fn list_lorebook(&self, story_id: &str) -> Result<Vec<LorebookEntry>, String> {
        self.with_conn(|conn| {
            ensure_story_exists_conn(conn, story_id)?;
            load_story_lorebook_conn(conn, story_id)
        })
    }

    pub fn create_lorebook_entry(
        &self,
        story_id: &str,
        input: LorebookInput,
    ) -> Result<LorebookEntry, String> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err("Il titolo della voce Lorebook è obbligatorio.".to_string());
        }
        if title.chars().count() > 160 {
            return Err("Il titolo della voce Lorebook non può superare 160 caratteri.".to_string());
        }

        self.with_conn(|conn| {
            ensure_story_exists_conn(conn, story_id)?;

            let eid = new_id("lore");
            let keywords: Vec<String> = input
                .keywords
                .into_iter()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect();
            let kw_json = serde_json::to_string(&keywords)
                .map_err(|e| format!("Errore serializzazione parole chiave: {e}"))?;
            let content = input.content.trim().to_string();

            conn.execute(
                "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    eid,
                    story_id,
                    title,
                    kw_json,
                    content,
                    if input.enabled { 1 } else { 0 },
                    if input.always_active { 1 } else { 0 }
                ],
            )
            .map_err(|e| format!("Impossibile creare la voce Lorebook: {e}"))?;

            Ok(LorebookEntry {
                id: eid,
                title,
                keywords,
                content,
                enabled: input.enabled,
                always_active: input.always_active,
                origin_message_id: None,
            })
        })
    }

    pub fn update_lorebook_entry(
        &self,
        story_id: &str,
        entry_id: &str,
        input: LorebookInput,
    ) -> Result<LorebookEntry, String> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err("Il titolo della voce Lorebook è obbligatorio.".to_string());
        }
        if title.chars().count() > 160 {
            return Err("Il titolo della voce Lorebook non può superare 160 caratteri.".to_string());
        }

        self.with_conn(|conn| {
            ensure_story_exists_conn(conn, story_id)?;
            let exists: Option<String> = conn
                .query_row(
                    "SELECT id FROM lorebook_entries WHERE id = ?1 AND story_id = ?2",
                    params![entry_id, story_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("Errore ricerca voce Lorebook: {e}"))?;
            if exists.is_none() {
                return Err("Voce Lorebook non trovata.".to_string());
            }

            let keywords: Vec<String> = input
                .keywords
                .into_iter()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect();
            let kw_json = serde_json::to_string(&keywords)
                .map_err(|e| format!("Errore serializzazione parole chiave: {e}"))?;
            let content = input.content.trim().to_string();

            conn.execute(
                "UPDATE lorebook_entries SET title = ?1, keywords_json = ?2, content = ?3, enabled = ?4, always_active = ?5, origin_variant = NULL WHERE id = ?6 AND story_id = ?7",
                params![
                    title,
                    kw_json,
                    content,
                    if input.enabled { 1 } else { 0 },
                    if input.always_active { 1 } else { 0 },
                    entry_id,
                    story_id
                ],
            )
            .map_err(|e| format!("Impossibile aggiornare la voce Lorebook: {e}"))?;

            Ok(LorebookEntry {
                id: entry_id.to_string(),
                title,
                keywords,
                content,
                enabled: input.enabled,
                always_active: input.always_active,
                origin_message_id: None,
            })
        })
    }

    pub fn delete_lorebook_entry(
        &self,
        story_id: &str,
        entry_id: &str,
    ) -> Result<DeleteResult, String> {
        self.with_conn(|conn| {
            ensure_story_exists_conn(conn, story_id)?;
            let affected = conn
                .execute(
                    "DELETE FROM lorebook_entries WHERE id = ?1 AND story_id = ?2",
                    params![entry_id, story_id],
                )
                .map_err(|e| format!("Impossibile eliminare la voce Lorebook: {e}"))?;
            if affected == 0 {
                return Err("Voce Lorebook non trovata.".to_string());
            }
            Ok(DeleteResult {
                deleted: true,
                id: entry_id.to_string(),
            })
        })
    }

    // ------------------------------------------------------------------
    // Messaggi streaming & memoria Regista (Fase 3)
    // ------------------------------------------------------------------
    pub fn pick_speaker_for_story(
        &self,
        story_id: &str,
        target_character_id: Option<&str>,
    ) -> Result<Character, String> {
        self.with_conn(|conn| {
            let story = get_story_by_id_conn(conn, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;
            pick_speaker_conn(conn, &story, target_character_id)
        })
    }

    pub fn append_message(
        &self,
        story_id: &str,
        role: &str,
        speaker_id: &str,
        speaker_name: &str,
        avatar_initials: &str,
        avatar_accent: &str,
        content: &str,
    ) -> Result<Message, String> {
        if role != "user" && role != "assistant" {
            return Err("Ruolo messaggio non valido.".to_string());
        }
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione aggiunta messaggio: {e}"))?;
            ensure_story_exists_conn(&tx, story_id)?;

            let max_pos: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(position), -1) FROM messages WHERE story_id = ?1",
                    params![story_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Errore lettura posizione messaggi: {e}"))?;

            let msg_id = new_id("msg");
            let hhmm = local_hhmm();
            let variants = vec![content.to_string()];
            let variants_json = serde_json::to_string(&variants)
                .map_err(|e| format!("Errore serializzazione messaggio: {e}"))?;

            tx.execute(
                "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10)",
                params![
                    msg_id,
                    story_id,
                    max_pos + 1,
                    role,
                    speaker_id,
                    speaker_name,
                    avatar_initials,
                    avatar_accent,
                    variants_json,
                    hhmm
                ],
            )
            .map_err(|e| format!("Impossibile salvare il messaggio: {e}"))?;

            tx.execute(
                "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                params![utc_now_iso(), story_id],
            )
            .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

            let msg = get_message_by_id_conn(&tx, story_id, &msg_id)?
                .ok_or_else(|| "Messaggio appena inserito non trovato.".to_string())?;
            tx.commit()
                .map_err(|e| format!("Errore commit messaggio: {e}"))?;
            Ok(msg)
        })
    }

    pub fn add_message_variant(
        &self,
        story_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione nuova variante: {e}"))?;

            let mut msg = get_message_by_id_conn(&tx, story_id, message_id)?
                .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

            msg.variants.push(content.to_string());
            msg.active_variant = msg.variants.len() - 1;

            let variants_json = serde_json::to_string(&msg.variants)
                .map_err(|e| format!("Errore serializzazione varianti: {e}"))?;

            tx.execute(
                "UPDATE messages SET variants_json = ?1, active_variant = ?2 WHERE id = ?3 AND story_id = ?4",
                params![variants_json, msg.active_variant as i64, message_id, story_id],
            )
            .map_err(|e| format!("Impossibile aggiungere la nuova variante: {e}"))?;

            tx.execute(
                "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                params![utc_now_iso(), story_id],
            )
            .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit nuova variante: {e}"))?;
            Ok(msg)
        })
    }

    pub fn update_message_variant_text(
        &self,
        story_id: &str,
        message_id: &str,
        variant_index: usize,
        content: &str,
    ) -> Result<(), String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione aggiornamento testo variante: {e}"))?;

            let mut msg = get_message_by_id_conn(&tx, story_id, message_id)?
                .ok_or_else(|| "Messaggio non trovato in questa storia.".to_string())?;

            if variant_index >= msg.variants.len() {
                return Err("Indice variante non valido.".to_string());
            }
            msg.variants[variant_index] = content.to_string();

            let variants_json = serde_json::to_string(&msg.variants)
                .map_err(|e| format!("Errore serializzazione varianti: {e}"))?;

            tx.execute(
                "UPDATE messages SET variants_json = ?1 WHERE id = ?2 AND story_id = ?3",
                params![variants_json, message_id, story_id],
            )
            .map_err(|e| format!("Impossibile aggiornare il testo della variante: {e}"))?;

            tx.execute(
                "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                params![utc_now_iso(), story_id],
            )
            .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit testo variante: {e}"))?;
            Ok(())
        })
    }

    /// Rimuove un messaggio placeholder se tutte le sue varianti risultano vuote
    /// (es. generazione interrotta dall'utente prima dell'emissione del primo token al turno 1).
    pub fn delete_empty_message_if_present(
        &self,
        story_id: &str,
        message_id: &str,
    ) -> Result<bool, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione pulizia messaggio vuoto: {e}"))?;
            let Some(msg) = get_message_by_id_conn(&tx, story_id, message_id)? else {
                return Ok(false);
            };
            let is_empty = msg.variants.iter().all(|v| v.trim().is_empty());
            if !is_empty {
                return Ok(false);
            }
            let deleted = tx
                .execute(
                    "DELETE FROM messages WHERE id = ?1 AND story_id = ?2",
                    params![message_id, story_id],
                )
                .map_err(|e| format!("Impossibile rimuovere il messaggio vuoto: {e}"))?;
            if deleted > 0 {
                tx.execute(
                    "UPDATE stories SET updated_at = ?1 WHERE id = ?2",
                    params![utc_now_iso(), story_id],
                )
                .map_err(|e| format!("Errore aggiornamento data storia: {e}"))?;
            }
            tx.commit()
                .map_err(|e| format!("Errore commit pulizia messaggio vuoto: {e}"))?;
            Ok(deleted > 0)
        })
    }

    /// Aggiorna forzatamente la memoria della storia su richiesta esplicita dell'utente («Rigenera Memoria»),
    /// preservando lo stato del blocco `locked_by_user`.
    pub fn force_apply_director_memory_update(
        &self,
        story_id: &str,
        summary: &str,
        director_notes: &str,
    ) -> Result<StoryMemory, String> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione rigenerazione memoria Regista: {e}"))?;

            let story = get_story_by_id_conn(&tx, story_id)?
                .ok_or_else(|| "Storia non trovata.".to_string())?;

            let now = utc_now_iso();
            let next_mem = StoryMemory {
                summary: summary.trim().to_string(),
                director_notes: director_notes.trim().to_string(),
                locked_by_user: story.memory.locked_by_user,
                updated_at: now.clone(),
                seen_until: story.messages.last().map(|m| m.id.clone()),
            };
            let mem_json = serde_json::to_string(&next_mem)
                .map_err(|e| format!("Errore serializzazione memoria Regista: {e}"))?;

            tx.execute(
                "UPDATE stories SET memory_json = ?1, updated_at = ?2 WHERE id = ?3",
                params![mem_json, now, story_id],
            )
            .map_err(|e| format!("Impossibile rigenerare la memoria Regista: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit rigenerazione memoria Regista: {e}"))?;
            Ok(next_mem)
        })
    }

    // ------------------------------------------------------------------
    // Modelli AI installati (Fase 3+4)
    // ------------------------------------------------------------------
    pub fn list_installed_models(&self) -> Result<Vec<InstalledModel>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, role, name, file_path, COALESCE(mmproj_path, ''), size_bytes, mem_estimated_mb, source, is_active, added_at
                     FROM installed_models ORDER BY is_active DESC, added_at DESC, rowid DESC",
                )
                .map_err(|e| format!("Errore query modelli installati: {e}"))?;
            let rows = stmt
                .query_map(params![], row_to_installed_model)
                .map_err(|e| format!("Errore lettura modelli installati: {e}"))?;

            let mut out = Vec::new();
            for r in rows {
                out.push(r.map_err(|e| format!("Errore riga modello installato: {e}"))?);
            }
            Ok(out)
        })
    }

    pub fn get_installed_model(&self, id: &str) -> Result<Option<InstalledModel>, String> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, role, name, file_path, COALESCE(mmproj_path, ''), size_bytes, mem_estimated_mb, source, is_active, added_at
                 FROM installed_models WHERE id = ?1",
                params![id],
                row_to_installed_model,
            )
            .optional()
            .map_err(|e| format!("Errore lettura modello installato: {e}"))
        })
    }

    pub fn get_active_model(&self, role: &str) -> Result<Option<InstalledModel>, String> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, role, name, file_path, COALESCE(mmproj_path, ''), size_bytes, mem_estimated_mb, source, is_active, added_at
                 FROM installed_models WHERE role = ?1 AND is_active = 1 LIMIT 1",
                params![role],
                row_to_installed_model,
            )
            .optional()
            .map_err(|e| format!("Errore lettura modello attivo: {e}"))
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_installed_model(
        &self,
        id: &str,
        role: &str,
        name: &str,
        file_path: &str,
        size_bytes: u64,
        mem_estimated_mb: u64,
        source: &str,
    ) -> Result<InstalledModel, String> {
        self.upsert_installed_model_with_mmproj(
            id,
            role,
            name,
            file_path,
            "",
            size_bytes,
            mem_estimated_mb,
            source,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_installed_model_with_mmproj(
        &self,
        id: &str,
        role: &str,
        name: &str,
        file_path: &str,
        mmproj_path: &str,
        size_bytes: u64,
        mem_estimated_mb: u64,
        source: &str,
    ) -> Result<InstalledModel, String> {
        if role != "actor" && role != "director" && role != "vision" {
            return Err("Il ruolo del modello deve essere 'actor', 'director' oppure 'vision'.".to_string());
        }
        let clean_id = id.trim();
        let clean_name = name.trim();
        let clean_mmproj = mmproj_path.trim();
        if clean_id.is_empty() || clean_name.is_empty() {
            return Err("Identificativo e nome del modello sono obbligatori.".to_string());
        }

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione salvataggio modello: {e}"))?;

            let existing_active: Option<i64> = tx
                .query_row(
                    "SELECT is_active FROM installed_models WHERE id = ?1",
                    params![clean_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("Errore verifica stato attivo modello: {e}"))?;

            let is_active_int = existing_active.unwrap_or(0);
            let added_at = utc_now_iso();
            let size_i64 = size_bytes.min(i64::MAX as u64) as i64;
            let mem_i64 = mem_estimated_mb.min(i64::MAX as u64) as i64;

            tx.execute(
                "INSERT OR REPLACE INTO installed_models(id, role, name, file_path, mmproj_path, size_bytes, mem_estimated_mb, source, is_active, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    clean_id,
                    role,
                    clean_name,
                    file_path,
                    clean_mmproj,
                    size_i64,
                    mem_i64,
                    source,
                    is_active_int,
                    added_at
                ],
            )
            .map_err(|e| format!("Impossibile registrare il modello nel database: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit modello installato: {e}"))?;

            Ok(InstalledModel {
                id: clean_id.to_string(),
                role: role.to_string(),
                name: clean_name.to_string(),
                file_path: file_path.to_string(),
                mmproj_path: clean_mmproj.to_string(),
                size_bytes,
                mem_estimated_mb,
                source: source.to_string(),
                is_active: is_active_int != 0,
                added_at,
            })
        })
    }

    pub fn set_active_model(&self, id: &str, role: &str) -> Result<Option<InstalledModel>, String> {
        if role != "actor" && role != "director" && role != "vision" {
            return Err("Ruolo modello non valido (usa 'actor', 'director' o 'vision').".to_string());
        }

        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Errore transazione attivazione modello: {e}"))?;

            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM installed_models WHERE id = ?1 AND role = ?2",
                    params![id, role],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| format!("Errore verifica modello da attivare: {e}"))?;

            if exists.is_none() {
                return Ok(None);
            }

            tx.execute(
                "UPDATE installed_models SET is_active = 0 WHERE role = ?1",
                params![role],
            )
            .map_err(|e| format!("Errore azzeramento modelli attivi per ruolo: {e}"))?;

            tx.execute(
                "UPDATE installed_models SET is_active = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(|e| format!("Errore attivazione modello: {e}"))?;

            let activated = tx
                .query_row(
                    "SELECT id, role, name, file_path, COALESCE(mmproj_path, ''), size_bytes, mem_estimated_mb, source, is_active, added_at
                     FROM installed_models WHERE id = ?1",
                    params![id],
                    row_to_installed_model,
                )
                .optional()
                .map_err(|e| format!("Errore lettura modello attivato: {e}"))?;

            tx.commit()
                .map_err(|e| format!("Errore commit attivazione modello: {e}"))?;
            Ok(activated)
        })
    }

    pub fn set_model_name(&self, id: &str, name: &str) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE installed_models SET name = ?1 WHERE id = ?2",
                params![name, id],
            )
            .map_err(|e| format!("Impossibile aggiornare il nome del modello: {e}"))?;
            Ok(())
        })
    }

    pub fn set_model_mmproj_path(&self, id: &str, mmproj_path: &str) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE installed_models SET mmproj_path = ?1 WHERE id = ?2",
                params![mmproj_path.trim(), id.trim()],
            )
            .map_err(|e| format!("Impossibile aggiornare il modulo visivo mmproj: {e}"))?;
            Ok(())
        })
    }

    pub fn delete_installed_model(&self, id: &str) -> Result<bool, String> {
        self.with_conn(|conn| {
            let affected = conn
                .execute("DELETE FROM installed_models WHERE id = ?1", params![id])
                .map_err(|e| format!("Impossibile eliminare il modello dal database: {e}"))?;
            Ok(affected > 0)
        })
    }
}

fn row_to_installed_model(r: &rusqlite::Row<'_>) -> rusqlite::Result<InstalledModel> {
    Ok(InstalledModel {
        id: r.get(0)?,
        role: r.get(1)?,
        name: r.get(2)?,
        file_path: r.get(3)?,
        mmproj_path: r.get(4)?,
        size_bytes: r.get::<_, i64>(5)?.max(0) as u64,
        mem_estimated_mb: r.get::<_, i64>(6)?.max(0) as u64,
        source: r.get(7)?,
        is_active: r.get::<_, i64>(8)? != 0,
        added_at: r.get(9)?,
    })
}

pub fn pick_speaker_conn(
    conn: &Connection,
    story: &Story,
    target_character_id: Option<&str>,
) -> Result<Character, String> {
    if let Some(target_id) = target_character_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(ch) = get_character_by_id_conn(conn, target_id)? {
            return Ok(ch);
        }
    }

    let mut active_chars = Vec::new();
    for cid in &story.active_character_ids {
        if let Some(ch) = get_character_by_id_conn(conn, cid)? {
            active_chars.push(ch);
        }
    }

    if active_chars.is_empty() {
        let all_chars = list_characters_conn(conn)?;
        return all_chars.into_iter().next().ok_or_else(|| {
            "Nessun personaggio AI disponibile: crea o seleziona un personaggio prima di inviare un messaggio."
                .to_string()
        });
    }

    if active_chars.len() == 1 {
        return Ok(active_chars.remove(0));
    }

    if let Some(last_ai) = story.messages.iter().rev().find(|m| m.role == "assistant") {
        if let Some(alt) = active_chars.iter().find(|c| c.id != last_ai.speaker_id) {
            return Ok(alt.clone());
        }
    }

    Ok(active_chars.remove(0))
}

// ======================================================================
// Helper di connessione condivisi tra db.rs, migration.rs e simulator.rs
// ======================================================================

pub fn configure_connection(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        ",
    )
    .map_err(|e| format!("Impossibile configurare la connessione SQLite: {e}"))
}

pub fn init_tables_conn(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS preferences (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS personas (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            role_summary TEXT NOT NULL DEFAULT '',
            appearance TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            avatar_initials TEXT NOT NULL DEFAULT 'TU',
            avatar_accent TEXT NOT NULL DEFAULT '#8E8578',
            is_default INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS characters (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            subtitle TEXT NOT NULL DEFAULT '',
            avatar_initials TEXT NOT NULL DEFAULT 'AI',
            avatar_accent TEXT NOT NULL DEFAULT '#D4A359',
            appearance TEXT NOT NULL DEFAULT '',
            personality TEXT NOT NULL DEFAULT '',
            speech_style TEXT NOT NULL DEFAULT '',
            boundaries TEXT NOT NULL DEFAULT '',
            opening_message TEXT NOT NULL DEFAULT '',
            tags_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS scenarios (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            setting TEXT NOT NULL DEFAULT '',
            atmosphere TEXT NOT NULL DEFAULT '',
            opening_premise TEXT NOT NULL DEFAULT '',
            default_style TEXT NOT NULL DEFAULT 'gotico',
            default_explicit INTEGER NOT NULL DEFAULT 0,
            recommended_character_ids_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS stories (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            scenario_id TEXT,
            user_persona_id TEXT NOT NULL,
            active_character_ids_json TEXT NOT NULL DEFAULT '[]',
            settings_json TEXT NOT NULL,
            memory_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS messages (
            id TEXT PRIMARY KEY,
            story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
            position INTEGER NOT NULL,
            role TEXT NOT NULL,
            speaker_id TEXT NOT NULL,
            speaker_name TEXT NOT NULL,
            avatar_initials TEXT NOT NULL,
            avatar_accent TEXT NOT NULL,
            active_variant INTEGER NOT NULL DEFAULT 0,
            variants_json TEXT NOT NULL,
            timestamp_label TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS lorebook_entries (
            id TEXT PRIMARY KEY,
            story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            keywords_json TEXT NOT NULL DEFAULT '[]',
            content TEXT NOT NULL DEFAULT '',
            enabled INTEGER NOT NULL DEFAULT 1,
            always_active INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS installed_models (
            id TEXT PRIMARY KEY,
            role TEXT NOT NULL,
            name TEXT NOT NULL,
            file_path TEXT NOT NULL,
            mmproj_path TEXT NOT NULL DEFAULT '',
            size_bytes INTEGER NOT NULL DEFAULT 0,
            mem_estimated_mb INTEGER NOT NULL DEFAULT 0,
            source TEXT NOT NULL DEFAULT 'local',
            is_active INTEGER NOT NULL DEFAULT 0,
            added_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS lan_paired_devices (
            device_id TEXT PRIMARY KEY,
            device_name TEXT NOT NULL,
            client_ip TEXT NOT NULL DEFAULT '',
            token_salt_hex TEXT NOT NULL,
            token_hash_hex TEXT NOT NULL,
            paired_at TEXT NOT NULL,
            last_seen_at TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| format!("Impossibile inizializzare le tabelle SQLite: {e}"))
}

pub fn init_indexes_conn(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_messages_story_pos
            ON messages(story_id, position);
        ",
    )
    .map_err(|e| format!("Impossibile creare gli indici SQLite: {e}"))
}

pub fn upsert_lan_paired_device_conn(conn: &Connection, dev: &StoredLanPairedDevice) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO lan_paired_devices(
            device_id, device_name, client_ip, token_salt_hex, token_hash_hex, paired_at, last_seen_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            dev.device_id,
            dev.device_name,
            dev.client_ip,
            dev.token_salt_hex,
            dev.token_hash_hex,
            dev.paired_at,
            dev.last_seen_at,
        ],
    )
    .map(|_| ())
    .map_err(|e| format!("Impossibile salvare il dispositivo abbinato: {e}"))
}

pub fn init_schema_conn(conn: &Connection) -> Result<(), String> {
    init_tables_conn(conn)?;
    ensure_installed_models_mmproj_column(conn)?;
    init_indexes_conn(conn)?;
    crate::story_history::ensure_history_schema(conn)
}

fn ensure_installed_models_mmproj_column(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(installed_models);")
        .map_err(|e| format!("Errore ispezione tabella installed_models: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| format!("Errore lettura colonne installed_models: {e}"))?;
    let mut has_mmproj = false;
    for col in rows {
        if col.map_err(|e| format!("Errore colonna installed_models: {e}"))? == "mmproj_path" {
            has_mmproj = true;
            break;
        }
    }
    if !has_mmproj {
        conn.execute_batch(
            "ALTER TABLE installed_models ADD COLUMN mmproj_path TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| format!("Errore aggiornamento colonna installed_models.mmproj_path: {e}"))?;
    }
    Ok(())
}

pub fn seed_if_empty_conn(conn: &mut Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM personas", [], |r| r.get(0))
        .map_err(|e| format!("Errore verifica dati iniziali: {e}"))?;
    if count > 0 {
        return Ok(());
    }

    let now = utc_now_iso();
    let tx = conn
        .transaction()
        .map_err(|e| format!("Errore avvio transazione seed iniziale: {e}"))?;

    let default_prefs_json = serde_json::to_string(&StoredUiPreferences {
        theme: Some("dark".to_string()),
        font_family: Some("serif".to_string()),
        font_size_px: Some(17),
        line_height: Some(1.75),
    })
    .map_err(|e| format!("Errore serializzazione preferenze seed: {e}"))?;

    tx.execute(
        "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
        params!["ui_preferences", default_prefs_json],
    )
    .map_err(|e| format!("Errore seed ui_preferences: {e}"))?;

    tx.execute(
        "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
        params!["director_enabled", "true"],
    )
    .map_err(|e| format!("Errore seed director_enabled: {e}"))?;

    // Personas
    tx.execute(
        "INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            "persona_viaggiatore",
            "Matteo Ferri",
            "Restauratore di manoscritti antichi, osservatore pacato e determinato.",
            "Cappotto scuro di lana, valigetta di cuoio vissuta, mani segnate dall'inchiostro.",
            "L'AI non deve mai parlare o agire al posto di Matteo.",
            "MF",
            "#8E8578",
            1i64,
            now
        ],
    )
    .map_err(|e| format!("Errore seed persona_viaggiatore: {e}"))?;

    tx.execute(
        "INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            "persona_giornalista",
            "Giulia Visconti",
            "Giornalista culturale curiosa, diretta e attenta ai dettagli fuori posto.",
            "Trench chiaro, taccuino rilegato in tela, sguardo vivace e mai arrendevole.",
            "Adatta a contesti contemporanei, noir o intimisti. L'AI non deve mai impersonarla.",
            "GV",
            "#A88B6E",
            0i64,
            now
        ],
    )
    .map_err(|e| format!("Errore seed persona_giornalista: {e}"))?;

    // Characters
    let elena_tags = serde_json::to_string(&vec!["Gotico", "Venezia", "Mistero"])
        .map_err(|e| format!("Errore serializzazione tag seed: {e}"))?;
    tx.execute(
        "INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            "char_elena",
            "Contessa Elena Valenti",
            "Antiquaria veneziana dal passato oscuro",
            "EV",
            "#D4A359",
            "Capelli corvini raccolti con un fermaglio d'argento, sguardo color ambra, abito di velluto scuro.",
            "Colta, misurata, ironica e leale solo con chi supera la sua diffidenza. Non si lascia intimorire.",
            "Italiano elegante e controllato, frasi ben ritmate, pause cariche di sottintesi.",
            "Mantiene coerenza psicologica; anche in modalità esplicita conserva eleganza e consenso esplicito.",
            "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia.* «Non mi aspettavo una visita a quest'ora. Accomodati pure, ma dimmi subito se porti notizie o soltanto altri segreti.»",
            elena_tags,
            now
        ],
    )
    .map_err(|e| format!("Errore seed char_elena: {e}"))?;

    let lorenzo_tags = serde_json::to_string(&vec!["Multi-personaggio", "Archivio", "Noir"])
        .map_err(|e| format!("Errore serializzazione tag seed: {e}"))?;
    tx.execute(
        "INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            "char_lorenzo",
            "Lorenzo Bellini",
            "Archivista scettico e fidato collaboratore di Elena",
            "LB",
            "#7EA6B8",
            "Occhiali dalla montatura sottile, giacca di tweed leggermente stropicciata, taccuino sempre a portata di mano.",
            "Pragmatico, diffidente verso gli sconosciuti, protettivo nei confronti degli archivi di famiglia.",
            "Tono asciutto, preciso, interviene con osservazioni pratiche e domande taglienti.",
            "Resta fedele al suo ruolo di spalla logica; evita toni sopra le righe.",
            "*Richiuse lentamente il registro che aveva sul leggio e incrociò le braccia.* «Se riguarda il fondo San Samuele, temo che la risposta sia già stata archiviata cinquant'anni fa.»",
            lorenzo_tags,
            now
        ],
    )
    .map_err(|e| format!("Errore seed char_lorenzo: {e}"))?;

    let clara_tags = serde_json::to_string(&vec!["Intimista", "Contemporaneo", "Teatro"])
        .map_err(|e| format!("Errore serializzazione tag seed: {e}"))?;
    tx.execute(
        "INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            "char_clara",
            "Clara Moretti",
            "Pianista solitaria di un piccolo teatro di provincia",
            "CM",
            "#C97D8A",
            "Capelli castani mossi sulle spalle, scialle color borgogna, mani affusolate e sguardo intenso.",
            "Sensibile, diretta nei momenti che contano, ama la sincerità e detesta le frasi fatte.",
            "Italiano caldo, intimista, naturale e ricco di dettagli sensoriali.",
            "Ritmo lento e autentico; in modalità esplicita privilegia intensità emotiva e cura espressiva.",
            "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, osservando la sala vuota illuminata solo da una lampada di servizio.* «Credevo fossi andato via già al primo atto. Siediti pure qui vicino.»",
            clara_tags,
            now
        ],
    )
    .map_err(|e| format!("Errore seed char_clara: {e}"))?;

    // Scenarios
    let rec_venezia = serde_json::to_string(&vec!["char_elena", "char_lorenzo"])
        .map_err(|e| format!("Errore serializzazione rec_venezia: {e}"))?;
    tx.execute(
        "INSERT INTO scenarios(id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            "scen_palazzo_venezia",
            "Palazzo Valenti sotto la pioggia",
            "Venezia, tardo autunno. Un salone affacciato sul Rio dei Mendicanti, illuminato dal camino e da lampade d'ottone.",
            "Pioggia insistente sui vetri, odore di carta antica, cera d'api e segreti custoditi da generazioni.",
            "Un diario del 1784 è riapparso senza l'ultima pagina. Elena e Lorenzo vogliono capire chi l'ha strappata prima che torni l'alta marea.",
            "gotico",
            0i64,
            rec_venezia,
            now
        ],
    )
    .map_err(|e| format!("Errore seed scen_palazzo_venezia: {e}"))?;

    let rec_teatro = serde_json::to_string(&vec!["char_clara"])
        .map_err(|e| format!("Errore serializzazione rec_teatro: {e}"))?;
    tx.execute(
        "INSERT INTO scenarios(id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            "scen_teatro_chiuso",
            "Sipario chiuso dopo mezzanotte",
            "Un piccolo teatro dell'Ottocento chiuso al pubblico. Solo il palco è acceso, tra velluti rossi e profumo di legno vecchio.",
            "Silenzio complice, note sospese nell'aria, distanza che si accorcia lentamente.",
            "Dopo l'ultima prova generale, Clara resta sola sul palco e invita a restare finché non smette il temporale.",
            "intimista",
            0i64,
            rec_teatro,
            now
        ],
    )
    .map_err(|e| format!("Errore seed scen_teatro_chiuso: {e}"))?;

    // Stories
    let story1_settings = serde_json::to_string(&StorySettings {
        explicit_mode: false,
        literary_style: "gotico".to_string(),
        custom_style_prompt: String::new(),
        pov: "third_person".to_string(),
        response_length: "medium".to_string(),
        creativity: "balanced".to_string(),
        director_enabled: true,
        pre_turn_director: true,
        lore_events_enabled: true,
        lore_events_frequency: default_lore_events_frequency(),
        auto_lore_archive: true,
    })
    .map_err(|e| format!("Errore serializzazione settings story1: {e}"))?;
    let story1_memory = serde_json::to_string(&StoryMemory {
        summary: "Matteo Ferri ha raggiunto Palazzo Valenti sotto un temporale autunnale portando con sé il Diario di San Samuele, privo dell'ultima pagina. La Contessa Elena Valenti sospetta che qualcuno abbia già cercato il passaggio segreto; Lorenzo Bellini mantiene un atteggiamento guardingo.".to_string(),
        director_notes: "Alternare gli interventi di Elena (elegante, enigmatica) e Lorenzo (pragmatico). Non attribuire mai azioni o pensieri a Matteo.".to_string(),
        locked_by_user: false,
        updated_at: now.clone(),
        seen_until: None,
    })
    .map_err(|e| format!("Errore serializzazione memory story1: {e}"))?;
    tx.execute(
        "INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            "story_venezia_01",
            "Notte sul Rio dei Mendicanti",
            "scen_palazzo_venezia",
            "persona_viaggiatore",
            rec_venezia,
            story1_settings,
            story1_memory,
            now
        ],
    )
    .map_err(|e| format!("Errore seed story_venezia_01: {e}"))?;

    let story2_settings = serde_json::to_string(&StorySettings {
        explicit_mode: false,
        literary_style: "intimista".to_string(),
        custom_style_prompt: String::new(),
        pov: "third_person".to_string(),
        response_length: "medium".to_string(),
        creativity: "balanced".to_string(),
        director_enabled: true,
        pre_turn_director: true,
        lore_events_enabled: true,
        lore_events_frequency: default_lore_events_frequency(),
        auto_lore_archive: true,
    })
    .map_err(|e| format!("Errore serializzazione settings story2: {e}"))?;
    let story2_memory = serde_json::to_string(&StoryMemory {
        summary: "Il teatro è deserto dopo le prove generali. Clara Moretti ha invitato Giulia a fermarsi sul palco finché non passa il temporale.".to_string(),
        director_notes: "Privilegiare ritmo intimo, sguardi, suoni della pioggia sul tetto del teatro.".to_string(),
        locked_by_user: false,
        updated_at: now.clone(),
        seen_until: None,
    })
    .map_err(|e| format!("Errore serializzazione memory story2: {e}"))?;
    tx.execute(
        "INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            "story_teatro_02",
            "Sipario chiuso dopo mezzanotte",
            "scen_teatro_chiuso",
            "persona_giornalista",
            rec_teatro,
            story2_settings,
            story2_memory,
            now
        ],
    )
    .map_err(|e| format!("Errore seed story_teatro_02: {e}"))?;

    // Messages
    let msg_01_v = serde_json::to_string(&vec![
        "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia. Il fuoco del camino disegnava riflessi dorati lungo il velluto scuro del suo abito.* «Non mi aspettavo una visita a quest'ora, Matteo. Accomodati pure vicino al fuoco, ma dimmi subito se porti notizie... o soltanto altri segreti.»",
    ])
    .map_err(|e| format!("Errore serializzazione msg_01: {e}"))?;
    tx.execute(
        "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            "msg_01",
            "story_venezia_01",
            0i64,
            "assistant",
            "char_elena",
            "Contessa Elena Valenti",
            "EV",
            "#D4A359",
            0i64,
            msg_01_v,
            "12:58"
        ],
    )
    .map_err(|e| format!("Errore seed msg_01: {e}"))?;

    let msg_02_v = serde_json::to_string(&vec![
        "*Mi tolgo il cappotto bagnato, lo appoggio sulla spalliera della sedia e poso con cura il volume rilegato in pelle verde sul tavolo.* «Ho trovato il Diario di San Samuele nella biblioteca chiusa. Ma qualcuno ha strappato l'ultima pagina prima del mio arrivo.»",
    ])
    .map_err(|e| format!("Errore serializzazione msg_02: {e}"))?;
    tx.execute(
        "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            "msg_02",
            "story_venezia_01",
            1i64,
            "user",
            "persona_viaggiatore",
            "Matteo Ferri",
            "MF",
            "#8E8578",
            0i64,
            msg_02_v,
            "13:01"
        ],
    )
    .map_err(|e| format!("Errore seed msg_02: {e}"))?;

    let msg_03_v = serde_json::to_string(&vec![
        "*Lorenzo si fece avanti dall'ombra della libreria, sistemandosi gli occhiali con due dita mentre osservava la rilegatura in pelle verde senza toccarla.* «Strappata di netto o tagliata con una lama sottile? Perché fa tutta la differenza del mondo.» *Lanciò una breve occhiata verso Elena, che era rimasta immobile accanto al tavolo.* «Se è stata tagliata di recente, significa che chi la cercava è ancora a Venezia.»",
        "*Lorenzo aggrottò la fronte e si avvicinò al tavolo con passo misurato, sfiorando appena la copertina di pelle verde.* «Questo volume non avrebbe dovuto lasciare l'ala chiusa. Elena, te l'avevo detto che la serratura della galleria andava cambiata un mese fa.» *Si voltò poi verso Matteo con sguardo critico.* «Hai notato se qualcun altro ti ha seguito dal ponte?»",
    ])
    .map_err(|e| format!("Errore serializzazione msg_03: {e}"))?;
    tx.execute(
        "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            "msg_03",
            "story_venezia_01",
            2i64,
            "assistant",
            "char_lorenzo",
            "Lorenzo Bellini",
            "LB",
            "#7EA6B8",
            0i64,
            msg_03_v,
            "13:02"
        ],
    )
    .map_err(|e| format!("Errore seed msg_03: {e}"))?;

    let msg_t1_v = serde_json::to_string(&vec![
        "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, raccogliendosi lo scialle color borgogna attorno alle spalle. Fuori, la pioggia tamburellava sul tetto del teatro.* «Credevo fossi andata via già al primo atto. Se non hai fretta di affrontare il temporale, siediti pure qui vicino.»",
    ])
    .map_err(|e| format!("Errore serializzazione msg_t1: {e}"))?;
    tx.execute(
        "INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            "msg_t1",
            "story_teatro_02",
            0i64,
            "assistant",
            "char_clara",
            "Clara Moretti",
            "CM",
            "#C97D8A",
            0i64,
            msg_t1_v,
            "11:40"
        ],
    )
    .map_err(|e| format!("Errore seed msg_t1: {e}"))?;

    // Lorebook
    let kw_01 = serde_json::to_string(&vec!["diario", "pagina", "biblioteca", "manoscritto"])
        .map_err(|e| format!("Errore serializzazione lore_01: {e}"))?;
    tx.execute(
        "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            "lore_01",
            "story_venezia_01",
            "Il Diario di San Samuele",
            kw_01,
            "Manoscritto del 1784 rilegato in pelle verde scuro. L'ultima pagina conteneva la mappa delle chiuse sotto Palazzo Valenti.",
            1i64,
            0i64
        ],
    )
    .map_err(|e| format!("Errore seed lore_01: {e}"))?;

    let kw_02 = serde_json::to_string(&vec!["fermaglio", "argento", "stemma", "chiave"])
        .map_err(|e| format!("Errore serializzazione lore_02: {e}"))?;
    tx.execute(
        "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            "lore_02",
            "story_venezia_01",
            "Il Fermaglio d'Argento",
            kw_02,
            "Il fermaglio di Elena nasconde un piccolo sigillo a incastro che apre lo stipo segreto dello studio.",
            1i64,
            1i64
        ],
    )
    .map_err(|e| format!("Errore seed lore_02: {e}"))?;

    let kw_t1 = serde_json::to_string(&vec!["teatro", "pianoforte", "palco", "velluto"])
        .map_err(|e| format!("Errore serializzazione lore_t1: {e}"))?;
    tx.execute(
        "INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            "lore_t1",
            "story_teatro_02",
            "Il Palco del Teatro San Marco",
            kw_t1,
            "Un'unica lampada di servizio illumina il pianoforte a coda mentre la platea resta immersa nella penombra.",
            1i64,
            1i64
        ],
    )
    .map_err(|e| format!("Errore seed lore_t1: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Errore commit seed iniziale: {e}"))?;
    Ok(())
}

pub fn get_preferences_conn(conn: &Connection) -> Result<UiPreferences, String> {
    let mut prefs = UiPreferences::default();

    let raw_ui: Option<String> = conn
        .query_row(
            "SELECT value_json FROM preferences WHERE key = 'ui_preferences'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Errore lettura preferenze UI: {e}"))?;

    if let Some(json_str) = raw_ui {
        if let Ok(stored) = serde_json::from_str::<StoredUiPreferences>(&json_str) {
            if let Some(t) = stored.theme {
                let t_low = t.trim().to_ascii_lowercase();
                if t_low == "dark" || t_low == "light" || t_low == "auto" {
                    prefs.theme = t_low;
                }
            }
            if let Some(f) = stored.font_family {
                let f_low = f.trim().to_ascii_lowercase();
                if f_low == "serif" || f_low == "sans" {
                    prefs.font_family = f_low;
                }
            }
            if let Some(sz) = stored.font_size_px {
                prefs.font_size_px = sz.clamp(12, 28);
            }
            if let Some(lh) = stored.line_height {
                if lh.is_finite() {
                    prefs.line_height = lh.clamp(1.2, 2.4);
                }
            }
        }
    }

    let raw_layout: Option<String> = conn
        .query_row(
            "SELECT value_json FROM preferences WHERE key = 'ui_layout'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Errore lettura layout UI: {e}"))?;

    if let Some(json_str) = raw_layout {
        if let Ok(layout) = serde_json::from_str::<StoredUiLayout>(&json_str) {
            if let Some(l) = layout.left_collapsed {
                prefs.left_collapsed = l;
            }
            if let Some(r) = layout.right_collapsed {
                prefs.right_collapsed = r;
            }
            prefs.active_story_id = layout
                .active_story_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
        }
    }

    Ok(prefs)
}

pub fn get_director_enabled_conn(conn: &Connection) -> Result<bool, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value_json FROM preferences WHERE key = 'director_enabled'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Errore lettura stato AI Regista: {e}"))?;
    match raw {
        Some(val) => Ok(serde_json::from_str::<bool>(&val).unwrap_or(true)),
        None => Ok(true),
    }
}

pub fn parse_string_vec_lossy(raw: &str) -> Vec<String> {
    if let Ok(v) = serde_json::from_str::<Vec<serde_json::Value>>(raw) {
        return v
            .into_iter()
            .filter_map(|item| item.as_str().map(|s| s.to_string()))
            .collect();
    }
    Vec::new()
}

pub fn parse_variants_lossy(raw: &str) -> Vec<String> {
    if let Ok(v) = serde_json::from_str::<Vec<serde_json::Value>>(raw) {
        let out: Vec<String> = v
            .into_iter()
            .filter_map(|item| item.as_str().map(|s| s.to_string()))
            .collect();
        if !out.is_empty() {
            return out;
        }
    }
    vec![String::new()]
}

pub fn parse_story_settings_lossy(raw: &str) -> StorySettings {
    let mut settings = StorySettings::default();
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(v) = map.get("explicit_mode").and_then(|v| v.as_bool()) {
            settings.explicit_mode = v;
        }
        if let Some(v) = map.get("literary_style").and_then(|v| v.as_str()) {
            settings.literary_style = normalize_literary_style_lossy(Some(v), "gotico");
        }
        if let Some(v) = map.get("custom_style_prompt").and_then(|v| v.as_str()) {
            settings.custom_style_prompt = v.to_string();
        }
        if let Some(v) = map.get("pov").and_then(|v| v.as_str()) {
            if v == "third_person" || v == "first_person" {
                settings.pov = v.to_string();
            }
        }
        if let Some(v) = map.get("response_length").and_then(|v| v.as_str()) {
            if v == "short" || v == "medium" || v == "long" {
                settings.response_length = v.to_string();
            }
        }
        if let Some(v) = map.get("creativity").and_then(|v| v.as_str()) {
            if v == "precise" || v == "balanced" || v == "vivid" {
                settings.creativity = v.to_string();
            }
        }
        // «director_enabled» della singola storia non si legge più: il Regista serve a tutte le storie
        // e nessuna schermata permetterebbe di riaccenderlo.
        if let Some(v) = map.get("pre_turn_director").and_then(|v| v.as_bool()) {
            settings.pre_turn_director = v;
        }
        if let Some(v) = map.get("lore_events_enabled").and_then(|v| v.as_bool()) {
            settings.lore_events_enabled = v;
        }
        if let Some(v) = map.get("lore_events_frequency").and_then(|v| v.as_str()) {
            if let Ok(valid) = validate_lore_events_frequency(v) {
                settings.lore_events_frequency = valid;
            }
        }
        if let Some(v) = map.get("auto_lore_archive").and_then(|v| v.as_bool()) {
            settings.auto_lore_archive = v;
        }
    }
    settings
}

pub fn parse_story_memory_lossy(raw: &str) -> StoryMemory {
    let mut memory = StoryMemory::default();
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(v) = map.get("summary").and_then(|v| v.as_str()) {
            memory.summary = v.to_string();
        }
        if let Some(v) = map.get("director_notes").and_then(|v| v.as_str()) {
            memory.director_notes = v.to_string();
        }
        if let Some(v) = map.get("locked_by_user").and_then(|v| v.as_bool()) {
            memory.locked_by_user = v;
        }
        if let Some(v) = map.get("updated_at").and_then(|v| v.as_str()) {
            if !v.trim().is_empty() {
                memory.updated_at = v.to_string();
            }
        }
        memory.seen_until = map.get("seen_until").and_then(|v| v.as_str()).map(str::to_string);
    }
    memory
}

pub fn list_personas_conn(conn: &Connection) -> Result<Vec<Persona>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(name, 'Personaggio Utente'), COALESCE(role_summary, ''), COALESCE(appearance, ''), COALESCE(notes, ''), COALESCE(avatar_initials, ''), COALESCE(avatar_accent, ''), COALESCE(is_default, 0)
             FROM personas ORDER BY is_default DESC, created_at ASC, rowid ASC",
        )
        .map_err(|e| format!("Errore query personas: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            let name: String = r.get(1)?;
            let initials_raw: String = r.get(5)?;
            let accent_raw: String = r.get(6)?;
            let initials = if initials_raw.trim().is_empty() {
                compute_initials(&name, "TU")
            } else {
                initials_raw
            };
            Ok(Persona {
                id: r.get(0)?,
                name,
                role_summary: r.get(2)?,
                appearance: r.get(3)?,
                notes: r.get(4)?,
                avatar_initials: initials,
                avatar_accent: sanitize_accent(Some(&accent_raw), PERSONA_COLORS[0]),
                is_default: r.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(|e| format!("Errore lettura personas: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Errore riga persona: {e}"))?);
    }
    Ok(out)
}

pub fn get_persona_by_id_conn(conn: &Connection, persona_id: &str) -> Result<Option<Persona>, String> {
    conn.query_row(
        "SELECT id, COALESCE(name, 'Personaggio Utente'), COALESCE(role_summary, ''), COALESCE(appearance, ''), COALESCE(notes, ''), COALESCE(avatar_initials, ''), COALESCE(avatar_accent, ''), COALESCE(is_default, 0)
         FROM personas WHERE id = ?1",
        params![persona_id],
        |r| {
            let name: String = r.get(1)?;
            let initials_raw: String = r.get(5)?;
            let accent_raw: String = r.get(6)?;
            let initials = if initials_raw.trim().is_empty() {
                compute_initials(&name, "TU")
            } else {
                initials_raw
            };
            Ok(Persona {
                id: r.get(0)?,
                name,
                role_summary: r.get(2)?,
                appearance: r.get(3)?,
                notes: r.get(4)?,
                avatar_initials: initials,
                avatar_accent: sanitize_accent(Some(&accent_raw), PERSONA_COLORS[0]),
                is_default: r.get::<_, i64>(7)? != 0,
            })
        },
    )
    .optional()
    .map_err(|e| format!("Errore lettura persona: {e}"))
}

pub fn ensure_default_persona_conn(conn: &Connection) -> Result<Persona, String> {
    let found: Option<String> = conn
        .query_row(
            "SELECT id FROM personas ORDER BY is_default DESC, created_at ASC, rowid ASC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Errore ricerca persona predefinita: {e}"))?;

    if let Some(pid) = found {
        if let Some(p) = get_persona_by_id_conn(conn, &pid)? {
            return Ok(p);
        }
    }

    let pid = new_id("persona");
    let now = utc_now_iso();
    conn.execute(
        "INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
        params![
            pid,
            "Protagonista",
            "",
            "",
            "L'AI non deve mai parlare o agire al posto di questo personaggio.",
            "PR",
            PERSONA_COLORS[0],
            now
        ],
    )
    .map_err(|e| format!("Impossibile creare la persona predefinita: {e}"))?;

    get_persona_by_id_conn(conn, &pid)?
        .ok_or_else(|| "Errore recupero persona predefinita.".to_string())
}

pub fn list_characters_conn(conn: &Connection) -> Result<Vec<Character>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(name, 'Personaggio'), COALESCE(subtitle, ''), COALESCE(avatar_initials, ''), COALESCE(avatar_accent, ''), COALESCE(appearance, ''), COALESCE(personality, ''), COALESCE(speech_style, ''), COALESCE(boundaries, ''), COALESCE(opening_message, ''), COALESCE(tags_json, '[]')
             FROM characters ORDER BY created_at ASC, rowid ASC",
        )
        .map_err(|e| format!("Errore query personaggi AI: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            let name: String = r.get(1)?;
            let initials_raw: String = r.get(3)?;
            let accent_raw: String = r.get(4)?;
            let tags_raw: String = r.get(10)?;
            let initials = if initials_raw.trim().is_empty() {
                compute_initials(&name, "AI")
            } else {
                initials_raw
            };
            Ok(Character {
                id: r.get(0)?,
                name,
                subtitle: r.get(2)?,
                avatar_initials: initials,
                avatar_accent: sanitize_accent(Some(&accent_raw), CHAR_COLORS[0]),
                appearance: r.get(5)?,
                personality: r.get(6)?,
                speech_style: r.get(7)?,
                boundaries: r.get(8)?,
                opening_message: r.get(9)?,
                tags: parse_string_vec_lossy(&tags_raw),
            })
        })
        .map_err(|e| format!("Errore lettura personaggi AI: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Errore riga personaggio AI: {e}"))?);
    }
    Ok(out)
}

pub fn get_character_by_id_conn(conn: &Connection, char_id: &str) -> Result<Option<Character>, String> {
    conn.query_row(
        "SELECT id, COALESCE(name, 'Personaggio'), COALESCE(subtitle, ''), COALESCE(avatar_initials, ''), COALESCE(avatar_accent, ''), COALESCE(appearance, ''), COALESCE(personality, ''), COALESCE(speech_style, ''), COALESCE(boundaries, ''), COALESCE(opening_message, ''), COALESCE(tags_json, '[]')
         FROM characters WHERE id = ?1",
        params![char_id],
        |r| {
            let name: String = r.get(1)?;
            let initials_raw: String = r.get(3)?;
            let accent_raw: String = r.get(4)?;
            let tags_raw: String = r.get(10)?;
            let initials = if initials_raw.trim().is_empty() {
                compute_initials(&name, "AI")
            } else {
                initials_raw
            };
            Ok(Character {
                id: r.get(0)?,
                name,
                subtitle: r.get(2)?,
                avatar_initials: initials,
                avatar_accent: sanitize_accent(Some(&accent_raw), CHAR_COLORS[0]),
                appearance: r.get(5)?,
                personality: r.get(6)?,
                speech_style: r.get(7)?,
                boundaries: r.get(8)?,
                opening_message: r.get(9)?,
                tags: parse_string_vec_lossy(&tags_raw),
            })
        },
    )
    .optional()
    .map_err(|e| format!("Errore lettura personaggio AI: {e}"))
}

pub fn first_character_id_conn(conn: &Connection) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT id FROM characters ORDER BY created_at ASC, rowid ASC LIMIT 1",
        [],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("Errore ricerca primo personaggio AI: {e}"))
}

pub fn existing_character_ids_set(conn: &Connection) -> Result<HashSet<String>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM characters")
        .map_err(|e| format!("Errore query id personaggi: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Errore lettura id personaggi: {e}"))?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r.map_err(|e| format!("Errore riga id personaggio: {e}"))?);
    }
    Ok(set)
}

pub fn list_scenarios_conn(conn: &Connection) -> Result<Vec<Scenario>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(title, 'Scenario'), COALESCE(setting, ''), COALESCE(atmosphere, ''), COALESCE(opening_premise, ''), COALESCE(default_style, 'gotico'), COALESCE(default_explicit, 0), COALESCE(recommended_character_ids_json, '[]')
             FROM scenarios ORDER BY created_at ASC, rowid ASC",
        )
        .map_err(|e| format!("Errore query scenari: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            let style_raw: String = r.get(5)?;
            let rec_raw: String = r.get(7)?;
            Ok(Scenario {
                id: r.get(0)?,
                title: r.get(1)?,
                setting: r.get(2)?,
                atmosphere: r.get(3)?,
                opening_premise: r.get(4)?,
                default_style: normalize_literary_style_lossy(Some(&style_raw), "gotico"),
                default_explicit: r.get::<_, i64>(6)? != 0,
                recommended_character_ids: parse_string_vec_lossy(&rec_raw),
            })
        })
        .map_err(|e| format!("Errore lettura scenari: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Errore riga scenario: {e}"))?);
    }
    Ok(out)
}

pub fn get_scenario_by_id_conn(conn: &Connection, scenario_id: &str) -> Result<Option<Scenario>, String> {
    conn.query_row(
        "SELECT id, COALESCE(title, 'Scenario'), COALESCE(setting, ''), COALESCE(atmosphere, ''), COALESCE(opening_premise, ''), COALESCE(default_style, 'gotico'), COALESCE(default_explicit, 0), COALESCE(recommended_character_ids_json, '[]')
         FROM scenarios WHERE id = ?1",
        params![scenario_id],
        |r| {
            let style_raw: String = r.get(5)?;
            let rec_raw: String = r.get(7)?;
            Ok(Scenario {
                id: r.get(0)?,
                title: r.get(1)?,
                setting: r.get(2)?,
                atmosphere: r.get(3)?,
                opening_premise: r.get(4)?,
                default_style: normalize_literary_style_lossy(Some(&style_raw), "gotico"),
                default_explicit: r.get::<_, i64>(6)? != 0,
                recommended_character_ids: parse_string_vec_lossy(&rec_raw),
            })
        },
    )
    .optional()
    .map_err(|e| format!("Errore lettura scenario: {e}"))
}

pub fn load_story_messages_conn(conn: &Connection, story_id: &str) -> Result<Vec<Message>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(role, 'assistant'), COALESCE(speaker_id, ''), COALESCE(speaker_name, 'Personaggio'), COALESCE(avatar_initials, 'AI'), COALESCE(avatar_accent, '#D4A359'), COALESCE(active_variant, 0), COALESCE(variants_json, '[\"\"]'), COALESCE(timestamp_label, ''), interrupted_json, event_title
             FROM messages WHERE story_id = ?1 ORDER BY position ASC, rowid ASC",
        )
        .map_err(|e| format!("Errore query messaggi: {e}"))?;
    let rows = stmt
        .query_map(params![story_id], |r| {
            let role_raw: String = r.get(1)?;
            let role = if role_raw == "user" || role_raw == "assistant" {
                role_raw
            } else {
                "assistant".to_string()
            };
            let accent_raw: String = r.get(5)?;
            let fallback_accent = if role == "user" {
                PERSONA_COLORS[0]
            } else {
                CHAR_COLORS[0]
            };
            let active_raw: i64 = r.get(6)?;
            let variants_raw: String = r.get(7)?;
            let variants = parse_variants_lossy(&variants_raw);
            let active_variant = if active_raw < 0 {
                0
            } else {
                (active_raw as usize).min(variants.len() - 1)
            };
            Ok(Message {
                id: r.get(0)?,
                role,
                speaker_id: r.get(2)?,
                speaker_name: r.get(3)?,
                avatar_initials: r.get(4)?,
                avatar_accent: sanitize_accent(Some(&accent_raw), fallback_accent),
                active_variant,
                variants,
                timestamp: r.get(8)?,
                interrupted: crate::story_history::parse_interrupted(&r.get::<_, String>(9)?)
                    .contains(&active_variant),
                event_title: r.get(10)?,
            })
        })
        .map_err(|e| format!("Errore lettura messaggi: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Errore riga messaggio: {e}"))?);
    }
    Ok(out)
}

pub fn get_message_by_id_conn(
    conn: &Connection,
    story_id: &str,
    message_id: &str,
) -> Result<Option<Message>, String> {
    conn.query_row(
        "SELECT id, COALESCE(role, 'assistant'), COALESCE(speaker_id, ''), COALESCE(speaker_name, 'Personaggio'), COALESCE(avatar_initials, 'AI'), COALESCE(avatar_accent, '#D4A359'), COALESCE(active_variant, 0), COALESCE(variants_json, '[\"\"]'), COALESCE(timestamp_label, ''), interrupted_json, event_title
         FROM messages WHERE id = ?1 AND story_id = ?2",
        params![message_id, story_id],
        |r| {
            let role_raw: String = r.get(1)?;
            let role = if role_raw == "user" || role_raw == "assistant" {
                role_raw
            } else {
                "assistant".to_string()
            };
            let accent_raw: String = r.get(5)?;
            let fallback_accent = if role == "user" {
                PERSONA_COLORS[0]
            } else {
                CHAR_COLORS[0]
            };
            let active_raw: i64 = r.get(6)?;
            let variants_raw: String = r.get(7)?;
            let variants = parse_variants_lossy(&variants_raw);
            let active_variant = if active_raw < 0 {
                0
            } else {
                (active_raw as usize).min(variants.len() - 1)
            };
            Ok(Message {
                id: r.get(0)?,
                role,
                speaker_id: r.get(2)?,
                speaker_name: r.get(3)?,
                avatar_initials: r.get(4)?,
                avatar_accent: sanitize_accent(Some(&accent_raw), fallback_accent),
                active_variant,
                variants,
                timestamp: r.get(8)?,
                interrupted: crate::story_history::parse_interrupted(&r.get::<_, String>(9)?)
                    .contains(&active_variant),
                event_title: r.get(10)?,
            })
        },
    )
    .optional()
    .map_err(|e| format!("Errore lettura messaggio: {e}"))
}

pub fn load_story_lorebook_conn(
    conn: &Connection,
    story_id: &str,
) -> Result<Vec<LorebookEntry>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(title, 'Voce Lorebook'), COALESCE(keywords_json, '[]'), COALESCE(content, ''), COALESCE(enabled, 1), COALESCE(always_active, 0), origin_message_id
             FROM lorebook_entries l WHERE story_id = ?1
               AND (l.origin_message_id IS NULL OR l.origin_variant IS NULL OR EXISTS (
                    SELECT 1 FROM messages m WHERE m.id = l.origin_message_id AND m.active_variant = l.origin_variant))
             ORDER BY rowid ASC",
        )
        .map_err(|e| format!("Errore query Lorebook: {e}"))?;
    let rows = stmt
        .query_map(params![story_id], |r| {
            let kw_raw: String = r.get(2)?;
            Ok(LorebookEntry {
                id: r.get(0)?,
                title: r.get(1)?,
                keywords: parse_string_vec_lossy(&kw_raw),
                content: r.get(3)?,
                enabled: r.get::<_, i64>(4)? != 0,
                always_active: r.get::<_, i64>(5)? != 0,
                origin_message_id: r.get(6)?,
            })
        })
        .map_err(|e| format!("Errore lettura Lorebook: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Errore riga Lorebook: {e}"))?);
    }
    Ok(out)
}

pub fn ensure_story_exists_conn(conn: &Connection, story_id: &str) -> Result<(), String> {
    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM stories WHERE id = ?1",
            params![story_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Errore verifica esistenza storia: {e}"))?;
    if exists.is_none() {
        return Err("Storia non trovata.".to_string());
    }
    Ok(())
}

pub fn list_stories_conn(conn: &Connection) -> Result<Vec<Story>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(title, 'Storia senza titolo'), scenario_id, COALESCE(user_persona_id, ''), COALESCE(active_character_ids_json, '[]'), COALESCE(settings_json, '{}'), COALESCE(memory_json, '{}'), COALESCE(updated_at, '')
             FROM stories ORDER BY updated_at DESC, rowid DESC",
        )
        .map_err(|e| format!("Errore query storie: {e}"))?;

    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(|e| format!("Errore lettura storie: {e}"))?;

    let mut raw_rows = Vec::new();
    for r in rows {
        raw_rows.push(r.map_err(|e| format!("Errore riga storia: {e}"))?);
    }

    let mut out = Vec::with_capacity(raw_rows.len());
    for (id, title, scenario_id, user_persona_id, active_raw, settings_raw, memory_raw, updated_at) in raw_rows {
        let lorebook = load_story_lorebook_conn(conn, &id)?;
        let messages = load_story_messages_conn(conn, &id)?;
        out.push(Story {
            id,
            title,
            updated_at,
            scenario_id,
            user_persona_id,
            active_character_ids: parse_string_vec_lossy(&active_raw),
            settings: parse_story_settings_lossy(&settings_raw),
            memory: parse_story_memory_lossy(&memory_raw),
            lorebook,
            message_count: messages.len(),
            messages,
        });
    }
    Ok(out)
}

pub fn get_story_by_id_conn(conn: &Connection, story_id: &str) -> Result<Option<Story>, String> {
    let row = conn
        .query_row(
            "SELECT id, COALESCE(title, 'Storia senza titolo'), scenario_id, COALESCE(user_persona_id, ''), COALESCE(active_character_ids_json, '[]'), COALESCE(settings_json, '{}'), COALESCE(memory_json, '{}'), COALESCE(updated_at, '')
             FROM stories WHERE id = ?1",
            params![story_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Errore lettura storia: {e}"))?;

    match row {
        Some((id, title, scenario_id, user_persona_id, active_raw, settings_raw, memory_raw, updated_at)) => {
            let lorebook = load_story_lorebook_conn(conn, &id)?;
            let messages = load_story_messages_conn(conn, &id)?;
            Ok(Some(Story {
                id,
                title,
                updated_at,
                scenario_id,
                user_persona_id,
                active_character_ids: parse_string_vec_lossy(&active_raw),
                settings: parse_story_settings_lossy(&settings_raw),
                memory: parse_story_memory_lossy(&memory_raw),
                lorebook,
                message_count: messages.len(),
                messages,
            }))
        }
        None => Ok(None),
    }
}

pub fn count_records_conn(conn: &Connection) -> Result<MigrationCounts, String> {
    let personas: i64 = conn
        .query_row("SELECT COUNT(*) FROM personas", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio personas: {e}"))?;
    let characters: i64 = conn
        .query_row("SELECT COUNT(*) FROM characters", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio characters: {e}"))?;
    let scenarios: i64 = conn
        .query_row("SELECT COUNT(*) FROM scenarios", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio scenarios: {e}"))?;
    let stories: i64 = conn
        .query_row("SELECT COUNT(*) FROM stories", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio stories: {e}"))?;
    let messages: i64 = conn
        .query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio messages: {e}"))?;
    let lorebook_entries: i64 = conn
        .query_row("SELECT COUNT(*) FROM lorebook_entries", [], |r| r.get(0))
        .map_err(|e| format!("Errore conteggio lorebook_entries: {e}"))?;

    Ok(MigrationCounts {
        personas: personas.max(0) as usize,
        characters: characters.max(0) as usize,
        scenarios: scenarios.max(0) as usize,
        stories: stories.max(0) as usize,
        messages: messages.max(0) as usize,
        lorebook_entries: lorebook_entries.max(0) as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_seeded_memory_db() -> DatabaseManager {
        let mut conn = Connection::open_in_memory().expect("open in-memory db");
        configure_connection(&conn).expect("configure");
        init_schema_conn(&conn).expect("schema");
        seed_if_empty_conn(&mut conn).expect("seed");
        DatabaseManager::from_connection(conn)
    }

    #[test]
    fn seed_initializes_exact_v1_demo_counts() {
        let db = open_seeded_memory_db();
        let counts = db.with_conn(|c| count_records_conn(c)).expect("counts");
        assert_eq!(counts.personas, 2);
        assert_eq!(counts.characters, 3);
        assert_eq!(counts.scenarios, 2);
        assert_eq!(counts.stories, 2);
        assert_eq!(counts.messages, 4);
        assert_eq!(counts.lorebook_entries, 3);

        let personas = db.list_personas().expect("personas");
        assert_eq!(personas[0].name, "Matteo Ferri");
        assert!(personas[0].is_default);

        let venezia = db.get_story("story_venezia_01").expect("venezia");
        assert_eq!(venezia.messages.len(), 3);
        assert_eq!(venezia.messages[2].variants.len(), 2);
        assert_eq!(venezia.lorebook.len(), 2);
    }

    #[test]
    fn preferences_and_director_persist_and_validate() {
        let db = open_seeded_memory_db();
        let prefs = db.get_preferences().expect("prefs");
        assert_eq!(prefs.theme, "dark");
        assert_eq!(prefs.font_size_px, 17);

        let updated = db
            .update_preferences(UiPreferencesPatch {
                theme: Some("light".to_string()),
                font_family: Some("sans".to_string()),
                font_size_px: Some(25), // clamped to 22
                line_height: Some(2.0),
                left_collapsed: Some(true),
                right_collapsed: Some(false),
                active_story_id: Some(Some("story_teatro_02".to_string())),
            })
            .expect("update prefs");
        assert_eq!(updated.theme, "light");
        assert_eq!(updated.font_family, "sans");
        assert_eq!(updated.font_size_px, 22);
        assert!(updated.left_collapsed);
        assert_eq!(updated.active_story_id.as_deref(), Some("story_teatro_02"));

        assert!(db.get_director_enabled().expect("director"));
        assert!(!db.set_director_enabled(false).expect("disable director"));
        assert!(!db.get_director_enabled().expect("director after"));
    }

    #[test]
    fn json_preference_roundtrip_and_missing_key() {
        let db = open_seeded_memory_db();
        assert_eq!(
            db.get_json_preference("update_state")
                .expect("missing key ok"),
            None
        );
        assert!(db.get_json_preference("   ").is_err());

        let payload = serde_json::json!({
            "status": "up_to_date",
            "latest_version": "2.0.0-alpha.6",
            "update_available": false,
        });
        db.set_json_preference("update_state", &payload)
            .expect("save json pref");
        let loaded = db
            .get_json_preference("update_state")
            .expect("read json pref")
            .expect("some value");
        assert_eq!(loaded, payload);

        let updated_payload = serde_json::json!({
            "status": "update_available",
            "latest_version": "2.0.0-rc.1",
            "update_available": true,
        });
        db.set_json_preference("update_state", &updated_payload)
            .expect("overwrite json pref");
        assert_eq!(
            db.get_json_preference("update_state").unwrap(),
            Some(updated_payload)
        );
    }

    #[test]
    fn persona_crud_protects_last_and_reassigns_stories() {
        let db = open_seeded_memory_db();
        let created = db
            .create_persona(PersonaInput {
                name: "Marco Rossi".to_string(),
                role_summary: "Detective".to_string(),
                appearance: "".to_string(),
                notes: "".to_string(),
                avatar_accent: Some("#112233".to_string()),
                is_default: false,
            })
            .expect("create persona");
        assert_eq!(created.avatar_initials, "MR");
        assert_eq!(created.avatar_accent, "#112233");

        assert!(db
            .create_persona(PersonaInput {
                name: "Bad Color".to_string(),
                role_summary: "".to_string(),
                appearance: "".to_string(),
                notes: "".to_string(),
                avatar_accent: Some("red".to_string()),
                is_default: false,
            })
            .is_err());

        db.set_default_persona(&created.id).expect("set default");
        db.delete_persona("persona_viaggiatore")
            .expect("delete viaggiatore");

        let venezia = db.get_story("story_venezia_01").expect("venezia");
        assert_eq!(venezia.user_persona_id, created.id);

        db.delete_persona("persona_giornalista")
            .expect("delete giornalista");
        let last_err = db
            .delete_persona(&created.id)
            .expect_err("cannot delete last persona");
        assert!(last_err.contains("almeno un personaggio utente"));
    }

    #[test]
    fn character_and_scenario_delete_clean_dangling_references() {
        let db = open_seeded_memory_db();
        db.delete_character("char_lorenzo").expect("delete lorenzo");
        let venezia = db.get_story("story_venezia_01").expect("venezia");
        assert_eq!(venezia.active_character_ids, vec!["char_elena"]);

        let scenarios = db.list_scenarios().expect("scenarios");
        let pal = scenarios
            .iter()
            .find(|s| s.id == "scen_palazzo_venezia")
            .expect("palazzo");
        assert_eq!(pal.recommended_character_ids, vec!["char_elena"]);

        db.delete_scenario("scen_palazzo_venezia")
            .expect("delete scenario");
        let venezia_after = db.get_story("story_venezia_01").expect("venezia after");
        assert_eq!(venezia_after.scenario_id, None);
    }

    #[test]
    fn story_crud_message_edit_variant_rewind_and_lorebook() {
        let db = open_seeded_memory_db();

        // Create story with scenario and fallback
        let created = db
            .create_story(StoryCreateInput {
                title: "Nuova Indagine".to_string(),
                scenario_id: Some("scen_palazzo_venezia".to_string()),
                user_persona_id: None,
                active_character_ids: vec![],
            })
            .expect("create story");
        assert!(created.messages.is_empty());
        assert_eq!(created.active_character_ids, vec!["char_elena", "char_lorenzo"]);

        // Append real messages to created story and verify edit / variant / rewind
        let first_user_msg = db
            .append_message(
                &created.id,
                "user",
                "pers_matteo",
                "Matteo Ferri",
                "MF",
                "#8E8578",
                "Apro il portone con cautela.",
            )
            .expect("append user message");
        let first_ai_msg = db
            .append_message(
                &created.id,
                "assistant",
                "char_elena",
                "Contessa Elena Valenti",
                "EV",
                "#D4A359",
                "Prima risposta di Elena.",
            )
            .expect("append assistant message");
        let edited_created = db
            .edit_message(&created.id, &first_ai_msg.id, "Risposta modificata di Elena.")
            .expect("edit created story message");
        assert_eq!(edited_created.variants[0], "Risposta modificata di Elena.");
        let with_variant = db
            .add_message_variant(&created.id, &first_ai_msg.id, "Variante alternativa di Elena.")
            .expect("add variant");
        assert_eq!(with_variant.variants.len(), 2);
        let switched_created = db
            .set_message_variant(&created.id, &first_ai_msg.id, 0)
            .expect("switch created story variant");
        assert_eq!(switched_created.active_variant, 0);
        let rewound_created = db
            .rewind_story(&created.id, &first_user_msg.id)
            .expect("rewind created story");
        assert_eq!(rewound_created.messages.len(), 1);
        assert_eq!(rewound_created.messages[0].id, first_user_msg.id);

        // Update story settings with "fantasy" alias -> "fantasy_epico"
        let updated = db
            .update_story_settings(
                &created.id,
                StorySettingsPatch {
                    literary_style: Some("fantasy".to_string()),
                    explicit_mode: Some(true),
                    ..Default::default()
                },
            )
            .expect("update settings");
        assert_eq!(updated.settings.literary_style, "fantasy_epico");
        assert!(updated.settings.explicit_mode);

        // Edit message and switch variants on seeded story
        let edited = db
            .edit_message("story_venezia_01", "msg_03", "Testo modificato.")
            .expect("edit message");
        assert_eq!(edited.variants[0], "Testo modificato.");
        assert!(db.edit_message("story_venezia_01", "msg_03", "   ").is_err());

        let switched = db
            .set_message_variant("story_venezia_01", "msg_03", 1)
            .expect("set variant");
        assert_eq!(switched.active_variant, 1);
        assert!(db.set_message_variant("story_venezia_01", "msg_03", 99).is_err());

        // Rewind to msg_02
        let rewound = db
            .rewind_story("story_venezia_01", "msg_02")
            .expect("rewind");
        assert_eq!(rewound.messages.len(), 2);

        // Lorebook validation & CRUD
        assert!(db
            .create_lorebook_entry(
                "missing_story",
                LorebookInput {
                    title: "Test".to_string(),
                    keywords: vec![],
                    content: "".to_string(),
                    enabled: true,
                    always_active: false,
                }
            )
            .is_err());

        let lore = db
            .create_lorebook_entry(
                &created.id,
                LorebookInput {
                    title: "Chiave segreta".to_string(),
                    keywords: vec!["chiave".to_string()],
                    content: "Apre la torre.".to_string(),
                    enabled: true,
                    always_active: true,
                },
            )
            .expect("create lore");
        let list = db.list_lorebook(&created.id).expect("list lore");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, lore.id);
        db.delete_lorebook_entry(&created.id, &lore.id)
            .expect("delete lore");
        assert!(db.list_lorebook(&created.id).expect("list lore").is_empty());

        // Cannot delete last story
        db.delete_story(&created.id).expect("delete created");
        db.delete_story("story_teatro_02").expect("delete teatro");
        let err = db
            .delete_story("story_venezia_01")
            .expect_err("cannot delete last story");
        assert!(err.contains("Impossibile eliminare l'ultima storia rimasta"));
    }

    #[test]
    fn installed_models_crud_and_transactional_activation() {
        let db = open_seeded_memory_db();
        assert!(db.list_installed_models().expect("list empty").is_empty());

        let m1 = db
            .upsert_installed_model(
                "actor_1",
                "actor",
                "NemoMix 12B",
                r"C:\models\nemomix.gguf",
                8_000_000_000,
                9938,
                "catalog",
            )
            .expect("upsert m1");
        assert!(!m1.is_active);

        let m2 = db
            .upsert_installed_model(
                "actor_2",
                "actor",
                "Cydonia 24B",
                r"C:\models\cydonia.gguf",
                12_000_000_000,
                14904,
                "catalog",
            )
            .expect("upsert m2");
        assert!(!m2.is_active);

        let d1 = db
            .upsert_installed_model(
                "dir_1",
                "director",
                "Qwen 3B",
                r"C:\models\qwen.gguf",
                1_800_000_000,
                2537,
                "catalog",
            )
            .expect("upsert d1");
        assert!(!d1.is_active);

        // Activate actor_1 and dir_1
        let act1 = db
            .set_active_model("actor_1", "actor")
            .expect("activate actor_1")
            .expect("some");
        assert!(act1.is_active);
        db.set_active_model("dir_1", "director")
            .expect("activate dir_1")
            .expect("some");

        // Activating actor_2 must deactivate actor_1 while keeping dir_1 active
        let act2 = db
            .set_active_model("actor_2", "actor")
            .expect("activate actor_2")
            .expect("some");
        assert!(act2.is_active);
        assert!(
            !db.get_installed_model("actor_1")
                .unwrap()
                .unwrap()
                .is_active
        );
        assert_eq!(
            db.get_active_model("actor").unwrap().unwrap().id,
            "actor_2"
        );
        assert_eq!(
            db.get_active_model("director").unwrap().unwrap().id,
            "dir_1"
        );

        // Role mismatch returns None without deactivating current active model
        assert!(db
            .set_active_model("actor_1", "director")
            .unwrap()
            .is_none());
        assert_eq!(
            db.get_active_model("director").unwrap().unwrap().id,
            "dir_1"
        );

        // Upsert preserves is_active when updating an active model
        let m2_upd = db
            .upsert_installed_model(
                "actor_2",
                "actor",
                "Cydonia 24B Updated",
                r"C:\models\cydonia.gguf",
                12_500_000_000,
                14904,
                "catalog",
            )
            .expect("upsert active preserves flag");
        assert!(m2_upd.is_active);

        assert!(db.delete_installed_model("actor_1").unwrap());
        assert!(!db.delete_installed_model("actor_1").unwrap());
        assert_eq!(db.list_installed_models().unwrap().len(), 2);
    }

    #[test]
    fn import_story_transactional_generates_unique_ids_and_validates_invariants() {
        let db = open_seeded_memory_db();

        let insert_payload = ImportedStoryInsert {
            title: "Storia Importata".to_string(),
            scenario_id: Some("scen_inesistente".to_string()),
            user_persona_id: Some("persona_inesistente".to_string()),
            active_character_ids: vec!["char_inesistente".to_string()],
            settings: StorySettings {
                explicit_mode: true,
                literary_style: "noir".to_string(),
                custom_style_prompt: String::new(),
                pov: "first_person".to_string(),
                response_length: "long".to_string(),
                creativity: "vivid".to_string(),
                director_enabled: false,
                pre_turn_director: false,
                lore_events_enabled: true,
                lore_events_frequency: "medium".to_string(),
                auto_lore_archive: true,
            },
            memory: StoryMemory {
                summary: "Riassunto importato".to_string(),
                director_notes: "Note importate".to_string(),
                locked_by_user: true,
                updated_at: "2026-12-10T10:00:00Z".to_string(),
                seen_until: None,
            },
            lorebook: vec![LorebookInput {
                title: "Lanterna".to_string(),
                keywords: vec!["lanterna".to_string(), "molo".to_string()],
                content: "Segnale segreto.".to_string(),
                enabled: true,
                always_active: false,
            }],
            messages: vec![
                ImportedMessageInsert {
                    role: "assistant".to_string(),
                    speaker_id: "char_elena".to_string(),
                    speaker_name: "Elena Visconti".to_string(),
                    avatar_initials: "EV".to_string(),
                    avatar_accent: "#D4A359".to_string(),
                    active_variant: 99,
                    variants: vec!["Variante 1".to_string(), "Variante 2".to_string()],
                    timestamp: "21:15".to_string(),
                },
                ImportedMessageInsert {
                    role: "user".to_string(),
                    speaker_id: "".to_string(),
                    speaker_name: "Matteo Ferri".to_string(),
                    avatar_initials: "".to_string(),
                    avatar_accent: "invalid".to_string(),
                    active_variant: 0,
                    variants: vec!["Risposta utente".to_string()],
                    timestamp: "21:16".to_string(),
                },
            ],
        };

        let first = db
            .import_story(insert_payload.clone())
            .expect("first import");
        let second = db
            .import_story(insert_payload)
            .expect("second import without PK collision");

        assert_ne!(first.id, second.id);
        assert_eq!(first.scenario_id, None);
        assert!(!first.user_persona_id.is_empty());
        assert!(!first.active_character_ids.is_empty());
        assert_eq!(first.settings.literary_style, "noir");
        assert!(first.settings.explicit_mode);
        assert_eq!(first.memory.summary, "Riassunto importato");
        assert!(first.memory.locked_by_user);
        assert_eq!(first.lorebook.len(), 1);
        assert_ne!(first.lorebook[0].id, second.lorebook[0].id);
        assert_eq!(first.messages.len(), 2);
        assert_ne!(first.messages[0].id, second.messages[0].id);
        assert_eq!(first.messages[0].active_variant, 0);
        assert_eq!(first.messages[0].variants.len(), 2);
        assert_eq!(first.messages[1].avatar_initials, "MF");

        // Invalid message role must rollback entire transaction
        let stories_before = db.list_stories().unwrap().len();
        let bad = ImportedStoryInsert {
            title: "Fallimento".to_string(),
            scenario_id: None,
            user_persona_id: None,
            active_character_ids: vec![],
            settings: StorySettings::default(),
            memory: StoryMemory::default(),
            lorebook: vec![LorebookInput {
                title: "Non deve restare".to_string(),
                keywords: vec![],
                content: "".to_string(),
                enabled: true,
                always_active: false,
            }],
            messages: vec![ImportedMessageInsert {
                role: "system".to_string(),
                speaker_id: "s".to_string(),
                speaker_name: "System".to_string(),
                avatar_initials: "SY".to_string(),
                avatar_accent: "#112233".to_string(),
                active_variant: 0,
                variants: vec!["x".to_string()],
                timestamp: "10:00".to_string(),
            }],
        };
        assert!(db.import_story(bad).is_err());
        assert_eq!(db.list_stories().unwrap().len(), stories_before);
    }
}
