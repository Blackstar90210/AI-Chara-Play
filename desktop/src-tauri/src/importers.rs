use crate::db::{
    compute_initials, local_hhmm, normalize_literary_style_lossy, sanitize_accent, utc_now_iso,
    Character, DatabaseManager, ImportedMessageInsert, ImportedStoryInsert, LorebookInput, Persona,
    Story, StoryMemory, StorySettings, CHAR_COLORS,
};
use crate::exporters::{StoryJsonExportV1, CHAT_EXPORT_SCHEMA_V1};
use crate::portable::{path_to_display_string, PortableFolderKind, PortablePaths};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MAX_CHAT_IMPORT_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_IMPORT_MESSAGES: usize = 10_000;
pub const MAX_IMPORT_LOREBOOK_ENTRIES: usize = 500;
pub const MAX_LISTED_EXPORT_FILES: usize = 50;
pub const ALLOWED_CHAT_EXTENSIONS: [&str; 5] = ["json", "jsonl", "md", "txt", "html"];

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportFileEntry {
    pub filename: String,
    pub path: String,
    pub format: String,
    pub size_bytes: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedSpeaker {
    pub name: String,
    pub count: usize,
    pub guessed_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportPreviewMessage {
    pub speaker_name: String,
    pub role: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatImportPreview {
    pub path: String,
    pub filename: String,
    pub format: String,
    pub size_bytes: u64,
    pub title: String,
    pub literary_style: String,
    pub explicit_mode: bool,
    pub message_count: usize,
    pub lorebook_count: usize,
    pub has_memory: bool,
    pub detected_speakers: Vec<DetectedSpeaker>,
    pub preview_messages: Vec<ImportPreviewMessage>,
    pub suggested_persona_id: Option<String>,
    pub suggested_character_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatImportOptions {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub user_persona_id: Option<String>,
    #[serde(default)]
    pub active_character_ids: Vec<String>,
    #[serde(default)]
    pub speaker_roles: HashMap<String, String>,
    #[serde(default = "default_true")]
    pub import_memory: bool,
    #[serde(default = "default_true")]
    pub import_lorebook: bool,
}

impl Default for ChatImportOptions {
    fn default() -> Self {
        Self {
            title: None,
            user_persona_id: None,
            active_character_ids: Vec::new(),
            speaker_roles: HashMap::new(),
            import_memory: true,
            import_lorebook: true,
        }
    }
}

#[derive(Debug, Clone)]
struct ParsedMessage {
    role: Option<String>,
    speaker_id: Option<String>,
    speaker_name: String,
    avatar_initials: Option<String>,
    avatar_accent: Option<String>,
    variants: Vec<String>,
    active_variant: usize,
    timestamp: String,
}

#[derive(Debug, Clone)]
struct ParsedChatData {
    title: String,
    scenario_id: Option<String>,
    user_persona_id: Option<String>,
    user_persona_name: Option<String>,
    active_character_ids: Vec<String>,
    character_names: Vec<String>,
    settings: StorySettings,
    memory: Option<StoryMemory>,
    lorebook: Vec<LorebookInput>,
    messages: Vec<ParsedMessage>,
    warnings: Vec<String>,
    is_lossless_v1: bool,
}

struct ValidatedChatFile {
    canonical_path: PathBuf,
    display_path: String,
    filename: String,
    format: String,
    size_bytes: u64,
    content: String,
}

fn is_symlink_or_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn format_system_time_iso(time: SystemTime) -> String {
    let dt: DateTime<Utc> = time.into();
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn allowed_format_from_path(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().to_ascii_lowercase())
        .unwrap_or_default();

    if ALLOWED_CHAT_EXTENSIONS.contains(&ext.as_str()) {
        Ok(ext)
    } else {
        Err(format!(
            "Estensione file non supportata («.{ext}»): usa .json, .jsonl, .md, .txt oppure .html."
        ))
    }
}

fn path_has_symlink_ancestor_under_exports(path: &Path, canonical_exports: &Path) -> bool {
    if let Ok(rel) = path.strip_prefix(canonical_exports) {
        let mut cursor = canonical_exports.to_path_buf();
        for comp in rel.components() {
            cursor.push(comp);
            if let Ok(meta) = fs::symlink_metadata(&cursor) {
                if is_symlink_or_reparse(&meta) {
                    return true;
                }
            }
        }
    }
    false
}

fn validate_and_read_chat_file(
    raw_path: &str,
    portable: &PortablePaths,
) -> Result<ValidatedChatFile, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("Percorso file chat non valido.".to_string());
    }

    let path = PathBuf::from(trimmed);
    let format = allowed_format_from_path(&path)?;

    let meta = fs::symlink_metadata(&path)
        .map_err(|e| format!("Impossibile leggere il file selezionato: {e}"))?;
    if is_symlink_or_reparse(&meta) {
        return Err(
            "File rifiutato per sicurezza: collegamenti simbolici e junction non sono consentiti."
                .to_string(),
        );
    }
    if !meta.file_type().is_file() {
        return Err("Il percorso selezionato non è un file regolare.".to_string());
    }

    let size_bytes = meta.len();
    if size_bytes > MAX_CHAT_IMPORT_BYTES {
        let size_mib = size_bytes as f64 / (1024.0 * 1024.0);
        return Err(format!(
            "Il file supera il limite massimo consentito di 16 MiB ({size_mib:.1} MiB)."
        ));
    }

    let canonical_path = fs::canonicalize(&path)
        .map_err(|e| format!("Impossibile verificare il percorso del file: {e}"))?;

    if let Ok(canonical_exports) = portable.validated_canonical_folder(PortableFolderKind::Exports) {
        if canonical_path.starts_with(&canonical_exports)
            && (path_has_symlink_ancestor_under_exports(&path, &canonical_exports)
                || path_has_symlink_ancestor_under_exports(&canonical_path, &canonical_exports))
        {
            return Err(
                "Percorso in data/exports/ non sicuro: rilevato collegamento simbolico."
                    .to_string(),
            );
        }
    }

    let file = File::open(&canonical_path)
        .map_err(|e| format!("Impossibile aprire il file da importare: {e}"))?;
    let mut limited = file.take(MAX_CHAT_IMPORT_BYTES + 1);
    let mut bytes = Vec::with_capacity(size_bytes.min(MAX_CHAT_IMPORT_BYTES) as usize);
    limited
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Errore durante la lettura del file: {e}"))?;

    if (bytes.len() as u64) > MAX_CHAT_IMPORT_BYTES {
        return Err("Il file supera il limite massimo consentito di 16 MiB.".to_string());
    }

    let mut content = String::from_utf8(bytes)
        .map_err(|_| "Il file selezionato non è codificato in UTF-8 valido.".to_string())?;
    if let Some(stripped) = content.strip_prefix('\u{FEFF}') {
        content = stripped.to_string();
    }

    let filename = canonical_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("chat")
        .to_string();

    Ok(ValidatedChatFile {
        display_path: path_to_display_string(&canonical_path),
        canonical_path,
        filename,
        format,
        size_bytes,
        content,
    })
}

pub fn list_export_files_on_disk(portable: &PortablePaths) -> Result<Vec<ExportFileEntry>, String> {
    let canonical_exports = portable.validated_canonical_folder(PortableFolderKind::Exports)?;
    let entries = fs::read_dir(&canonical_exports)
        .map_err(|e| format!("Impossibile leggere la cartella data/exports/: {e}"))?;

    let mut collected: Vec<(SystemTime, ExportFileEntry)> = Vec::new();

    for item in entries.flatten() {
        let entry_path = item.path();
        let Ok(meta) = fs::symlink_metadata(&entry_path) else {
            continue;
        };
        if is_symlink_or_reparse(&meta) || !meta.file_type().is_file() {
            continue;
        }
        let Ok(format) = allowed_format_from_path(&entry_path) else {
            continue;
        };
        let Ok(canonical_entry) = fs::canonicalize(&entry_path) else {
            continue;
        };
        if !canonical_entry.starts_with(&canonical_exports) {
            continue;
        }

        let filename = canonical_entry
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if filename.is_empty() {
            continue;
        }

        let modified_time = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let modified_at = if meta.modified().is_ok() {
            format_system_time_iso(modified_time)
        } else {
            String::new()
        };

        collected.push((
            modified_time,
            ExportFileEntry {
                filename,
                path: path_to_display_string(&canonical_entry),
                format,
                size_bytes: meta.len(),
                modified_at,
            },
        ));
    }

    collected.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.filename.to_lowercase().cmp(&b.1.filename.to_lowercase()))
    });
    collected.truncate(MAX_LISTED_EXPORT_FILES);

    Ok(collected.into_iter().map(|(_, entry)| entry).collect())
}

