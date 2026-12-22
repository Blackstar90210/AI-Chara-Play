use crate::db::{utc_now_iso, Character, Persona, Story};
use crate::portable::{path_to_display_string, PortableFolderKind, PortablePaths};
use serde::{Deserialize, Serialize};
use std::fs;

pub const CHAT_EXPORT_SCHEMA_V1: &str = "ai_chara_play_chat_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Md,
    Txt,
    Html,
    Json,
}

impl ExportFormat {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "md" | "markdown" => Ok(Self::Md),
            "txt" | "text" => Ok(Self::Txt),
            "html" => Ok(Self::Html),
            "json" => Ok(Self::Json),
            other => Err(format!(
                "Formato di esportazione non valido («{other}»): usa 'md', 'txt', 'html' oppure 'json'."
            )),
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Md => "md",
            Self::Txt => "txt",
            Self::Html => "html",
            Self::Json => "json",
        }
    }

    pub fn media_type(self) -> &'static str {
        match self {
            Self::Md => "text/markdown; charset=utf-8",
            Self::Txt => "text/plain; charset=utf-8",
            Self::Html => "text/html; charset=utf-8",
            Self::Json => "application/json; charset=utf-8",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportPersonaSnapshot {
    pub id: String,
    pub name: String,
    pub bio: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportCharacterSnapshot {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub avatar_initials: String,
    pub avatar_accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ExportParticipants {
    pub user_persona: Option<ExportPersonaSnapshot>,
    pub characters: Vec<ExportCharacterSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoryJsonExportV1 {
    pub schema: String,
    pub exported_at: String,
    pub app_version: String,
    pub story: Story,
    pub participants: ExportParticipants,
}

pub fn build_export_participants(
    story: &Story,
    personas: &[Persona],
    characters: &[Character],
) -> ExportParticipants {
    let user_persona = personas
        .iter()
        .find(|p| p.id == story.user_persona_id)
        .map(|p| ExportPersonaSnapshot {
            id: p.id.clone(),
            name: p.name.clone(),
            bio: p.role_summary.clone(),
            avatar_initials: p.avatar_initials.clone(),
            avatar_accent: p.avatar_accent.clone(),
        });

    let active_chars = story
        .active_character_ids
        .iter()
        .filter_map(|cid| characters.iter().find(|c| &c.id == cid))
        .map(|c| ExportCharacterSnapshot {
            id: c.id.clone(),
            name: c.name.clone(),
            tagline: c.subtitle.clone(),
            avatar_initials: c.avatar_initials.clone(),
            avatar_accent: c.avatar_accent.clone(),
        })
        .collect();

    ExportParticipants {
        user_persona,
        characters: active_chars,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportResult {
    pub filename: String,
    pub media_type: String,
    pub content: String,
    pub saved_path: String,
}

pub fn style_label(style_key: &str) -> &str {
    match style_key {
        "classico" => "Classico / Ottocentesco",
        "gotico" => "Gotico",
        "noir" => "Noir",
        "fantasy_epico" | "fantasy" => "Fantasy Epico",
        "intimista" => "Intimista",
        "contemporaneo" => "Contemporaneo",
        "erotico" => "Erotico",
        "personalizzato" => "Personalizzato",
        other => other,
    }
}

fn is_windows_reserved_device_name(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

const MAX_EXPORT_SLUG_LEN: usize = 96;

pub fn safe_export_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = true;

    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= MAX_EXPORT_SLUG_LEN {
            break;
        }
    }

    let trimmed = slug.trim_matches('-').to_string();
    let base = if trimmed.is_empty() {
        "storia".to_string()
    } else {
        trimmed
    };

    if is_windows_reserved_device_name(&base) {
        format!("storia-{base}")
    } else {
        base
    }
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Converte `*corsivo*` in `<em>corsivo</em>` su testo già HTML-escaped.
pub fn format_escaped_narrative_em(escaped_text: &str) -> String {
    let mut out = String::with_capacity(escaped_text.len());
    let mut rest = escaped_text;

    while let Some(start) = rest.find('*') {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 1..];
        if let Some(end) = after_open.find('*') {
            if end > 0 {
                out.push_str("<em>");
                out.push_str(&after_open[..end]);
                out.push_str("</em>");
                rest = &after_open[end + 1..];
                continue;
            }
        }
        // Nessun asterisco di chiusura valido o coppia vuota `**`
        out.push('*');
        rest = after_open;
    }

    out.push_str(rest);
    out
}

pub fn render_story_json(
    story: &Story,
    participants: &ExportParticipants,
) -> Result<String, String> {
    let payload = StoryJsonExportV1 {
        schema: CHAT_EXPORT_SCHEMA_V1.to_string(),
        exported_at: utc_now_iso(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        story: story.clone(),
        participants: participants.clone(),
    };
    serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Errore serializzazione JSON storia: {e}"))
}

pub fn render_story_export(story: &Story, fmt: ExportFormat) -> (String, String, String) {
    render_story_export_with_participants(story, fmt, None)
}

pub fn render_story_export_with_participants(
    story: &Story,
    fmt: ExportFormat,
    participants: Option<&ExportParticipants>,
) -> (String, String, String) {
    let title = if story.title.trim().is_empty() {
        "Storia"
    } else {
        story.title.as_str()
    };
    let s_label = style_label(&story.settings.literary_style);
    let explicit_on = story.settings.explicit_mode;
    let slug = safe_export_slug(title);
    let filename = format!("{slug}.{}", fmt.ext());

    match fmt {
        ExportFormat::Json => {
            let owned_default = ExportParticipants::default();
            let parts = participants.unwrap_or(&owned_default);
            let json_content = render_story_json(story, parts).unwrap_or_else(|_| "{}".to_string());
            (filename, fmt.media_type().to_string(), json_content)
        }
        ExportFormat::Txt => {
            let mut lines = vec![
                title.to_uppercase(),
                format!(
                    "Stile: {s_label} | Esplicito: {}",
                    if explicit_on { "ON" } else { "OFF" }
                ),
                "=".repeat(60),
                String::new(),
            ];
            for msg in &story.messages {
                let text = msg
                    .variants
                    .get(msg.active_variant)
                    .or_else(|| msg.variants.first())
                    .map(String::as_str)
                    .unwrap_or("");
                let speaker = if msg.speaker_name.is_empty() {
                    "Personaggio"
                } else {
                    msg.speaker_name.as_str()
                };
                lines.push(format!("[{speaker} — {}]", msg.timestamp));
                lines.push(text.to_string());
                lines.push(String::new());
            }
            (filename, fmt.media_type().to_string(), lines.join("\n"))
        }
        ExportFormat::Html => {
            let mut blocks = String::new();
            for msg in &story.messages {
                let raw_text = msg
                    .variants
                    .get(msg.active_variant)
                    .or_else(|| msg.variants.first())
                    .map(String::as_str)
                    .unwrap_or("");
                let safe_text = format_escaped_narrative_em(&escape_html(raw_text));
                let safe_speaker = escape_html(&msg.speaker_name);
                blocks.push_str(&format!(
                    "<article class=\"turn\"><h3>{safe_speaker}</h3><p>{safe_text}</p></article>"
                ));
            }
            let explicit_label = if explicit_on { "Attiva" } else { "Disattiva" };
            let escaped_title = escape_html(title);
            let escaped_style = escape_html(s_label);
            let doc = format!(
                "<!DOCTYPE html>\n\
<html lang=\"it\">\n\
<head>\n\
<meta charset=\"utf-8\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline';\">\n\
<title>{escaped_title} — AI Chara-Play</title>\n\
<style>\n\
  body {{ font-family: Georgia, serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #222; line-height: 1.75; }}\n\
  h1 {{ border-bottom: 1px solid #ccc; padding-bottom: 10px; }}\n\
  .meta {{ color: #666; font-family: sans-serif; font-size: 13px; margin-bottom: 28px; }}\n\
  .turn {{ margin-bottom: 22px; }}\n\
  .turn h3 {{ font-family: sans-serif; font-size: 14px; margin: 0 0 6px; color: #6e4e1f; }}\n\
  .turn p {{ margin: 0; white-space: pre-wrap; }}\n\
  em {{ color: #555; }}\n\
</style>\n\
</head>\n\
<body>\n\
  <h1>{escaped_title}</h1>\n\
  <div class=\"meta\">Stile letterario: {escaped_style} · Modalità Esplicita: {explicit_label} · Esportato da AI Chara-Play</div>\n\
  {blocks}\n\
</body>\n\
</html>"
            );
            (filename, fmt.media_type().to_string(), doc)
        }
        ExportFormat::Md => {
            let mut md = vec![
                format!("# {title}"),
                String::new(),
                format!("> **Stile letterario:** {s_label}  "),
                format!(
                    "> **Modalità Esplicita:** {}",
                    if explicit_on { "ON" } else { "OFF" }
                ),
                String::new(),
                "---".to_string(),
                String::new(),
            ];
            for msg in &story.messages {
                let text = msg
                    .variants
                    .get(msg.active_variant)
                    .or_else(|| msg.variants.first())
                    .map(String::as_str)
                    .unwrap_or("");
                let speaker = if msg.speaker_name.is_empty() {
                    "Personaggio"
                } else {
                    msg.speaker_name.as_str()
                };
                md.push(format!("### {speaker}"));
                md.push(String::new());
                md.push(text.to_string());
                md.push(String::new());
            }
            (filename, fmt.media_type().to_string(), md.join("\n"))
        }
    }
}

pub fn export_story_to_disk(
    portable: &PortablePaths,
    story: &Story,
    fmt: ExportFormat,
) -> Result<ExportResult, String> {
    export_story_to_disk_with_participants(portable, story, fmt, None)
}

pub fn export_story_to_disk_with_participants(
    portable: &PortablePaths,
    story: &Story,
    fmt: ExportFormat,
    participants: Option<&ExportParticipants>,
) -> Result<ExportResult, String> {
    let canonical_exports = portable.validated_canonical_folder(PortableFolderKind::Exports)?;
    let (filename, media_type, content) =
        render_story_export_with_participants(story, fmt, participants);

    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err("Nome file esportazione non sicuro.".to_string());
    }

    let target_path = canonical_exports.join(&filename);
    if let Ok(meta) = fs::symlink_metadata(&target_path) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(
                "Destinazione esportazione non sicura (symlink o percorso non valido).".to_string(),
            );
        }
    }

    fs::write(&target_path, content.as_bytes())
        .map_err(|e| format!("Impossibile salvare il file esportato in data/exports/: {e}"))?;

    let canonical_target = fs::canonicalize(&target_path)
        .map_err(|e| format!("Impossibile verificare il file esportato: {e}"))?;
    if !canonical_target.starts_with(&canonical_exports) {
        return Err("Percorso file esportazione fuori dal perimetro consentito.".to_string());
    }

    Ok(ExportResult {
        filename,
        media_type,
        content,
        saved_path: path_to_display_string(&canonical_target),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Message, StoryMemory, StorySettings};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_story(title: &str) -> Story {
        Story {
            id: "story_test".to_string(),
            title: title.to_string(),
            updated_at: "2026-12-09T00:00:00Z".to_string(),
            scenario_id: None,
            user_persona_id: "p1".to_string(),
            active_character_ids: vec!["c1".to_string()],
            settings: StorySettings {
                explicit_mode: true,
                literary_style: "gotico".to_string(),
                ..Default::default()
            },
            memory: StoryMemory::default(),
            lorebook: vec![],
            messages: vec![Message {
                id: "m1".to_string(),
                role: "assistant".to_string(),
                speaker_id: "c1".to_string(),
                speaker_name: "Elena <script>alert(1)</script>".to_string(),
                avatar_initials: "EV".to_string(),
                avatar_accent: "#D4A359".to_string(),
                active_variant: 99, // fuori range -> fallback sicuro alla prima variante
                variants: vec![
                    "*Sorride* <img src=x onerror=alert(1)> & \"ciao\" 'test' javascript:alert(1)"
                        .to_string(),
                ],
                timestamp: "12:00".to_string(),
                interrupted: false,
                event_title: String::new(),
            }],
            message_count: 0,
        }
    }

    #[test]
    fn html_export_escapes_xss_before_em_conversion_and_handles_oob_variant() {
        let story = sample_story("Notte <script>alert(1)</script>");
        let (filename, media, content) = render_story_export(&story, ExportFormat::Html);

        assert_eq!(filename, "notte-script-alert-1-script.html");
        assert_eq!(media, "text/html; charset=utf-8");
        assert!(!content.contains("<script>"));
        assert!(!content.contains("<img"));
        assert!(content.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(content.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(content.contains("<em>Sorride</em>"));
        assert!(content.contains("&amp; &quot;ciao&quot; &#x27;test&#x27;"));
    }

    #[test]
    fn markdown_and_txt_exports_match_v1_layout() {
        let story = sample_story("Notte sul Rio");
        let (md_name, md_mime, md_text) = render_story_export(&story, ExportFormat::Md);
        assert_eq!(md_name, "notte-sul-rio.md");
        assert_eq!(md_mime, "text/markdown; charset=utf-8");
        assert!(md_text.starts_with("# Notte sul Rio"));
        assert!(md_text.contains("> **Stile letterario:** Gotico  "));
        assert!(md_text.contains("> **Modalità Esplicita:** ON"));

        let (txt_name, txt_mime, txt_text) = render_story_export(&story, ExportFormat::Txt);
        assert_eq!(txt_name, "notte-sul-rio.txt");
        assert_eq!(txt_mime, "text/plain; charset=utf-8");
        assert!(txt_text.starts_with("NOTTE SUL RIO\nStile: Gotico | Esplicito: ON"));
        assert!(txt_text.contains("[Elena <script>alert(1)</script> — 12:00]"));
    }

    #[test]
    fn neutralizes_windows_reserved_dos_device_names_and_writes_to_exports() {
        for reserved in ["CON", "con", "NUL", "PRN", "AUX", "COM1", "lpt9"] {
            let slug = safe_export_slug(reserved);
            assert!(
                slug.starts_with("storia-"),
                "nome riservato {reserved} non neutralizzato: {slug}"
            );
        }

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ai_chara_play_exp_{nanos}"));
        let paths = PortablePaths::from_root(root.clone());
        let story = sample_story("CON");

        let res = export_story_to_disk(&paths, &story, ExportFormat::Md).expect("export");
        assert_eq!(res.filename, "storia-con.md");
        assert!(PathBuf::from(&res.saved_path).is_file());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn json_export_includes_schema_story_and_participants() {
        assert_eq!(ExportFormat::parse("json").unwrap(), ExportFormat::Json);
        let err = ExportFormat::parse("docx").unwrap_err();
        assert!(err.contains("'json'"));

        let story = sample_story("Notte Lossless");
        let personas = vec![Persona {
            id: "p1".to_string(),
            name: "Matteo Ferri".to_string(),
            role_summary: "Restauratore a Venezia".to_string(),
            appearance: String::new(),
            notes: String::new(),
            avatar_initials: "MF".to_string(),
            avatar_accent: "#8E8578".to_string(),
            is_default: true,
        }];
        let characters = vec![Character {
            id: "c1".to_string(),
            name: "Elena Visconti".to_string(),
            subtitle: "Antiquaria riservata".to_string(),
            avatar_initials: "EV".to_string(),
            avatar_accent: "#D4A359".to_string(),
            appearance: String::new(),
            personality: String::new(),
            speech_style: String::new(),
            boundaries: String::new(),
            opening_message: String::new(),
            tags: vec![],
        }];
        let participants = build_export_participants(&story, &personas, &characters);

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ai_chara_play_exp_json_{nanos}"));
        let paths = PortablePaths::from_root(root.clone());

        let res = export_story_to_disk_with_participants(
            &paths,
            &story,
            ExportFormat::Json,
            Some(&participants),
        )
        .expect("json export");

        assert_eq!(res.filename, "notte-lossless.json");
        assert_eq!(res.media_type, "application/json; charset=utf-8");
        assert!(PathBuf::from(&res.saved_path).is_file());

        let parsed: StoryJsonExportV1 =
            serde_json::from_str(&res.content).expect("valid StoryJsonExportV1");
        assert_eq!(parsed.schema, CHAT_EXPORT_SCHEMA_V1);
        assert_eq!(parsed.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(parsed.story.title, "Notte Lossless");
        assert_eq!(
            parsed
                .participants
                .user_persona
                .as_ref()
                .map(|p| p.bio.as_str()),
            Some("Restauratore a Venezia")
        );
        assert_eq!(parsed.participants.characters.len(), 1);
        assert_eq!(
            parsed.participants.characters[0].tagline,
            "Antiquaria riservata"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