pub fn parse_literary_style_from_export(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "classico / ottocentesco" | "classico/ottocentesco" | "ottocentesco" => "classico",
        "fantasy epico" | "fantasy-epico" | "epico" => "fantasy_epico",
        other => other,
    };
    normalize_literary_style_lossy(Some(mapped), "gotico")
}

fn parse_explicit_flag_str(raw: &str) -> Option<bool> {
    let norm = raw.trim().to_ascii_lowercase();
    if norm.is_empty() {
        return None;
    }
    if matches!(
        norm.as_str(),
        "on" | "attiva" | "attivo" | "true" | "si" | "sì" | "yes" | "1"
    ) {
        return Some(true);
    }
    if matches!(
        norm.as_str(),
        "off" | "disattiva" | "disattivo" | "false" | "no" | "0"
    ) {
        return Some(false);
    }
    None
}

fn parse_role_str(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "user" | "human" | "utente" | "player" => Some("user".to_string()),
        "assistant" | "ai" | "char" | "character" | "bot" | "model" => {
            Some("assistant".to_string())
        }
        _ => None,
    }
}

fn json_opt_str(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn json_opt_bool(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<bool> {
    for k in keys {
        if let Some(b) = obj.get(*k).and_then(|v| v.as_bool()) {
            return Some(b);
        }
    }
    None
}

fn parse_message_from_json_value(
    val: &Value,
    default_user_name: Option<&str>,
    default_char_name: Option<&str>,
) -> Result<Option<ParsedMessage>, String> {
    let Some(obj) = val.as_object() else {
        return Ok(None);
    };

    if obj
        .get("is_system")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return Ok(None);
    }
    if obj
        .get("role")
        .and_then(|v| v.as_str())
        .map(|r| r.trim().eq_ignore_ascii_case("system"))
        .unwrap_or(false)
    {
        return Ok(None);
    }

    let role = if let Some(r_raw) = obj.get("role").and_then(|v| v.as_str()) {
        parse_role_str(r_raw)
    } else if let Some(is_user) = obj.get("is_user").and_then(|v| v.as_bool()) {
        Some(if is_user {
            "user".to_string()
        } else {
            "assistant".to_string()
        })
    } else {
        None
    };

    let mut variants: Vec<String> = Vec::new();
    if let Some(arr) = obj
        .get("variants")
        .or_else(|| obj.get("swipes"))
        .and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(s) = item.as_str() {
                variants.push(s.to_string());
            }
        }
    }

    let primary_text = obj
        .get("content")
        .or_else(|| obj.get("text"))
        .or_else(|| obj.get("mes"))
        .or_else(|| obj.get("message"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    if variants.is_empty() {
        if let Some(txt) = primary_text {
            if !txt.trim().is_empty() {
                variants.push(txt);
            }
        }
    } else if let Some(txt) = primary_text {
        if !txt.trim().is_empty() && variants.iter().all(|v| v.trim().is_empty()) {
            variants[0] = txt;
        }
    }

    variants.retain(|v| !v.is_empty());
    if variants.is_empty() {
        return Ok(None);
    }

    let raw_idx = obj
        .get("active_variant")
        .or_else(|| obj.get("swipe_id"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let active_variant = if raw_idx < variants.len() { raw_idx } else { 0 };

    let speaker_name = json_opt_str(obj, &["speaker_name", "name", "author", "speaker"])
        .unwrap_or_else(|| match role.as_deref() {
            Some("user") => default_user_name.unwrap_or("Utente").to_string(),
            _ => default_char_name.unwrap_or("Personaggio").to_string(),
        });

    let speaker_id = json_opt_str(obj, &["speaker_id"]);
    let avatar_initials = json_opt_str(obj, &["avatar_initials"]);
    let avatar_accent = json_opt_str(obj, &["avatar_accent"]);
    let timestamp = json_opt_str(obj, &["timestamp", "send_date", "created_at", "date"])
        .unwrap_or_default();

    Ok(Some(ParsedMessage {
        role,
        speaker_id,
        speaker_name,
        avatar_initials,
        avatar_accent,
        variants,
        active_variant,
        timestamp,
    }))
}

fn parse_settings_from_json(val: Option<&Value>) -> StorySettings {
    let mut settings = StorySettings::default();
    let Some(obj) = val.and_then(|v| v.as_object()) else {
        return settings;
    };

    if let Some(explicit) = json_opt_bool(obj, &["explicit_mode", "explicit"]) {
        settings.explicit_mode = explicit;
    }
    if let Some(style) = json_opt_str(obj, &["literary_style", "style"]) {
        settings.literary_style = parse_literary_style_from_export(&style);
    }
    if let Some(custom) = obj.get("custom_style_prompt").and_then(|v| v.as_str()) {
        settings.custom_style_prompt = custom.to_string();
    }
    if let Some(pov) = json_opt_str(obj, &["pov"]) {
        if pov == "first_person" || pov == "third_person" {
            settings.pov = pov;
        }
    }
    if let Some(resp_len) = json_opt_str(obj, &["response_length"]) {
        if matches!(resp_len.as_str(), "short" | "medium" | "long") {
            settings.response_length = resp_len;
        }
    }
    if let Some(creativity) = json_opt_str(obj, &["creativity"]) {
        if matches!(creativity.as_str(), "precise" | "balanced" | "vivid") {
            settings.creativity = creativity;
        }
    }
    if let Some(pre_turn) = json_opt_bool(obj, &["pre_turn_director"]) {
        settings.pre_turn_director = pre_turn;
    }
    if let Some(lore_ev) = json_opt_bool(obj, &["lore_events_enabled"]) {
        settings.lore_events_enabled = lore_ev;
    }
    if let Some(freq) = json_opt_str(obj, &["lore_events_frequency"]) {
        if let Ok(valid) = crate::db::validate_lore_events_frequency(&freq) {
            settings.lore_events_frequency = valid;
        }
    }
    if let Some(auto_lore) = json_opt_bool(obj, &["auto_lore_archive"]) {
        settings.auto_lore_archive = auto_lore;
    }

    settings
}

fn parse_memory_from_json(val: Option<&Value>) -> Option<StoryMemory> {
    let obj = val.and_then(|v| v.as_object())?;
    let summary = obj
        .get("summary")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let director_notes = obj
        .get("director_notes")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let locked_by_user = obj
        .get("locked_by_user")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let updated_at = obj
        .get("updated_at")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(utc_now_iso);

    if summary.trim().is_empty() && director_notes.trim().is_empty() && !locked_by_user {
        return None;
    }

    Some(StoryMemory {
        summary,
        director_notes,
        locked_by_user,
        updated_at,
        seen_until: None,
    })
}

fn parse_lorebook_from_json(val: Option<&Value>) -> Result<Vec<LorebookInput>, String> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    if arr.len() > MAX_IMPORT_LOREBOOK_ENTRIES {
        return Err(format!(
            "Il file contiene troppe voci Lorebook ({}, massimo {MAX_IMPORT_LOREBOOK_ENTRIES}).",
            arr.len()
        ));
    }

    let mut out = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let title = json_opt_str(obj, &["title", "name", "comment"])
            .unwrap_or_else(|| "Voce Lorebook".to_string());
        let content = obj
            .get("content")
            .or_else(|| obj.get("entry"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let keywords = obj
            .get("keywords")
            .or_else(|| obj.get("keys"))
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|x| x.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let enabled = obj
            .get("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let always_active = obj
            .get("always_active")
            .or_else(|| obj.get("constant"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        out.push(LorebookInput {
            title,
            keywords,
            content,
            enabled,
            always_active,
        });
    }
    Ok(out)
}

fn parse_json_chat(content: &str, fallback_title: &str) -> Result<ParsedChatData, String> {
    let root: Value = serde_json::from_str(content)
        .map_err(|e| format!("File JSON non valido: {e}"))?;

    if root.get("schema").and_then(|v| v.as_str()) == Some(CHAT_EXPORT_SCHEMA_V1) {
        let export: StoryJsonExportV1 = serde_json::from_value(root)
            .map_err(|e| format!("Struttura schema ai_chara_play_chat_v1 non valida: {e}"))?;

        if export.story.messages.len() > MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat contiene troppi messaggi ({}, massimo {MAX_IMPORT_MESSAGES}).",
                export.story.messages.len()
            ));
        }
        if export.story.lorebook.len() > MAX_IMPORT_LOREBOOK_ENTRIES {
            return Err(format!(
                "Il Lorebook contiene troppe voci ({}, massimo {MAX_IMPORT_LOREBOOK_ENTRIES}).",
                export.story.lorebook.len()
            ));
        }

        let mut warnings = Vec::new();
        if export.story.messages.is_empty() {
            warnings.push("La storia esportata non contiene ancora messaggi.".to_string());
        }

        let settings = StorySettings {
            explicit_mode: export.story.settings.explicit_mode,
            literary_style: parse_literary_style_from_export(&export.story.settings.literary_style),
            custom_style_prompt: export.story.settings.custom_style_prompt.clone(),
            pov: export.story.settings.pov.clone(),
            response_length: export.story.settings.response_length.clone(),
            creativity: export.story.settings.creativity.clone(),
            director_enabled: export.story.settings.director_enabled,
            pre_turn_director: export.story.settings.pre_turn_director,
            lore_events_enabled: export.story.settings.lore_events_enabled,
            lore_events_frequency: crate::db::validate_lore_events_frequency(
                &export.story.settings.lore_events_frequency,
            )
            .unwrap_or_else(|_| "medium".to_string()),
            auto_lore_archive: export.story.settings.auto_lore_archive,
        };

        let memory = if export.story.memory.summary.trim().is_empty()
            && export.story.memory.director_notes.trim().is_empty()
            && !export.story.memory.locked_by_user
        {
            None
        } else {
            Some(export.story.memory.clone())
        };

        let lorebook: Vec<LorebookInput> = export
            .story
            .lorebook
            .iter()
            .map(|l| LorebookInput {
                title: l.title.clone(),
                keywords: l.keywords.clone(),
                content: l.content.clone(),
                enabled: l.enabled,
                always_active: l.always_active,
            })
            .collect();

        let messages: Vec<ParsedMessage> = export
            .story
            .messages
            .into_iter()
            .filter_map(|m| {
                let role = parse_role_str(&m.role).or_else(|| Some("assistant".to_string()));
                let variants: Vec<String> = m
                    .variants
                    .into_iter()
                    .filter(|v| !v.is_empty())
                    .collect();
                if variants.is_empty() {
                    return None;
                }
                let active_variant = if m.active_variant < variants.len() {
                    m.active_variant
                } else {
                    0
                };
                Some(ParsedMessage {
                    role,
                    speaker_id: if m.speaker_id.trim().is_empty() {
                        None
                    } else {
                        Some(m.speaker_id)
                    },
                    speaker_name: m.speaker_name,
                    avatar_initials: if m.avatar_initials.trim().is_empty() {
                        None
                    } else {
                        Some(m.avatar_initials)
                    },
                    avatar_accent: if m.avatar_accent.trim().is_empty() {
                        None
                    } else {
                        Some(m.avatar_accent)
                    },
                    variants,
                    active_variant,
                    timestamp: m.timestamp,
                })
            })
            .collect();

        let title = if export.story.title.trim().is_empty() {
            fallback_title.to_string()
        } else {
            export.story.title.trim().to_string()
        };

        return Ok(ParsedChatData {
            title,
            scenario_id: export.story.scenario_id,
            user_persona_id: if export.story.user_persona_id.trim().is_empty() {
                export.participants.user_persona.as_ref().map(|p| p.id.clone())
            } else {
                Some(export.story.user_persona_id)
            },
            user_persona_name: export.participants.user_persona.map(|p| p.name),
            active_character_ids: export.story.active_character_ids,
            character_names: export
                .participants
                .characters
                .into_iter()
                .map(|c| c.name)
                .collect(),
            settings,
            memory,
            lorebook,
            messages,
            warnings,
            is_lossless_v1: true,
        });
    }

    if let Some(obj) = root.as_object() {
        let title = json_opt_str(obj, &["title", "chat_name", "name"])
            .unwrap_or_else(|| fallback_title.to_string());
        let user_persona_id = json_opt_str(obj, &["user_persona_id"]);
        let user_persona_name = json_opt_str(obj, &["user_name", "persona_name"]);
        let active_character_ids = obj
            .get("active_character_ids")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let mut character_names = Vec::new();
        if let Some(cname) = json_opt_str(obj, &["character_name", "char_name"]) {
            character_names.push(cname);
        }

        let settings = parse_settings_from_json(obj.get("settings"));
        let memory = parse_memory_from_json(obj.get("memory"));
        let lorebook = parse_lorebook_from_json(obj.get("lorebook"))?;

        let raw_msgs = obj
            .get("messages")
            .or_else(|| obj.get("chat"))
            .or_else(|| obj.get("turns"))
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                "Oggetto JSON privo di array messaggi ('messages' o 'chat').".to_string()
            })?;

        if raw_msgs.len() > MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
            ));
        }

        let mut messages = Vec::new();
        let mut skipped_system = false;
        let def_char = character_names.first().map(String::as_str);
        for item in raw_msgs {
            match parse_message_from_json_value(
                item,
                user_persona_name.as_deref(),
                def_char,
            )? {
                Some(m) => messages.push(m),
                None => {
                    if item
                        .as_object()
                        .and_then(|o| o.get("role").and_then(|v| v.as_str()))
                        .map(|r| r.eq_ignore_ascii_case("system"))
                        .unwrap_or(false)
                    {
                        skipped_system = true;
                    }
                }
            }
        }

        if messages.is_empty() {
            return Err("Nessun messaggio valido trovato nel file JSON.".to_string());
        }

        let mut warnings = Vec::new();
        if skipped_system {
            warnings.push("Eventuali messaggi di sistema sono stati ignorati.".to_string());
        }

        return Ok(ParsedChatData {
            title,
            scenario_id: json_opt_str(obj, &["scenario_id"]),
            user_persona_id,
            user_persona_name,
            active_character_ids,
            character_names,
            settings,
            memory,
            lorebook,
            messages,
            warnings,
            is_lossless_v1: false,
        });
    }

    if let Some(arr) = root.as_array() {
        if arr.len() > MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
            ));
        }
        let mut messages = Vec::new();
        for item in arr {
            if let Some(m) = parse_message_from_json_value(item, None, None)? {
                messages.push(m);
            }
        }
        if messages.is_empty() {
            return Err("Nessun messaggio valido trovato nell'array JSON.".to_string());
        }
        return Ok(ParsedChatData {
            title: fallback_title.to_string(),
            scenario_id: None,
            user_persona_id: None,
            user_persona_name: None,
            active_character_ids: Vec::new(),
            character_names: Vec::new(),
            settings: StorySettings::default(),
            memory: None,
            lorebook: Vec::new(),
            messages,
            warnings: Vec::new(),
            is_lossless_v1: false,
        });
    }

    Err("Formato JSON non riconosciuto: atteso un oggetto chat o un array di messaggi.".to_string())
}

fn is_jsonl_metadata_header(obj: &serde_json::Map<String, Value>) -> bool {
    let has_msg_fields = obj.contains_key("mes")
        || obj.contains_key("content")
        || obj.contains_key("text")
        || obj.contains_key("message")
        || obj.contains_key("swipes")
        || obj.contains_key("variants");
    if has_msg_fields {
        return false;
    }
    obj.contains_key("user_name")
        || obj.contains_key("character_name")
        || obj.contains_key("chat_metadata")
        || obj.contains_key("create_date")
}

fn parse_jsonl_chat(content: &str, fallback_title: &str) -> Result<ParsedChatData, String> {
    let mut title = fallback_title.to_string();
    let mut user_persona_name: Option<String> = None;
    let mut character_names: Vec<String> = Vec::new();
    let mut messages: Vec<ParsedMessage> = Vec::new();
    let mut skipped_system = false;

    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val: Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("Riga {} non valida nel file JSONL: {e}", idx + 1))?;

        let Some(obj) = val.as_object() else {
            return Err(format!(
                "Riga {} non valida nel file JSONL: atteso oggetto JSON.",
                idx + 1
            ));
        };

        if is_jsonl_metadata_header(obj) {
            if let Some(u) = json_opt_str(obj, &["user_name"]) {
                user_persona_name = Some(u);
            }
            if let Some(c) = json_opt_str(obj, &["character_name"]) {
                if !character_names.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
                    character_names.push(c);
                }
            }
            if let Some(t) = json_opt_str(obj, &["title", "chat_name"]) {
                title = t;
            } else if let Some(t) = obj
                .get("chat_metadata")
                .and_then(|v| v.as_object())
                .and_then(|m| json_opt_str(m, &["title", "scenario"]))
            {
                title = t;
            }
            continue;
        }

        if messages.len() >= MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat JSONL supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
            ));
        }

        let def_char = character_names.first().map(String::as_str);
        match parse_message_from_json_value(&val, user_persona_name.as_deref(), def_char)? {
            Some(m) => messages.push(m),
            None => {
                if obj
                    .get("is_system")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                    || obj
                        .get("role")
                        .and_then(|v| v.as_str())
                        .map(|r| r.eq_ignore_ascii_case("system"))
                        .unwrap_or(false)
                {
                    skipped_system = true;
                }
            }
        }
    }

    if messages.is_empty() {
        return Err("Nessun messaggio valido trovato nel file JSONL.".to_string());
    }

    if title == fallback_title && !character_names.is_empty() {
        title = format!("{} — {}", character_names[0], fallback_title);
    }

    let mut warnings = Vec::new();
    if skipped_system {
        warnings.push("Eventuali righe di sistema SillyTavern sono state ignorate.".to_string());
    }

    Ok(ParsedChatData {
        title,
        scenario_id: None,
        user_persona_id: None,
        user_persona_name,
        active_character_ids: Vec::new(),
        character_names,
        settings: StorySettings::default(),
        memory: None,
        lorebook: Vec::new(),
        messages,
        warnings,
        is_lossless_v1: false,
    })
}

fn clean_markdown_inline(s: &str) -> String {
    s.replace("**", "").trim().to_string()
}

fn flush_text_block(
    messages: &mut Vec<ParsedMessage>,
    speaker: Option<String>,
    timestamp: String,
    lines: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(spk) = speaker {
        let mut body = lines.join("\n");
        body = body.trim().to_string();
        if !body.is_empty() {
            if messages.len() >= MAX_IMPORT_MESSAGES {
                return Err(format!(
                    "La chat supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
                ));
            }
            messages.push(ParsedMessage {
                role: None,
                speaker_id: None,
                speaker_name: spk,
                avatar_initials: None,
                avatar_accent: None,
                variants: vec![body],
                active_variant: 0,
                timestamp,
            });
        }
    }
    lines.clear();
    Ok(())
}

fn parse_markdown_chat(content: &str, fallback_title: &str) -> Result<ParsedChatData, String> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut title = String::new();
    let mut settings = StorySettings::default();
    let mut messages: Vec<ParsedMessage> = Vec::new();

    let mut current_speaker: Option<String> = None;
    let mut body_lines: Vec<String> = Vec::new();
    let seen_any_h3 = normalized
        .lines()
        .any(|l| l.trim_start().starts_with("### "));

    for line in normalized.lines() {
        let trimmed = line.trim();

        if current_speaker.is_none() {
            if let Some(h1) = trimmed.strip_prefix("# ") {
                if title.is_empty() && !h1.trim().is_empty() {
                    title = h1.trim().to_string();
                    continue;
                }
            }
            if let Some(quote) = trimmed.strip_prefix('>') {
                let clean = clean_markdown_inline(quote);
                if let Some(rest) = clean
                    .strip_prefix("Stile letterario:")
                    .or_else(|| clean.strip_prefix("Stile:"))
                {
                    settings.literary_style = parse_literary_style_from_export(rest);
                    continue;
                }
                if let Some(rest) = clean
                    .strip_prefix("Modalità Esplicita:")
                    .or_else(|| clean.strip_prefix("Esplicito:"))
                {
                    if let Some(flag) = parse_explicit_flag_str(rest) {
                        settings.explicit_mode = flag;
                    }
                    continue;
                }
            }
            if trimmed == "---" || trimmed == "***" {
                continue;
            }
        }

        let heading_speaker = if let Some(spk) = trimmed.strip_prefix("### ") {
            Some(spk.trim().to_string())
        } else if !seen_any_h3 {
            trimmed.strip_prefix("## ").map(|spk| spk.trim().to_string())
        } else {
            None
        };

        if let Some(spk) = heading_speaker {
            if !spk.is_empty() {
                flush_text_block(
                    &mut messages,
                    current_speaker.take(),
                    String::new(),
                    &mut body_lines,
                )?;
                current_speaker = Some(spk);
                continue;
            }
        }

        if current_speaker.is_some() {
            body_lines.push(line.to_string());
        }
    }

    flush_text_block(
        &mut messages,
        current_speaker.take(),
        String::new(),
        &mut body_lines,
    )?;

    // Fallback per chat Markdown in formato `**Nome:** testo`
    if messages.is_empty() {
        let mut cur_spk: Option<String> = None;
        let mut cur_lines: Vec<String> = Vec::new();
        for line in normalized.lines() {
            let trimmed = line.trim();
            if let Some(after_open) = trimmed.strip_prefix("**") {
                if let Some(close_idx) = after_open.find("**:") {
                    let spk = after_open[..close_idx].trim();
                    let rest = after_open[close_idx + 3..].trim();
                    if !spk.is_empty() {
                        flush_text_block(
                            &mut messages,
                            cur_spk.take(),
                            String::new(),
                            &mut cur_lines,
                        )?;
                        cur_spk = Some(spk.to_string());
                        if !rest.is_empty() {
                            cur_lines.push(rest.to_string());
                        }
                        continue;
                    }
                }
            }
            if cur_spk.is_some() {
                cur_lines.push(line.to_string());
            }
        }
        flush_text_block(&mut messages, cur_spk.take(), String::new(), &mut cur_lines)?;
    }

    if messages.is_empty() {
        return Err("Nessun turno narrativo trovato nel file Markdown.".to_string());
    }

    if title.is_empty() {
        title = fallback_title.to_string();
    }

    Ok(ParsedChatData {
        title,
        scenario_id: None,
        user_persona_id: None,
        user_persona_name: None,
        active_character_ids: Vec::new(),
        character_names: Vec::new(),
        settings,
        memory: None,
        lorebook: Vec::new(),
        messages,
        warnings: Vec::new(),
        is_lossless_v1: false,
    })
}

fn to_readable_title_if_all_caps(raw: &str) -> String {
    let trimmed = raw.trim();
    let has_alpha = trimmed.chars().any(|c| c.is_alphabetic());
    let all_upper = has_alpha
        && trimmed
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase());
    if !all_upper {
        return trimmed.to_string();
    }

    const LOWER_WORDS: [&str; 14] = [
        "il", "lo", "la", "i", "gli", "le", "di", "a", "da", "in", "su", "sul", "con", "e",
    ];

    trimmed
        .split_whitespace()
        .enumerate()
        .map(|(idx, word)| {
            let lower = word.to_lowercase();
            if idx > 0 && LOWER_WORDS.contains(&lower.as_str()) {
                lower
            } else {
                let mut chars = lower.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_txt_speaker_header(trimmed: &str) -> Option<(String, String)> {
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') || trimmed.contains("][") {
        return None;
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    if inner.is_empty() {
        return None;
    }

    if let Some((spk, ts)) = inner.rsplit_once(" — ") {
        let s = spk.trim();
        if !s.is_empty() {
            return Some((s.to_string(), ts.trim().to_string()));
        }
    }
    if let Some((spk, ts)) = inner.rsplit_once(" – ") {
        let s = spk.trim();
        if !s.is_empty() {
            return Some((s.to_string(), ts.trim().to_string()));
        }
    }
    if let Some((spk, ts)) = inner.rsplit_once(" - ") {
        let ts_t = ts.trim();
        if ts_t
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false)
        {
            let s = spk.trim();
            if !s.is_empty() {
                return Some((s.to_string(), ts_t.to_string()));
            }
        }
    }

    Some((inner.to_string(), String::new()))
}

fn parse_txt_chat(content: &str, fallback_title: &str) -> Result<ParsedChatData, String> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut title = String::new();
    let mut settings = StorySettings::default();
    let mut messages: Vec<ParsedMessage> = Vec::new();

    let mut current_speaker: Option<String> = None;
    let mut current_ts = String::new();
    let mut body_lines: Vec<String> = Vec::new();

    for line in normalized.lines() {
        let trimmed = line.trim();

        if let Some((spk, ts)) = parse_txt_speaker_header(trimmed) {
            flush_text_block(
                &mut messages,
                current_speaker.take(),
                std::mem::take(&mut current_ts),
                &mut body_lines,
            )?;
            current_speaker = Some(spk);
            current_ts = ts;
            continue;
        }

        if current_speaker.is_none() {
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.len() >= 4 && trimmed.chars().all(|c| c == '=') {
                continue;
            }
            if trimmed.starts_with("Stile:") || trimmed.contains("| Esplicito:") {
                for part in trimmed.split('|') {
                    let p = part.trim();
                    if let Some(val) = p.strip_prefix("Stile:") {
                        settings.literary_style = parse_literary_style_from_export(val);
                    } else if let Some(val) = p
                        .strip_prefix("Esplicito:")
                        .or_else(|| p.strip_prefix("Modalità Esplicita:"))
                    {
                        if let Some(flag) = parse_explicit_flag_str(val) {
                            settings.explicit_mode = flag;
                        }
                    }
                }
                continue;
            }
            if title.is_empty() {
                title = to_readable_title_if_all_caps(trimmed);
                continue;
            }
        } else {
            body_lines.push(line.to_string());
        }
    }

    flush_text_block(
        &mut messages,
        current_speaker.take(),
        std::mem::take(&mut current_ts),
        &mut body_lines,
    )?;

    if messages.is_empty() {
        return Err("Nessun messaggio nel formato [Speaker] trovato nel file TXT.".to_string());
    }

    if title.is_empty() {
        title = fallback_title.to_string();
    }

    Ok(ParsedChatData {
        title,
        scenario_id: None,
        user_persona_id: None,
        user_persona_name: None,
        active_character_ids: Vec::new(),
        character_names: Vec::new(),
        settings,
        memory: None,
        lorebook: Vec::new(),
        messages,
        warnings: Vec::new(),
        is_lossless_v1: false,
    })
}

pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            let rest = &input[i..];
            let lower_prefix: String = rest
                .chars()
                .take(8)
                .flat_map(|c| c.to_lowercase())
                .collect();
            if let Some((entity_len, replacement)) = if lower_prefix.starts_with("&amp;") {
                Some((5, "&"))
            } else if lower_prefix.starts_with("&lt;") {
                Some((4, "<"))
            } else if lower_prefix.starts_with("&gt;") {
                Some((4, ">"))
            } else if lower_prefix.starts_with("&quot;") {
                Some((6, "\""))
            } else if lower_prefix.starts_with("&#x27;") {
                Some((6, "'"))
            } else if lower_prefix.starts_with("&#39;") {
                Some((5, "'"))
            } else if lower_prefix.starts_with("&apos;") {
                Some((6, "'"))
            } else if lower_prefix.starts_with("&nbsp;") {
                Some((6, " "))
            } else {
                None
            } {
                out.push_str(replacement);
                i += entity_len;
                continue;
            }
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn html_turn_fragment_to_text(fragment: &str) -> String {
    let mut converted = String::with_capacity(fragment.len());
    let mut rest = fragment;

    while let Some(lt) = rest.find('<') {
        converted.push_str(&rest[..lt]);
        let after_lt = &rest[lt + 1..];
        if let Some(gt) = after_lt.find('>') {
            let tag_inner = after_lt[..gt].trim();
            let tag_name = tag_inner
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_ascii_lowercase();
            match tag_name.as_str() {
                "em" | "/em" | "i" | "/i" => converted.push('*'),
                "br" => converted.push('\n'),
                _ => {}
            }
            rest = &after_lt[gt + 1..];
        } else {
            converted.push_str(&rest[lt..]);
            rest = "";
            break;
        }
    }
    converted.push_str(rest);
    decode_html_entities(&converted)
}

fn find_tag_blocks<'a>(html: &'a str, tag: &str) -> Vec<&'a str> {
    let lower = html.to_ascii_lowercase();
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut cursor = 0;

    while let Some(rel_start) = lower[cursor..].find(&open_prefix) {
        let start = cursor + rel_start;
        let after_name_idx = start + open_prefix.len();
        let next_char = lower[after_name_idx..].chars().next();
        if !matches!(next_char, Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n')) {
            cursor = after_name_idx;
            continue;
        }
        let Some(rel_open_end) = lower[after_name_idx..].find('>') else {
            break;
        };
        let content_start = after_name_idx + rel_open_end + 1;
        let Some(rel_close) = lower[content_start..].find(&close_tag) else {
            break;
        };
        let content_end = content_start + rel_close;
        blocks.push(&html[content_start..content_end]);
        cursor = content_end + close_tag.len();
    }

    blocks
}

fn parse_html_chat(content: &str, fallback_title: &str) -> Result<ParsedChatData, String> {
    let mut title = find_tag_blocks(content, "h1")
        .into_iter()
        .next()
        .map(|s| decode_html_entities(&strip_html_tags(s)).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();

    if title.is_empty() {
        if let Some(t) = find_tag_blocks(content, "title").into_iter().next() {
            let decoded = decode_html_entities(&strip_html_tags(t)).trim().to_string();
            let cleaned = decoded
                .strip_suffix("— AI Chara-Play")
                .unwrap_or(&decoded)
                .trim()
                .to_string();
            if !cleaned.is_empty() {
                title = cleaned;
            }
        }
    }
    if title.is_empty() {
        title = fallback_title.to_string();
    }

    let mut settings = StorySettings::default();
    for div_inner in find_tag_blocks(content, "div") {
        let meta_text = decode_html_entities(&strip_html_tags(div_inner));
        if meta_text.contains("Stile letterario:") || meta_text.contains("Modalità Esplicita:") {
            for seg in meta_text.split(['·', '|']) {
                let s = seg.trim();
                if let Some(val) = s.strip_prefix("Stile letterario:") {
                    settings.literary_style = parse_literary_style_from_export(val);
                } else if let Some(val) = s.strip_prefix("Modalità Esplicita:") {
                    if let Some(flag) = parse_explicit_flag_str(val) {
                        settings.explicit_mode = flag;
                    }
                }
            }
        }
    }

    let mut messages: Vec<ParsedMessage> = Vec::new();
    let articles = find_tag_blocks(content, "article");

    for article in articles {
        if messages.len() >= MAX_IMPORT_MESSAGES {
            return Err(format!(
                "La chat HTML supera il limite massimo di {MAX_IMPORT_MESSAGES} messaggi."
            ));
        }

        let speaker = find_tag_blocks(article, "h3")
            .into_iter()
            .next()
            .map(|h| decode_html_entities(&strip_html_tags(h)).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Personaggio".to_string());

        let paragraphs: Vec<String> = find_tag_blocks(article, "p")
            .into_iter()
            .map(|p| html_turn_fragment_to_text(p).trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();

        let body = paragraphs.join("\n\n");
        if body.is_empty() {
            continue;
        }

        messages.push(ParsedMessage {
            role: None,
            speaker_id: None,
            speaker_name: speaker,
            avatar_initials: None,
            avatar_accent: None,
            variants: vec![body],
            active_variant: 0,
            timestamp: String::new(),
        });
    }

    if messages.is_empty() {
        return Err(
            "Nessun turno narrativo (<article class=\"turn\">) trovato nel file HTML.".to_string(),
        );
    }

    Ok(ParsedChatData {
        title,
        scenario_id: None,
        user_persona_id: None,
        user_persona_name: None,
        active_character_ids: Vec::new(),
        character_names: Vec::new(),
        settings,
        memory: None,
        lorebook: Vec::new(),
        messages,
        warnings: Vec::new(),
        is_lossless_v1: false,
    })
}

fn parse_chat_content(
    content: &str,
    format: &str,
    fallback_title: &str,
) -> Result<ParsedChatData, String> {
    match format {
        "json" => parse_json_chat(content, fallback_title),
        "jsonl" => parse_jsonl_chat(content, fallback_title),
        "md" => parse_markdown_chat(content, fallback_title),
        "txt" => parse_txt_chat(content, fallback_title),
        "html" => parse_html_chat(content, fallback_title),
        other => Err(format!("Formato chat non supportato: {other}")),
    }
}

fn is_user_keyword(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "tu" | "utente" | "user" | "you" | "io" | "protagonista"
    )
}

fn make_excerpt(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= max_chars {
        collapsed
    } else {
        let prefix: String = collapsed.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{prefix}…")
    }
}

struct SpeakerAnalysis {
    detected_speakers: Vec<DetectedSpeaker>,
    guessed_roles_by_key: HashMap<String, String>,
    suggested_persona_id: Option<String>,
    suggested_character_ids: Vec<String>,
    warnings: Vec<String>,
}

fn analyze_speakers_and_participants(
    parsed: &ParsedChatData,
    personas: &[Persona],
    characters: &[Character],
) -> SpeakerAnalysis {
    struct Accum {
        display_name: String,
        count: usize,
        explicit_user: usize,
        explicit_assistant: usize,
        resolved_role: Option<String>,
        matched_persona_id: Option<String>,
        matched_character_id: Option<String>,
    }

    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, Accum> = HashMap::new();

    for msg in &parsed.messages {
        let key = msg.speaker_name.trim().to_ascii_lowercase();
        let entry = map.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            Accum {
                display_name: msg.speaker_name.trim().to_string(),
                count: 0,
                explicit_user: 0,
                explicit_assistant: 0,
                resolved_role: None,
                matched_persona_id: None,
                matched_character_id: None,
            }
        });
        entry.count += 1;
        match msg.role.as_deref() {
            Some("user") => entry.explicit_user += 1,
            Some("assistant") => entry.explicit_assistant += 1,
            _ => {}
        }
    }

    let mut any_explicit_roles = false;
    let mut any_db_or_keyword_match = false;
    let mut has_unresolved = false;

    for key in &order {
        let acc = map.get_mut(key).unwrap();
        if acc.explicit_user > 0 || acc.explicit_assistant > 0 {
            any_explicit_roles = true;
            acc.resolved_role = Some(if acc.explicit_user >= acc.explicit_assistant {
                "user".to_string()
            } else {
                "assistant".to_string()
            });
            if acc.resolved_role.as_deref() == Some("user") {
                if let Some(p) = personas
                    .iter()
                    .find(|p| p.name.trim().eq_ignore_ascii_case(&acc.display_name))
                {
                    acc.matched_persona_id = Some(p.id.clone());
                }
            } else if let Some(c) = characters
                .iter()
                .find(|c| c.name.trim().eq_ignore_ascii_case(&acc.display_name))
            {
                acc.matched_character_id = Some(c.id.clone());
            }
            continue;
        }

        if let Some(p) = personas
            .iter()
            .find(|p| p.name.trim().eq_ignore_ascii_case(&acc.display_name))
        {
            acc.resolved_role = Some("user".to_string());
            acc.matched_persona_id = Some(p.id.clone());
            any_db_or_keyword_match = true;
        } else if is_user_keyword(&acc.display_name) {
            acc.resolved_role = Some("user".to_string());
            any_db_or_keyword_match = true;
        } else if let Some(c) = characters
            .iter()
            .find(|c| c.name.trim().eq_ignore_ascii_case(&acc.display_name))
        {
            acc.resolved_role = Some("assistant".to_string());
            acc.matched_character_id = Some(c.id.clone());
            any_db_or_keyword_match = true;
        } else {
            has_unresolved = true;
        }
    }

    let mut warnings = parsed.warnings.clone();

    if has_unresolved {
        let has_user_already = order
            .iter()
            .any(|k| map[k].resolved_role.as_deref() == Some("user"));
        let has_assistant_already = order
            .iter()
            .any(|k| map[k].resolved_role.as_deref() == Some("assistant"));

        let mut unresolved_assigned_user = has_user_already;
        for (idx, key) in order.iter().enumerate() {
            let acc = map.get_mut(key).unwrap();
            if acc.resolved_role.is_some() {
                continue;
            }
            if !any_db_or_keyword_match && !any_explicit_roles {
                // Stima coerente quando nessuno speaker corrisponde al DB:
                // con 2+ speaker, il primo e' stimato 'assistant' (apertura/personaggio) e il secondo 'user'.
                let role = if idx == 1 { "user" } else { "assistant" };
                acc.resolved_role = Some(role.to_string());
            } else if !unresolved_assigned_user && has_assistant_already {
                acc.resolved_role = Some("user".to_string());
                unresolved_assigned_user = true;
            } else {
                acc.resolved_role = Some("assistant".to_string());
            }
        }

        if !any_db_or_keyword_match && !any_explicit_roles && !order.is_empty() {
            warnings.push(
                "Nessuno speaker corrisponde ai profili o personaggi salvati: i ruoli sono stati stimati automaticamente. Verificali o invertili prima di confermare l'importazione."
                    .to_string(),
            );
        } else if !any_explicit_roles {
            warnings.push(
                "Alcuni speaker non corrispondono ai profili o personaggi salvati: verifica i ruoli assegnati prima di confermare."
                    .to_string(),
            );
        }
    }

    let mut detected_speakers = Vec::with_capacity(order.len());
    let mut guessed_roles_by_key = HashMap::with_capacity(order.len());
    for key in &order {
        let acc = &map[key];
        let role = acc
            .resolved_role
            .clone()
            .unwrap_or_else(|| "assistant".to_string());
        guessed_roles_by_key.insert(key.clone(), role.clone());
        detected_speakers.push(DetectedSpeaker {
            name: acc.display_name.clone(),
            count: acc.count,
            guessed_role: role,
        });
    }

    // Suggerimento Persona Utente
    let mut suggested_persona_id: Option<String> = None;
    if let Some(ref pid) = parsed.user_persona_id {
        if personas.iter().any(|p| &p.id == pid) {
            suggested_persona_id = Some(pid.clone());
        }
    }
    if suggested_persona_id.is_none() {
        if let Some(ref pname) = parsed.user_persona_name {
            if let Some(p) = personas
                .iter()
                .find(|p| p.name.trim().eq_ignore_ascii_case(pname.trim()))
            {
                suggested_persona_id = Some(p.id.clone());
            }
        }
    }
    if suggested_persona_id.is_none() {
        for key in &order {
            if let Some(ref pid) = map[key].matched_persona_id {
                suggested_persona_id = Some(pid.clone());
                break;
            }
        }
    }
    if suggested_persona_id.is_none() {
        suggested_persona_id = personas
            .iter()
            .find(|p| p.is_default)
            .or_else(|| personas.first())
            .map(|p| p.id.clone());
    }

    // Suggerimento Personaggi AI
    let mut suggested_character_ids: Vec<String> = Vec::new();
    let mut seen_chars = HashSet::new();
    for cid in &parsed.active_character_ids {
        if characters.iter().any(|c| &c.id == cid) && seen_chars.insert(cid.clone()) {
            suggested_character_ids.push(cid.clone());
        }
    }
    for cname in &parsed.character_names {
        if let Some(c) = characters
            .iter()
            .find(|c| c.name.trim().eq_ignore_ascii_case(cname.trim()))
        {
            if seen_chars.insert(c.id.clone()) {
                suggested_character_ids.push(c.id.clone());
            }
        }
    }
    for key in &order {
        if let Some(ref cid) = map[key].matched_character_id {
            if seen_chars.insert(cid.clone()) {
                suggested_character_ids.push(cid.clone());
            }
        }
    }
    if suggested_character_ids.is_empty() {
        if let Some(first) = characters.first() {
            suggested_character_ids.push(first.id.clone());
        }
    }

    SpeakerAnalysis {
        detected_speakers,
        guessed_roles_by_key,
        suggested_persona_id,
        suggested_character_ids,
        warnings,
    }
}

pub fn inspect_chat_file(
    raw_path: &str,
    portable: &PortablePaths,
    db: &DatabaseManager,
) -> Result<ChatImportPreview, String> {
    let validated = validate_and_read_chat_file(raw_path, portable)?;
    let fallback_title = validated
        .canonical_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Chat Importata");

    let parsed = parse_chat_content(&validated.content, &validated.format, fallback_title)?;
    let personas = db.list_personas()?;
    let characters = db.list_characters()?;
    let analysis = analyze_speakers_and_participants(&parsed, &personas, &characters);

    let preview_messages = parsed
        .messages
        .iter()
        .take(5)
        .map(|msg| {
            let key = msg.speaker_name.trim().to_ascii_lowercase();
            let role = msg
                .role
                .clone()
                .or_else(|| analysis.guessed_roles_by_key.get(&key).cloned())
                .unwrap_or_else(|| "assistant".to_string());
            let active_text = msg
                .variants
                .get(msg.active_variant)
                .or_else(|| msg.variants.first())
                .map(String::as_str)
                .unwrap_or("");
            ImportPreviewMessage {
                speaker_name: msg.speaker_name.clone(),
                role,
                excerpt: make_excerpt(active_text, 180),
            }
        })
        .collect();

    Ok(ChatImportPreview {
        path: validated.display_path,
        filename: validated.filename,
        format: validated.format,
        size_bytes: validated.size_bytes,
        title: parsed.title,
        literary_style: parsed.settings.literary_style,
        explicit_mode: parsed.settings.explicit_mode,
        message_count: parsed.messages.len(),
        lorebook_count: parsed.lorebook.len(),
        has_memory: parsed.memory.is_some(),
        detected_speakers: analysis.detected_speakers,
        preview_messages,
        suggested_persona_id: analysis.suggested_persona_id,
        suggested_character_ids: analysis.suggested_character_ids,
        warnings: analysis.warnings,
    })
}

fn lookup_speaker_role_override(
    overrides: &HashMap<String, String>,
    speaker_name: &str,
) -> Result<Option<String>, String> {
    let raw = overrides.get(speaker_name).or_else(|| {
        let target = speaker_name.trim();
        overrides
            .iter()
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(target))
            .map(|(_, v)| v)
    });

    let Some(val) = raw else {
        return Ok(None);
    };

    let norm = val.trim().to_ascii_lowercase();
    if norm == "user" || norm == "assistant" {
        Ok(Some(norm))
    } else {
        Err(format!(
            "Ruolo non valido («{val}») per lo speaker «{speaker_name}»: usa 'user' oppure 'assistant'."
        ))
    }
}

pub fn import_chat_file(
    raw_path: &str,
    options: ChatImportOptions,
    portable: &PortablePaths,
    db: &DatabaseManager,
) -> Result<Story, String> {
    let validated = validate_and_read_chat_file(raw_path, portable)?;
    let fallback_title = validated
        .canonical_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Chat Importata");

    let parsed = parse_chat_content(&validated.content, &validated.format, fallback_title)?;
    let personas = db.list_personas()?;
    let characters = db.list_characters()?;
    let analysis = analyze_speakers_and_participants(&parsed, &personas, &characters);

    let title = options
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or(parsed.title);

    let chosen_persona_id = options
        .user_persona_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(analysis.suggested_persona_id);

    let resolved_persona = chosen_persona_id
        .as_deref()
        .and_then(|pid| personas.iter().find(|p| p.id == pid))
        .or_else(|| personas.iter().find(|p| p.is_default))
        .or_else(|| personas.first());

    let active_character_ids = if !options.active_character_ids.is_empty() {
        options.active_character_ids
    } else {
        analysis.suggested_character_ids
    };

    let mut messages = Vec::with_capacity(parsed.messages.len());
    let fallback_ts = local_hhmm();

    for msg in parsed.messages {
        let key = msg.speaker_name.trim().to_ascii_lowercase();
        let override_role = lookup_speaker_role_override(&options.speaker_roles, &msg.speaker_name)?;
        let role = override_role
            .or(msg.role)
            .or_else(|| analysis.guessed_roles_by_key.get(&key).cloned())
            .unwrap_or_else(|| "assistant".to_string());

        let (speaker_id, default_initials, default_accent) = if role == "user" {
            let pid = resolved_persona
                .map(|p| p.id.clone())
                .or(msg.speaker_id)
                .unwrap_or_else(|| "persona_imported".to_string());
            let initials = resolved_persona
                .filter(|p| p.name.trim().eq_ignore_ascii_case(msg.speaker_name.trim()))
                .map(|p| p.avatar_initials.clone())
                .unwrap_or_else(|| compute_initials(&msg.speaker_name, "TU"));
            let accent = resolved_persona
                .map(|p| p.avatar_accent.clone())
                .unwrap_or_else(|| "#8E8578".to_string());
            (pid, initials, accent)
        } else {
            let matched_char = msg
                .speaker_id
                .as_deref()
                .and_then(|sid| characters.iter().find(|c| c.id == sid))
                .or_else(|| {
                    characters
                        .iter()
                        .find(|c| c.name.trim().eq_ignore_ascii_case(msg.speaker_name.trim()))
                })
                .or_else(|| {
                    active_character_ids
                        .first()
                        .and_then(|cid| characters.iter().find(|c| &c.id == cid))
                });

            let cid = matched_char
                .map(|c| c.id.clone())
                .or_else(|| active_character_ids.first().cloned())
                .or(msg.speaker_id)
                .unwrap_or_else(|| "char_imported".to_string());
            let initials = matched_char
                .filter(|c| c.name.trim().eq_ignore_ascii_case(msg.speaker_name.trim()))
                .map(|c| c.avatar_initials.clone())
                .unwrap_or_else(|| compute_initials(&msg.speaker_name, "AI"));
            let accent = matched_char
                .map(|c| c.avatar_accent.clone())
                .unwrap_or_else(|| CHAR_COLORS[0].to_string());
            (cid, initials, accent)
        };

        let avatar_initials = msg
            .avatar_initials
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_initials);
        let avatar_accent = sanitize_accent(msg.avatar_accent.as_deref(), &default_accent);
        let timestamp = if msg.timestamp.trim().is_empty() {
            fallback_ts.clone()
        } else {
            msg.timestamp
        };

        messages.push(ImportedMessageInsert {
            role,
            speaker_id,
            speaker_name: msg.speaker_name,
            avatar_initials,
            avatar_accent,
            active_variant: msg.active_variant,
            variants: msg.variants,
            timestamp,
        });
    }

    let memory = if options.import_memory {
        parsed.memory.unwrap_or_else(|| StoryMemory {
            summary: String::new(),
            director_notes: String::new(),
            locked_by_user: false,
            updated_at: utc_now_iso(),
            seen_until: None,
        })
    } else {
        StoryMemory {
            summary: String::new(),
            director_notes: String::new(),
            locked_by_user: false,
            updated_at: utc_now_iso(),
            seen_until: None,
        }
    };

    let lorebook = if options.import_lorebook {
        parsed.lorebook
    } else {
        Vec::new()
    };

    let settings = parsed.settings;
    if !parsed.is_lossless_v1 {
    }

    db.import_story(ImportedStoryInsert {
        title,
        scenario_id: parsed.scenario_id,
        user_persona_id: resolved_persona.map(|p| p.id.clone()),
        active_character_ids,
        settings,
        memory,
        lorebook,
        messages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        CharacterInput, LorebookEntry, MemoryUpdateInput, Message, PersonaInput, StoryCreateInput,
        StorySettingsPatch,
    };
    use crate::exporters::{
        build_export_participants, export_story_to_disk, export_story_to_disk_with_participants,
        ExportFormat,
    };
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::UNIX_EPOCH;

    static IMP_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempEnv {
        root: PathBuf,
        paths: PortablePaths,
        db: DatabaseManager,
    }

    impl TempEnv {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let seq = IMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "ai_chara_play_imp_{label}_{}_{}_{}",
                std::process::id(),
                nanos,
                seq
            ));
            let paths = PortablePaths::from_root(root.clone());
            paths.ensure_directories().unwrap();
            let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
            Self { root, paths, db }
        }
    }

    impl Drop for TempEnv {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn roundtrip_lossless_json_export_and_double_import() {
        let env = TempEnv::new("json_rt");
        let personas = env.db.list_personas().unwrap();
        let characters = env.db.list_characters().unwrap();

        let created = env
            .db
            .create_story(StoryCreateInput {
                title: "Archivio Lossless".to_string(),
                scenario_id: None,
                user_persona_id: Some(personas[0].id.clone()),
                active_character_ids: vec![characters[0].id.clone()],
            })
            .unwrap();

        env.db
            .update_story_settings(
                &created.id,
                StorySettingsPatch {
                    explicit_mode: Some(true),
                    literary_style: Some("noir".to_string()),
                    custom_style_prompt: Some("Pioggia e neon".to_string()),
                    pov: Some("first_person".to_string()),
                    response_length: Some("long".to_string()),
                    creativity: Some("vivid".to_string()),
                    director_enabled: Some(false),
                    ..Default::default()
                },
            )
            .unwrap();

        env.db
            .update_memory(
                &created.id,
                MemoryUpdateInput {
                    summary: "Indizio nella busta rossa.".to_string(),
                    director_notes: "Tensione crescente.".to_string(),
                    locked_by_user: Some(true),
                },
            )
            .unwrap();

        env.db
            .create_lorebook_entry(
                &created.id,
                LorebookInput {
                    title: "Busta Rossa".to_string(),
                    keywords: vec!["busta".to_string(), "sigillo".to_string()],
                    content: "Contiene le coordinate del porto.".to_string(),
                    enabled: true,
                    always_active: true,
                },
            )
            .unwrap();

        let m1 = env
            .db
            .append_message(
                &created.id,
                "assistant",
                &characters[0].id,
                &characters[0].name,
                &characters[0].avatar_initials,
                &characters[0].avatar_accent,
                "Prima variante",
            )
            .unwrap();
        env.db
            .add_message_variant(&created.id, &m1.id, "Seconda variante attiva")
            .unwrap();
        env.db
            .append_message(
                &created.id,
                "user",
                &personas[0].id,
                &personas[0].name,
                &personas[0].avatar_initials,
                &personas[0].avatar_accent,
                "Esamino il sigillo sulla busta.",
            )
            .unwrap();

        let full_story = env.db.get_story(&created.id).unwrap();
        let participants = build_export_participants(&full_story, &personas, &characters);
        let exported = export_story_to_disk_with_participants(
            &env.paths,
            &full_story,
            ExportFormat::Json,
            Some(&participants),
        )
        .unwrap();

        let listed = list_export_files_on_disk(&env.paths).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].format, "json");
        assert_eq!(listed[0].filename, "archivio-lossless.json");

        let preview = inspect_chat_file(&exported.saved_path, &env.paths, &env.db).unwrap();
        assert_eq!(preview.title, "Archivio Lossless");
        assert_eq!(preview.literary_style, "noir");
        assert!(preview.explicit_mode);
        assert_eq!(preview.message_count, 2);
        assert_eq!(preview.lorebook_count, 1);
        assert!(preview.has_memory);

        let imp1 = import_chat_file(
            &exported.saved_path,
            ChatImportOptions::default(),
            &env.paths,
            &env.db,
        )
        .unwrap();
        let imp2 = import_chat_file(
            &exported.saved_path,
            ChatImportOptions::default(),
            &env.paths,
            &env.db,
        )
        .unwrap();

        assert_ne!(imp1.id, full_story.id);
        assert_ne!(imp1.id, imp2.id);
        assert_eq!(imp1.settings, full_story.settings);
        assert_eq!(imp1.memory.summary, "Indizio nella busta rossa.");
        assert_eq!(imp1.memory.director_notes, "Tensione crescente.");
        assert!(imp1.memory.locked_by_user);
        assert_eq!(imp1.lorebook.len(), 1);
        assert_eq!(imp1.lorebook[0].title, "Busta Rossa");
        assert_eq!(imp1.messages.len(), 2);
        assert_eq!(imp1.messages[0].variants.len(), 2);
        assert_eq!(imp1.messages[0].active_variant, 1);
        assert_eq!(imp1.messages[0].variants[1], "Seconda variante attiva");
        assert_ne!(imp1.messages[0].id, imp2.messages[0].id);
        assert_ne!(imp1.lorebook[0].id, imp2.lorebook[0].id);
    }

    #[test]
    fn imports_md_txt_and_html_generated_by_exporters() {
        let env = TempEnv::new("exp_formats");
        let persona = env
            .db
            .create_persona(PersonaInput {
                name: "Lorenzo Conti".to_string(),
                role_summary: "".to_string(),
                appearance: "".to_string(),
                notes: "".to_string(),
                avatar_accent: None,
                is_default: false,
            })
            .unwrap();
        let character = env
            .db
            .create_character(CharacterInput {
                name: "Beatrice Moretti".to_string(),
                subtitle: "".to_string(),
                avatar_accent: None,
                appearance: "".to_string(),
                personality: "".to_string(),
                speech_style: "".to_string(),
                boundaries: "".to_string(),
                opening_message: "".to_string(),
                tags: vec![],
            })
            .unwrap();

        let story = Story {
            id: "story_fmt".to_string(),
            title: "Notte al Porto".to_string(),
            updated_at: "2026-12-12T10:00:00Z".to_string(),
            scenario_id: None,
            user_persona_id: persona.id.clone(),
            active_character_ids: vec![character.id.clone()],
            settings: StorySettings {
                explicit_mode: true,
                literary_style: "fantasy_epico".to_string(),
                ..Default::default()
            },
            memory: StoryMemory::default(),
            lorebook: vec![LorebookEntry {
                id: "l".to_string(),
                title: "x".to_string(),
                keywords: vec![],
                content: "y".to_string(),
                enabled: true,
                always_active: false,
                origin_message_id: None,
            }],
            messages: vec![
                Message {
                    id: "m1".to_string(),
                    role: "assistant".to_string(),
                    speaker_id: character.id.clone(),
                    speaker_name: "Beatrice Moretti".to_string(),
                    avatar_initials: "BM".to_string(),
                    avatar_accent: "#D4A359".to_string(),
                    active_variant: 0,
                    variants: vec![
                        "*Osserva la nebbia.* <script>alert(1)</script> & \"silenzio\" 'raro'\n\nSecondo paragrafo."
                            .to_string(),
                    ],
                    timestamp: "22:10".to_string(),
                    interrupted: false,
                    event_title: String::new(),
                },
                Message {
                    id: "m2".to_string(),
                    role: "user".to_string(),
                    speaker_id: persona.id.clone(),
                    speaker_name: "Lorenzo Conti".to_string(),
                    avatar_initials: "LC".to_string(),
                    avatar_accent: "#8E8578".to_string(),
                    active_variant: 0,
                    variants: vec!["Avanzo lungo il molo.".to_string()],
                    timestamp: "22:11".to_string(),
                    interrupted: false,
                    event_title: String::new(),
                },
            ],
            message_count: 0,
        };

        for fmt in [ExportFormat::Md, ExportFormat::Txt, ExportFormat::Html] {
            let exp = export_story_to_disk(&env.paths, &story, fmt).unwrap();
            let preview = inspect_chat_file(&exp.saved_path, &env.paths, &env.db).unwrap();
            assert_eq!(preview.literary_style, "fantasy_epico");
            assert!(preview.explicit_mode);
            assert_eq!(preview.message_count, 2);
            assert_eq!(preview.suggested_persona_id.as_deref(), Some(persona.id.as_str()));
            assert!(preview.suggested_character_ids.contains(&character.id));

            let imported = import_chat_file(
                &exp.saved_path,
                ChatImportOptions::default(),
                &env.paths,
                &env.db,
            )
            .unwrap();
            assert_eq!(imported.settings.literary_style, "fantasy_epico");
            assert!(imported.settings.explicit_mode);
            assert_eq!(imported.messages.len(), 2);
            assert_eq!(imported.messages[0].role, "assistant");
            assert_eq!(imported.messages[1].role, "user");
            assert!(imported.messages[0].variants[0].contains("<script>alert(1)</script>"));
            assert!(imported.messages[0].variants[0].contains("*Osserva la nebbia.*"));
            assert!(imported.messages[0].variants[0].contains("& \"silenzio\" 'raro'"));
            assert!(imported.messages[0].variants[0].contains("Secondo paragrafo."));
        }
    }

    #[test]
    fn imports_sillytavern_jsonl_and_supports_role_override() {
        let env = TempEnv::new("jsonl");
        let jsonl_path = env.root.join("st_chat.jsonl");
        let content = concat!(
            "{\"user_name\":\"Matteo\",\"character_name\":\"Elena\",\"create_date\":\"2026-12-01\",\"chat_metadata\":{}}\n",
            "{\"name\":\"Elena\",\"is_user\":false,\"send_date\":\"21:00\",\"mes\":\"Prima risposta\",\"swipes\":[\"Prima risposta\",\"Risposta alternativa\"],\"swipe_id\":1}\n",
            "{\"name\":\"Matteo\",\"is_user\":true,\"send_date\":\"21:01\",\"mes\":\"Ciao Elena.\"}\n"
        );
        fs::write(&jsonl_path, content).unwrap();

        let preview =
            inspect_chat_file(&jsonl_path.to_string_lossy(), &env.paths, &env.db).unwrap();
        assert_eq!(preview.format, "jsonl");
        assert_eq!(preview.message_count, 2);
        assert_eq!(preview.detected_speakers.len(), 2);

        let imported = import_chat_file(
            &jsonl_path.to_string_lossy(),
            ChatImportOptions::default(),
            &env.paths,
            &env.db,
        )
        .unwrap();
        assert_eq!(imported.messages.len(), 2);
        assert_eq!(imported.messages[0].role, "assistant");
        assert_eq!(imported.messages[0].variants.len(), 2);
        assert_eq!(imported.messages[0].active_variant, 1);
        assert_eq!(imported.messages[1].role, "user");

        // Role override invertito su file Markdown con speaker sconosciuti
        let md_path = env.root.join("unknown_speakers.md");
        fs::write(
            &md_path,
            "# Dialogo Sconosciuto\n\n### Sconosciuto A\n\nSalve.\n\n### Sconosciuto B\n\nBuonasera.\n",
        )
        .unwrap();

        let md_preview =
            inspect_chat_file(&md_path.to_string_lossy(), &env.paths, &env.db).unwrap();
        assert!(!md_preview.warnings.is_empty());
        assert_eq!(md_preview.detected_speakers[0].guessed_role, "assistant");
        assert_eq!(md_preview.detected_speakers[1].guessed_role, "user");

        let mut overrides = HashMap::new();
        overrides.insert("Sconosciuto A".to_string(), "user".to_string());
        overrides.insert("Sconosciuto B".to_string(), "assistant".to_string());
        let md_imported = import_chat_file(
            &md_path.to_string_lossy(),
            ChatImportOptions {
                speaker_roles: overrides,
                ..Default::default()
            },
            &env.paths,
            &env.db,
        )
        .unwrap();
        assert_eq!(md_imported.messages[0].role, "user");
        assert_eq!(md_imported.messages[1].role, "assistant");
    }

    #[test]
    fn rejects_oversized_files_and_symlinks() {
        let env = TempEnv::new("sec");
        let big_path = env.root.join("huge.txt");
        {
            let mut f = File::create(&big_path).unwrap();
            f.set_len(MAX_CHAT_IMPORT_BYTES + 1).unwrap();
            f.flush().unwrap();
        }
        let err = inspect_chat_file(&big_path.to_string_lossy(), &env.paths, &env.db)
            .expect_err("must reject > 16 MiB");
        assert!(err.contains("16 MiB"));

        let target = env.root.join("real.md");
        fs::write(&target, "# T\n\n### A\n\nciao\n").unwrap();

        #[cfg(windows)]
        {
            let link_path = env.paths.exports_dir.join("link.md");
            if std::os::windows::fs::symlink_file(&target, &link_path).is_ok() {
                let link_err = inspect_chat_file(&link_path.to_string_lossy(), &env.paths, &env.db)
                    .expect_err("must reject symlink");
                assert!(link_err.contains("collegamenti simbolici"));
                let listed = list_export_files_on_disk(&env.paths).unwrap();
                assert!(listed.is_empty());
            }
        }
    }
}
