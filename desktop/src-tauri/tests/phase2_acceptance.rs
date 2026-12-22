use ai_chara_play_lib::db::{
    CharacterInput, DatabaseManager, LorebookInput, MemoryUpdateInput, PersonaInput, ScenarioInput,
    SendMessageInput, StoryCreateInput, StorySettingsPatch, UiPreferencesPatch,
};
use ai_chara_play_lib::exporters::{export_story_to_disk, ExportFormat};
use ai_chara_play_lib::portable::{PortablePaths, LEGACY_DB_HISTORICAL, LEGACY_DB_PRIMARY};
use ai_chara_play_lib::simulator::{
    regenerate_simulated_variant, send_simulated_message, start_simulated_story_with_ai,
};
use rusqlite::Connection;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempWorkspace {
    root: PathBuf,
    paths: PortablePaths,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("orologio di sistema valido")
            .as_nanos();
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ai_chara_play_p2_accept_{label}_{}_{}_{}",
            std::process::id(),
            nanos,
            seq
        ));
        let paths = PortablePaths::from_root(root.clone());
        Self { root, paths }
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn count_files_in_dir(dir: &Path) -> usize {
    fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .count()
}

#[test]
fn acceptance_clean_folder_fresh_seed_and_idempotent_second_open() {
    let ws = TempWorkspace::new("fresh_seed");

    let (db1, rep1) = DatabaseManager::open_and_migrate(&ws.paths).expect("first open fresh_seed");
    assert_eq!(rep1.status, "fresh_seed");
    assert_eq!(rep1.source_db, None);
    assert_eq!(rep1.backup_path, None);
    assert_eq!(rep1.migrated_at, None);

    // Exact V1 seed counts
    assert_eq!(rep1.counts.personas, 2);
    assert_eq!(rep1.counts.characters, 3);
    assert_eq!(rep1.counts.scenarios, 2);
    assert_eq!(rep1.counts.stories, 2);
    assert_eq!(rep1.counts.messages, 4);
    assert_eq!(rep1.counts.lorebook_entries, 3);

    // Portable directories & DB file created
    assert!(ws.paths.db_path.is_file());
    assert!(ws.paths.data_dir.is_dir());
    assert!(ws.paths.backups_dir.is_dir());
    assert!(ws.paths.exports_dir.is_dir());
    assert!(ws.paths.webview_data_dir.is_dir());
    assert!(ws.paths.models_dir.is_dir());
    assert!(ws.paths.runtime_dir.is_dir());
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 0);

    // Verify user_version == 2
    let uv: i64 = db1
        .with_conn(|c| {
            c.query_row("PRAGMA user_version;", [], |r| r.get(0))
                .map_err(|e| e.to_string())
        })
        .expect("user_version");
    assert_eq!(uv, 2);

    // Verify initial demo records match V1
    let personas = db1.list_personas().expect("personas");
    assert_eq!(personas.len(), 2);
    assert_eq!(personas[0].id, "persona_viaggiatore");
    assert_eq!(personas[0].name, "Matteo Ferri");
    assert!(personas[0].is_default);
    assert_eq!(personas[1].id, "persona_giornalista");
    assert_eq!(personas[1].name, "Giulia Visconti");
    assert!(!personas[1].is_default);

    let characters = db1.list_characters().expect("characters");
    assert_eq!(characters.len(), 3);
    let char_ids: Vec<&str> = characters.iter().map(|c| c.id.as_str()).collect();
    assert!(char_ids.contains(&"char_elena"));
    assert!(char_ids.contains(&"char_lorenzo"));
    assert!(char_ids.contains(&"char_clara"));

    let scenarios = db1.list_scenarios().expect("scenarios");
    assert_eq!(scenarios.len(), 2);
    let scen_ids: Vec<&str> = scenarios.iter().map(|s| s.id.as_str()).collect();
    assert!(scen_ids.contains(&"scen_palazzo_venezia"));
    assert!(scen_ids.contains(&"scen_teatro_chiuso"));

    let venezia = db1.get_story("story_venezia_01").expect("venezia");
    assert_eq!(venezia.title, "Notte sul Rio dei Mendicanti");
    assert_eq!(venezia.messages.len(), 3);
    assert_eq!(venezia.messages[2].variants.len(), 2);
    assert_eq!(venezia.lorebook.len(), 2);

    let teatro = db1.get_story("story_teatro_02").expect("teatro");
    assert_eq!(teatro.title, "Sipario chiuso dopo mezzanotte");
    assert_eq!(teatro.messages.len(), 1);
    assert_eq!(teatro.lorebook.len(), 1);

    let prefs = db1.get_preferences().expect("prefs");
    assert_eq!(prefs.theme, "dark");
    assert_eq!(prefs.font_family, "serif");
    assert_eq!(prefs.font_size_px, 17);
    assert!((prefs.line_height - 1.75).abs() < f64::EPSILON);
    assert!(db1.get_director_enabled().expect("director_enabled"));

    drop(db1);

    // Second open -> idempotent ready_v2, zero backups created
    let (db2, rep2) = DatabaseManager::open_and_migrate(&ws.paths).expect("second open ready_v2");
    assert_eq!(rep2.status, "ready_v2");
    assert_eq!(rep2.source_db, None);
    assert_eq!(rep2.backup_path, None);
    assert_eq!(rep2.counts, rep1.counts);
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 0);
    drop(db2);
}

#[test]
fn acceptance_migrates_full_v1_ai_chara_play_db_with_zero_data_loss() {
    let ws = TempWorkspace::new("v1_full_mig");
    ws.paths.ensure_directories().expect("dirs");

    // Build a realistic V1 ai_chara_play.db using exact V1 Python schema (user_version = 0)
    {
        let v1 = Connection::open(&ws.paths.db_path).expect("open v1 db");
        v1.execute_batch(
            r#"
            PRAGMA user_version = 0;
            CREATE TABLE preferences (key TEXT PRIMARY KEY, value_json TEXT NOT NULL);
            CREATE TABLE personas (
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
            CREATE TABLE characters (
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
            CREATE TABLE scenarios (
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
            CREATE TABLE stories (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                scenario_id TEXT,
                user_persona_id TEXT NOT NULL,
                active_character_ids_json TEXT NOT NULL DEFAULT '[]',
                settings_json TEXT NOT NULL,
                memory_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE messages (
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
            CREATE TABLE lorebook_entries (
                id TEXT PRIMARY KEY,
                story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                keywords_json TEXT NOT NULL DEFAULT '[]',
                content TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 1,
                always_active INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE installed_models (
                id TEXT PRIMARY KEY,
                role TEXT NOT NULL,
                name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                mem_estimated_mb INTEGER NOT NULL DEFAULT 0,
                source TEXT NOT NULL DEFAULT 'local',
                is_active INTEGER NOT NULL DEFAULT 0,
                added_at TEXT NOT NULL
            );
            "#,
        )
        .expect("create v1 schema");

        v1.execute(
            "INSERT INTO preferences(key, value_json) VALUES (?1, ?2)",
            [
                "ui_preferences",
                &json!({"theme": "light", "font_family": "sans", "font_size_px": 19, "line_height": 1.9}).to_string(),
            ],
        )
        .unwrap();
        v1.execute(
            "INSERT INTO preferences(key, value_json) VALUES ('director_enabled', 'false')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO personas VALUES ('p_v1_a', 'Dante Alighieri', 'Viandante', 'Mantello rosso', 'Note personali', 'DA', '#8E8578', 1, '2026-06-01T10:00:00Z')",
            [],
        )
        .unwrap();
        v1.execute(
            "INSERT INTO personas VALUES ('p_v1_b', 'Beatrice Portinari', 'Guida', 'Velo bianco', 'Seconda persona', 'BP', '#A88B6E', 0, '2026-06-01T10:01:00Z')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO characters VALUES ('c_v1_virgilio', 'Virgilio', 'Poeta guida', 'VI', '#7EA6B8', 'Toga antica', 'Saggio e fermo', 'Aulico', 'Coerenza classica', 'Nel mezzo del cammin...', '[\"Classico\",\"Guida\"]', '2026-06-01T10:02:00Z')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO scenarios VALUES ('sc_v1_selva', 'La Selva Oscura', 'Bosco notturno', 'Nebbia fitta', 'Un sentiero smarrito.', 'classico', 0, '[\"c_v1_virgilio\"]', '2026-06-01T10:03:00Z')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO stories VALUES ('st_v1_1', 'Canto Primo', 'sc_v1_selva', 'p_v1_a', '[\"c_v1_virgilio\"]', '{\"explicit_mode\":true,\"literary_style\":\"noir\",\"pov\":\"first_person\",\"response_length\":\"long\",\"creativity\":\"vivid\",\"director_enabled\":false}', '{\"summary\":\"Smarrito nella selva.\",\"director_notes\":\"Tono solenne.\",\"locked_by_user\":true,\"updated_at\":\"2026-06-01T10:04:00Z\"}', '2026-06-01T10:05:00Z')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO messages VALUES ('m_v1_1', 'st_v1_1', 0, 'user', 'p_v1_a', 'Dante Alighieri', 'DA', '#8E8578', 0, '[\"Dove ci troviamo?\"]', '21:10')",
            [],
        )
        .unwrap();
        v1.execute(
            "INSERT INTO messages VALUES ('m_v1_2', 'st_v1_1', 1, 'assistant', 'c_v1_virgilio', 'Virgilio', 'VI', '#7EA6B8', 1, '[\"Prima variante.\",\"Seconda variante scelta.\",\"Terza variante.\"]', '21:11')",
            [],
        )
        .unwrap();

        v1.execute(
            "INSERT INTO lorebook_entries VALUES ('l_v1_1', 'st_v1_1', 'Colle Illuminato', '[\"colle\",\"luce\"]', 'Il colle oltre la valle.', 1, 1)",
            [],
        )
        .unwrap();
    }

    let (db, rep) = DatabaseManager::open_and_migrate(&ws.paths).expect("migrate v1 full");
    assert_eq!(rep.status, "migrated_v1");
    assert_eq!(rep.source_db.as_deref(), Some(LEGACY_DB_PRIMARY));
    let backup_path = PathBuf::from(rep.backup_path.as_deref().expect("backup path"));
    assert!(backup_path.is_file());
    assert!(backup_path.starts_with(&ws.paths.backups_dir));
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 1);

    assert_eq!(rep.counts.personas, 2);
    assert_eq!(rep.counts.characters, 1);
    assert_eq!(rep.counts.scenarios, 1);
    assert_eq!(rep.counts.stories, 1);
    assert_eq!(rep.counts.messages, 2);
    assert_eq!(rep.counts.lorebook_entries, 1);

    // Preferences preserved
    let prefs = db.get_preferences().expect("prefs");
    assert_eq!(prefs.theme, "light");
    assert_eq!(prefs.font_family, "sans");
    assert_eq!(prefs.font_size_px, 19);
    assert!((prefs.line_height - 1.9).abs() < f64::EPSILON);
    assert!(!db.get_director_enabled().expect("director_enabled false"));

    // Story + multi-variant message + memory + lorebook preserved
    let story = db.get_story("st_v1_1").expect("story");
    assert_eq!(story.title, "Canto Primo");
    assert_eq!(story.scenario_id.as_deref(), Some("sc_v1_selva"));
    assert_eq!(story.user_persona_id, "p_v1_a");
    assert_eq!(story.active_character_ids, vec!["c_v1_virgilio"]);
    assert!(story.settings.explicit_mode);
    assert_eq!(story.settings.literary_style, "noir");
    assert_eq!(story.settings.pov, "first_person");
    assert_eq!(story.settings.response_length, "long");
    assert_eq!(story.settings.creativity, "vivid");
    // Il Regista spento per singola storia non esiste più: torna sempre acceso.
    assert!(story.settings.director_enabled);
    assert_eq!(story.memory.summary, "Smarrito nella selva.");
    assert_eq!(story.memory.director_notes, "Tono solenne.");
    assert!(story.memory.locked_by_user);

    assert_eq!(story.messages.len(), 2);
    assert_eq!(story.messages[0].role, "user");
    assert_eq!(story.messages[0].variants, vec!["Dove ci troviamo?"]);
    assert_eq!(story.messages[1].role, "assistant");
    assert_eq!(story.messages[1].active_variant, 1);
    assert_eq!(
        story.messages[1].variants,
        vec![
            "Prima variante.",
            "Seconda variante scelta.",
            "Terza variante."
        ]
    );

    assert_eq!(story.lorebook.len(), 1);
    assert_eq!(story.lorebook[0].title, "Colle Illuminato");
    assert_eq!(story.lorebook[0].keywords, vec!["colle", "luce"]);
    assert!(story.lorebook[0].enabled);
    assert!(story.lorebook[0].always_active);

    drop(db);

    // Reopen -> idempotent ready_v2, still only 1 backup
    let (_db2, rep2) = DatabaseManager::open_and_migrate(&ws.paths).expect("reopen after v1");
    assert_eq!(rep2.status, "ready_v2");
    assert_eq!(rep2.backup_path, None);
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 1);
}

#[test]
fn acceptance_migrates_partial_schema_v1_db_missing_columns() {
    let ws = TempWorkspace::new("v1_partial");
    ws.paths.ensure_directories().expect("dirs");

    // Partial schema missing columns & installed_models table
    {
        let v1 = Connection::open(&ws.paths.db_path).expect("open partial v1");
        v1.execute_batch(
            "
            PRAGMA user_version = 0;
            CREATE TABLE preferences (key TEXT PRIMARY KEY, value_json TEXT NOT NULL);
            CREATE TABLE personas (id TEXT PRIMARY KEY, name TEXT);
            CREATE TABLE characters (id TEXT PRIMARY KEY, name TEXT);
            CREATE TABLE scenarios (id TEXT PRIMARY KEY, title TEXT);
            CREATE TABLE stories (id TEXT PRIMARY KEY, title TEXT, user_persona_id TEXT, settings_json TEXT, memory_json TEXT);
            CREATE TABLE messages (id TEXT PRIMARY KEY, story_id TEXT, variants_json TEXT);
            CREATE TABLE lorebook_entries (id TEXT PRIMARY KEY, story_id TEXT, title TEXT);

            INSERT INTO personas(id, name) VALUES ('p1', 'Marco');
            INSERT INTO characters(id, name) VALUES ('c1', 'Selene');
            INSERT INTO scenarios(id, title) VALUES ('s1', 'Osservatorio');
            INSERT INTO stories(id, title, user_persona_id, settings_json, memory_json)
                VALUES ('st1', 'Stelle Fredde', 'p1', '{\"literary_style\":\"fantasy\"}', '{}');
            INSERT INTO messages(id, story_id, variants_json) VALUES ('m1', 'st1', '[\"Benvenuto.\"]');
            INSERT INTO lorebook_entries(id, story_id, title) VALUES ('l1', 'st1', 'Telescopio');
            ",
        )
        .expect("populate partial v1");
    }

    let (db, rep) = DatabaseManager::open_and_migrate(&ws.paths).expect("migrate partial v1");
    assert_eq!(rep.status, "migrated_v1");
    assert_eq!(rep.counts.personas, 1);
    assert_eq!(rep.counts.characters, 1);
    assert_eq!(rep.counts.scenarios, 1);
    assert_eq!(rep.counts.stories, 1);
    assert_eq!(rep.counts.messages, 1);
    assert_eq!(rep.counts.lorebook_entries, 1);

    let personas = db.list_personas().expect("personas");
    assert!(personas[0].is_default);
    assert_eq!(personas[0].avatar_initials, "MA");

    let story = db.get_story("st1").expect("story");
    assert_eq!(story.settings.literary_style, "fantasy_epico");
    assert_eq!(story.messages[0].variants, vec!["Benvenuto."]);
    assert_eq!(story.lorebook[0].title, "Telescopio");
}

#[test]
fn acceptance_migrates_project_master_db_with_zero_byte_primary_and_preserves_original() {
    let ws = TempWorkspace::new("proj_master");
    ws.paths.ensure_directories().expect("dirs");

    // 0-byte ai_chara_play.db placeholder
    fs::write(&ws.paths.db_path, b"").expect("write 0-byte placeholder");

    let hist_path = ws.paths.data_dir.join(LEGACY_DB_HISTORICAL);
    {
        let v1 = Connection::open(&hist_path).expect("open project_master.db");
        v1.execute_batch(
            "
            PRAGMA user_version = 0;
            CREATE TABLE preferences (key TEXT PRIMARY KEY, value_json TEXT NOT NULL);
            CREATE TABLE personas (id TEXT PRIMARY KEY, name TEXT NOT NULL, role_summary TEXT NOT NULL DEFAULT '', appearance TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', avatar_initials TEXT NOT NULL DEFAULT 'TU', avatar_accent TEXT NOT NULL DEFAULT '#8E8578', is_default INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL);
            CREATE TABLE characters (id TEXT PRIMARY KEY, name TEXT NOT NULL, subtitle TEXT NOT NULL DEFAULT '', avatar_initials TEXT NOT NULL DEFAULT 'AI', avatar_accent TEXT NOT NULL DEFAULT '#D4A359', appearance TEXT NOT NULL DEFAULT '', personality TEXT NOT NULL DEFAULT '', speech_style TEXT NOT NULL DEFAULT '', boundaries TEXT NOT NULL DEFAULT '', opening_message TEXT NOT NULL DEFAULT '', tags_json TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL);
            CREATE TABLE scenarios (id TEXT PRIMARY KEY, title TEXT NOT NULL, setting TEXT NOT NULL DEFAULT '', atmosphere TEXT NOT NULL DEFAULT '', opening_premise TEXT NOT NULL DEFAULT '', default_style TEXT NOT NULL DEFAULT 'gotico', default_explicit INTEGER NOT NULL DEFAULT 0, recommended_character_ids_json TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL);
            CREATE TABLE stories (id TEXT PRIMARY KEY, title TEXT NOT NULL, scenario_id TEXT, user_persona_id TEXT NOT NULL, active_character_ids_json TEXT NOT NULL DEFAULT '[]', settings_json TEXT NOT NULL, memory_json TEXT NOT NULL, updated_at TEXT NOT NULL);
            CREATE TABLE messages (id TEXT PRIMARY KEY, story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE, position INTEGER NOT NULL, role TEXT NOT NULL, speaker_id TEXT NOT NULL, speaker_name TEXT NOT NULL, avatar_initials TEXT NOT NULL, avatar_accent TEXT NOT NULL, active_variant INTEGER NOT NULL DEFAULT 0, variants_json TEXT NOT NULL, timestamp_label TEXT NOT NULL);
            CREATE TABLE lorebook_entries (id TEXT PRIMARY KEY, story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE, title TEXT NOT NULL, keywords_json TEXT NOT NULL DEFAULT '[]', content TEXT NOT NULL DEFAULT '', enabled INTEGER NOT NULL DEFAULT 1, always_active INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE installed_models (id TEXT PRIMARY KEY, role TEXT NOT NULL, name TEXT NOT NULL, file_path TEXT NOT NULL, size_bytes INTEGER NOT NULL DEFAULT 0, mem_estimated_mb INTEGER NOT NULL DEFAULT 0, source TEXT NOT NULL DEFAULT 'local', is_active INTEGER NOT NULL DEFAULT 0, added_at TEXT NOT NULL);

            INSERT INTO personas VALUES ('p_pm', 'Ettore', 'Investigatore', '', '', 'ET', '#8E8578', 1, '2026-05-01T12:00:00Z');
            INSERT INTO characters VALUES ('c_pm', 'Nadia', 'Informatica', 'NA', '#7BB392', '', '', '', '', 'Ciao Ettore.', '[\"Noir\"]', '2026-05-01T12:01:00Z');
            INSERT INTO stories VALUES ('st_pm', 'Archivio Segreto', NULL, 'p_pm', '[\"c_pm\"]', '{\"literary_style\":\"noir\"}', '{\"summary\":\"Indagine aperta.\"}', '2026-05-01T12:02:00Z');
            INSERT INTO messages VALUES ('m_pm_1', 'st_pm', 0, 'assistant', 'c_pm', 'Nadia', 'NA', '#7BB392', 0, '[\"Ciao Ettore.\"]', '22:00');
            INSERT INTO lorebook_entries VALUES ('l_pm_1', 'st_pm', 'Chiave USB', '[\"usb\",\"chiave\"]', 'Contiene i log.', 1, 0);
            ",
        )
        .expect("populate project_master.db");
    }

    let original_bytes = fs::read(&hist_path).expect("read original project_master.db");
    let (db, rep) = DatabaseManager::open_and_migrate(&ws.paths).expect("migrate project_master");
    assert_eq!(rep.status, "migrated_v1");
    assert_eq!(rep.source_db.as_deref(), Some(LEGACY_DB_HISTORICAL));
    assert!(rep.backup_path.is_some());
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 1);
    assert!(ws.paths.db_path.is_file());
    assert!(fs::metadata(&ws.paths.db_path).unwrap().len() > 0);

    // Original project_master.db untouched byte-for-byte
    assert_eq!(fs::read(&hist_path).unwrap(), original_bytes);

    let uv: i64 = db
        .with_conn(|c| {
            c.query_row("PRAGMA user_version;", [], |r| r.get(0))
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(uv, 2);

    let st = db.get_story("st_pm").expect("story from project_master");
    assert_eq!(st.title, "Archivio Segreto");
    assert_eq!(st.messages.len(), 1);
    assert_eq!(st.lorebook.len(), 1);
    drop(db);

    // Second open -> ready_v2, still 1 backup
    let (_db2, rep2) = DatabaseManager::open_and_migrate(&ws.paths).expect("reopen");
    assert_eq!(rep2.status, "ready_v2");
    assert_eq!(rep2.backup_path, None);
    assert_eq!(count_files_in_dir(&ws.paths.backups_dir), 1);
}

#[test]
fn acceptance_full_persistence_roundtrip_across_reopen() {
    let ws = TempWorkspace::new("roundtrip");
    let (db, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("init");

    // 1. Preferences & director_enabled
    let prefs = db
        .update_preferences(UiPreferencesPatch {
            theme: Some("light".to_string()),
            font_family: Some("sans".to_string()),
            font_size_px: Some(20),
            line_height: Some(2.1),
            left_collapsed: Some(true),
            right_collapsed: Some(true),
            active_story_id: Some(Some("story_teatro_02".to_string())),
        })
        .expect("update_preferences");
    assert_eq!(prefs.theme, "light");
    assert_eq!(prefs.font_size_px, 20);
    assert!(!db.set_director_enabled(false).expect("set_director_enabled false"));
    assert!(db.set_director_enabled(true).expect("set_director_enabled true"));

    // 2. Personas CRUD + last-persona delete guard
    let p_new = db
        .create_persona(PersonaInput {
            name: "Elena Rinaldi".to_string(),
            role_summary: "Storica dell'arte".to_string(),
            appearance: "Giacca blu".to_string(),
            notes: "Note persona".to_string(),
            avatar_accent: Some("#123456".to_string()),
            is_default: true,
        })
        .expect("create_persona");
    assert_eq!(p_new.avatar_initials, "ER");
    assert!(p_new.is_default);

    let p_upd = db
        .update_persona(
            &p_new.id,
            PersonaInput {
                name: "Elena Rinaldi-Conti".to_string(),
                role_summary: "Curatrice".to_string(),
                appearance: "Giacca grigia".to_string(),
                notes: "Aggiornato".to_string(),
                avatar_accent: None,
                is_default: true,
            },
        )
        .expect("update_persona");
    assert_eq!(p_upd.name, "Elena Rinaldi-Conti");

    db.set_default_persona("persona_viaggiatore")
        .expect("set_default_persona");
    db.delete_persona("persona_giornalista")
        .expect("delete giornalista");
    db.delete_persona(&p_new.id).expect("delete p_new");
    let last_persona_err = db
        .delete_persona("persona_viaggiatore")
        .expect_err("must block deleting last persona");
    assert!(last_persona_err.contains("almeno un personaggio utente"));

    // 3. Characters CRUD + cleanup on scenario/story
    let c1 = db
        .create_character(CharacterInput {
            name: "Aurelio Vance".to_string(),
            subtitle: "Orologiaio".to_string(),
            avatar_accent: Some("#654321".to_string()),
            appearance: "Monocolo".to_string(),
            personality: "Meticoloso".to_string(),
            speech_style: "Preciso".to_string(),
            boundaries: "Nessuno".to_string(),
            opening_message: "*Controlla l'orologio da taschino.* «Sei puntuale.»".to_string(),
            tags: vec!["Steampunk".to_string(), "Mistero".to_string()],
        })
        .expect("create_character c1");
    let c1_upd = db
        .update_character(
            &c1.id,
            CharacterInput {
                name: "Aurelio Vance".to_string(),
                subtitle: "Maestro orologiaio".to_string(),
                avatar_accent: None,
                appearance: "Monocolo d'ottone".to_string(),
                personality: "Meticoloso".to_string(),
                speech_style: "Preciso".to_string(),
                boundaries: "Nessuno".to_string(),
                opening_message: "*Controlla l'orologio da taschino.* «Sei puntuale.»".to_string(),
                tags: vec!["Steampunk".to_string()],
            },
        )
        .expect("update_character");
    assert_eq!(c1_upd.subtitle, "Maestro orologiaio");

    let c2 = db
        .create_character(CharacterInput {
            name: "Bianca Sforza".to_string(),
            subtitle: "Alchimista".to_string(),
            avatar_accent: None,
            appearance: "".to_string(),
            personality: "".to_string(),
            speech_style: "".to_string(),
            boundaries: "".to_string(),
            opening_message: "«Entra pure.»".to_string(),
            tags: vec![],
        })
        .expect("create_character c2");

    // 4. Scenarios CRUD + scenario_id = NULL on delete
    let sc = db
        .create_scenario(ScenarioInput {
            title: "Torre dell'Orologio".to_string(),
            setting: "Campanile antico".to_string(),
            atmosphere: "Ingranaggi e pioggia".to_string(),
            opening_premise: "L'orologio si è fermato a mezzanotte.".to_string(),
            default_style: "noir".to_string(),
            default_explicit: false,
            recommended_character_ids: vec![c1.id.clone(), c2.id.clone()],
        })
        .expect("create_scenario");
    let sc_upd = db
        .update_scenario(
            &sc.id,
            ScenarioInput {
                title: "Torre dell'Orologio Restauro".to_string(),
                setting: sc.setting.clone(),
                atmosphere: sc.atmosphere.clone(),
                opening_premise: sc.opening_premise.clone(),
                default_style: "gotico".to_string(),
                default_explicit: true,
                recommended_character_ids: vec![c1.id.clone(), c2.id.clone()],
            },
        )
        .expect("update_scenario");
    assert_eq!(sc_upd.title, "Torre dell'Orologio Restauro");
    assert!(sc_upd.default_explicit);

    // 5. Story create + update_story_settings + simulated conversation (multi-character alternation + director summary)
    let st = db
        .create_story(StoryCreateInput {
            title: "Il Segreto della Torre".to_string(),
            scenario_id: Some(sc.id.clone()),
            user_persona_id: None,
            active_character_ids: vec![], // inherits from scenario: [c1, c2]
        })
        .expect("create_story");
    assert_eq!(st.active_character_ids, vec![c1.id.clone(), c2.id.clone()]);
    assert!(st.messages.is_empty());

    // User yields the first move to AI -> c1 opens the story
    let (st_opened, opening_msg) =
        start_simulated_story_with_ai(&db, &st.id, None).expect("start_simulated_story_with_ai");
    assert_eq!(st_opened.messages.len(), 1);
    assert_eq!(opening_msg.role, "assistant");
    assert_eq!(opening_msg.speaker_id, c1.id);

    // Calling start_simulated_story_with_ai again on non-empty story must fail
    let already_started_err = start_simulated_story_with_ai(&db, &st.id, None)
        .expect_err("must reject already started story");
    assert!(already_started_err.contains("La storia è già iniziata"));

    // Also verify user can start an empty story directly with their own first move
    let st_user_first = db
        .create_story(StoryCreateInput {
            title: "Inizio Utente".to_string(),
            scenario_id: None,
            user_persona_id: None,
            active_character_ids: vec![c1.id.clone()],
        })
        .expect("create user-first story");
    assert!(st_user_first.messages.is_empty());
    let st_user_started = send_simulated_message(
        &db,
        &st_user_first.id,
        SendMessageInput {
            content: "Busso tre volte alla porta socchiusa.".to_string(),
            user_persona_id: None,
            target_character_id: None,
            use_simulation: None,
        },
    )
    .expect("user first move");
    assert_eq!(st_user_started.messages.len(), 2);
    assert_eq!(st_user_started.messages[0].role, "user");
    assert_eq!(st_user_started.messages[1].role, "assistant");
    db.delete_story(&st_user_first.id)
        .expect("cleanup user-first story");

    // Send turn 1 -> last AI was c1 -> must pick c2
    let st_after_1 = send_simulated_message(
        &db,
        &st.id,
        SendMessageInput {
            content: "Controlliamo il pendolo principale.".to_string(),
            user_persona_id: None,
            target_character_id: None,
            use_simulation: None,
        },
    )
    .expect("send turn 1");
    assert_eq!(st_after_1.messages.len(), 3);
    assert_eq!(st_after_1.messages[1].role, "user");
    assert_eq!(st_after_1.messages[2].role, "assistant");
    assert_eq!(st_after_1.messages[2].speaker_id, c2.id);
    assert!(st_after_1
        .memory
        .summary
        .contains("Controlliamo il pendolo principale."));

    // Send turn 2 -> last AI was c2 -> must alternate back to c1
    let st_after_2 = send_simulated_message(
        &db,
        &st.id,
        SendMessageInput {
            content: "C'è un'incisione sul bronzo.".to_string(),
            user_persona_id: None,
            target_character_id: None,
            use_simulation: None,
        },
    )
    .expect("send turn 2");
    assert_eq!(st_after_2.messages.len(), 5);
    assert_eq!(st_after_2.messages[4].speaker_id, c1.id);
    assert!(st_after_2
        .memory
        .summary
        .contains("C'è un'incisione sul bronzo."));

    // Edit message, regenerate variant, switch variant
    let msg_to_regen = st_after_2.messages[4].id.clone();
    let regen = regenerate_simulated_variant(&db, &st.id, &msg_to_regen).expect("regen");
    assert_eq!(regen.variants.len(), 2);
    assert_eq!(regen.active_variant, 1);

    let switched = db
        .set_message_variant(&st.id, &msg_to_regen, 0)
        .expect("set_message_variant");
    assert_eq!(switched.active_variant, 0);

    let edited = db
        .edit_message(&st.id, &msg_to_regen, "Testo modificato manualmente.")
        .expect("edit_message");
    assert_eq!(edited.variants[0], "Testo modificato manualmente.");

    // Rewind to message index 2 (drops turns after index 2)
    let rewind_target = st_after_2.messages[2].id.clone();
    let rewound = db.rewind_story(&st.id, &rewind_target).expect("rewind_story");
    assert_eq!(rewound.messages.len(), 3);

    // Update memory + lock
    let mem = db
        .update_memory(
            &st.id,
            MemoryUpdateInput {
                summary: "Riassunto bloccato dall'utente.".to_string(),
                director_notes: "Nota regista.".to_string(),
                locked_by_user: Some(true),
            },
        )
        .expect("update_memory");
    assert!(mem.locked_by_user);

    // Lorebook CRUD
    let lore = db
        .create_lorebook_entry(
            &st.id,
            LorebookInput {
                title: "Pendolo d'Oro".to_string(),
                keywords: vec!["pendolo".to_string(), "oro".to_string()],
                content: "Oscilla ogni ora.".to_string(),
                enabled: true,
                always_active: false,
            },
        )
        .expect("create_lorebook_entry");
    let lore_upd = db
        .update_lorebook_entry(
            &st.id,
            &lore.id,
            LorebookInput {
                title: "Pendolo d'Ottone".to_string(),
                keywords: vec!["pendolo".to_string()],
                content: "Oscilla ogni mezz'ora.".to_string(),
                enabled: false,
                always_active: true,
            },
        )
        .expect("update_lorebook_entry");
    assert_eq!(lore_upd.title, "Pendolo d'Ottone");
    assert!(!lore_upd.enabled);
    assert!(lore_upd.always_active);

    // Delete character c2 -> must clean references in scenario & story
    db.delete_character(&c2.id).expect("delete c2");
    let st_clean = db.get_story(&st.id).expect("story after char delete");
    assert_eq!(st_clean.active_character_ids, vec![c1.id.clone()]);
    let sc_list = db.list_scenarios().expect("scenarios");
    let sc_found = sc_list.iter().find(|s| s.id == sc.id).unwrap();
    assert_eq!(sc_found.recommended_character_ids, vec![c1.id.clone()]);

    // Delete scenario sc -> must set scenario_id = NULL on story
    db.delete_scenario(&sc.id).expect("delete sc");
    let st_null_scen = db.get_story(&st.id).expect("story after scen delete");
    assert_eq!(st_null_scen.scenario_id, None);

    // Delete lorebook entry & create/delete extra lore to verify persistence
    let lore_keep = db
        .create_lorebook_entry(
            &st.id,
            LorebookInput {
                title: "Campana Maggiore".to_string(),
                keywords: vec!["campana".to_string()],
                content: "Fusa nel 1650.".to_string(),
                enabled: true,
                always_active: true,
            },
        )
        .expect("create lore_keep");
    db.delete_lorebook_entry(&st.id, &lore.id)
        .expect("delete first lore");

    // Update story settings
    db.update_story_settings(
        &st.id,
        StorySettingsPatch {
            title: Some("Il Segreto della Torre — Parte 2".to_string()),
            explicit_mode: Some(false),
            literary_style: Some("intimista".to_string()),
            ..Default::default()
        },
    )
    .expect("update_story_settings");

    // Close DB and reopen to prove SQLite persistence across restarts
    drop(db);
    let (db_reopened, rep_reopened) =
        DatabaseManager::open_and_migrate(&ws.paths).expect("reopen");
    assert_eq!(rep_reopened.status, "ready_v2");

    let prefs_after = db_reopened.get_preferences().expect("prefs after reopen");
    assert_eq!(prefs_after.theme, "light");
    assert_eq!(prefs_after.font_family, "sans");
    assert_eq!(prefs_after.font_size_px, 20);
    assert!(prefs_after.left_collapsed);
    assert_eq!(
        prefs_after.active_story_id.as_deref(),
        Some("story_teatro_02")
    );

    let st_reopened = db_reopened.get_story(&st.id).expect("story after reopen");
    assert_eq!(st_reopened.title, "Il Segreto della Torre — Parte 2");
    assert_eq!(st_reopened.scenario_id, None);
    assert_eq!(st_reopened.settings.literary_style, "intimista");
    assert!(!st_reopened.settings.explicit_mode);
    assert_eq!(st_reopened.messages.len(), 3);
    assert_eq!(
        st_reopened.memory.summary,
        "Riassunto bloccato dall'utente."
    );
    assert!(st_reopened.memory.locked_by_user);
    assert_eq!(st_reopened.lorebook.len(), 1);
    assert_eq!(st_reopened.lorebook[0].id, lore_keep.id);

    // Delete stories down to 1 -> last-story delete guard
    db_reopened.delete_story(&st.id).expect("delete st");
    db_reopened
        .delete_story("story_teatro_02")
        .expect("delete teatro");
    let last_story_err = db_reopened
        .delete_story("story_venezia_01")
        .expect_err("must block deleting last story");
    assert!(last_story_err.contains("ultima storia"));
}

#[test]
fn acceptance_export_md_txt_html_xss_and_windows_reserved_device_names() {
    let ws = TempWorkspace::new("exports");
    let (db, _) = DatabaseManager::open_and_migrate(&ws.paths).expect("init");

    // Create a story with a Windows reserved DOS device name ("CON") and XSS payloads in messages
    let st = db
        .create_story(StoryCreateInput {
            title: "CON".to_string(),
            scenario_id: None,
            user_persona_id: None,
            active_character_ids: vec!["char_elena".to_string()],
        })
        .expect("create CON story");
    assert!(st.messages.is_empty());

    let (_, opening_con) =
        start_simulated_story_with_ai(&db, &st.id, None).expect("start CON story with AI");
    let msg_id = opening_con.id;
    db.edit_message(
        &st.id,
        &msg_id,
        "*Sussurra* <script>alert('xss')</script> & \"virgolette\"",
    )
    .expect("edit with xss");
    let story_for_export = db.get_story(&st.id).expect("get story");

    // Export MD
    let md_res = export_story_to_disk(
        &ws.paths,
        &story_for_export,
        ExportFormat::parse("md").expect("md"),
    )
    .expect("export md");
    assert_eq!(md_res.filename, "storia-con.md");
    assert_eq!(md_res.media_type, "text/markdown; charset=utf-8");
    assert!(md_res.content.starts_with("# CON"));
    assert!(md_res.content.contains("### Contessa Elena Valenti"));
    let md_path = PathBuf::from(&md_res.saved_path);
    assert!(md_path.is_file());
    let canon_exports = fs::canonicalize(&ws.paths.exports_dir).expect("canon exports");
    let canon_md = fs::canonicalize(&md_path).expect("canon md");
    assert!(
        canon_md.starts_with(&canon_exports),
        "exported file {canon_md:?} must be inside {canon_exports:?}"
    );

    // Export TXT
    let txt_res = export_story_to_disk(
        &ws.paths,
        &story_for_export,
        ExportFormat::parse("txt").expect("txt"),
    )
    .expect("export txt");
    assert_eq!(txt_res.filename, "storia-con.txt");
    assert_eq!(txt_res.media_type, "text/plain; charset=utf-8");
    assert!(txt_res.content.starts_with("CON\nStile: Gotico | Esplicito: OFF"));
    assert!(PathBuf::from(&txt_res.saved_path).is_file());

    // Export HTML + XSS escaping check
    let html_res = export_story_to_disk(
        &ws.paths,
        &story_for_export,
        ExportFormat::parse("html").expect("html"),
    )
    .expect("export html");
    assert_eq!(html_res.filename, "storia-con.html");
    assert_eq!(html_res.media_type, "text/html; charset=utf-8");
    assert!(!html_res.content.contains("<script>"));
    assert!(html_res
        .content
        .contains("&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;"));
    assert!(html_res.content.contains("<em>Sussurra</em>"));
    assert!(html_res.content.contains("&amp; &quot;virgolette&quot;"));
    assert!(PathBuf::from(&html_res.saved_path).is_file());

    // Verify invalid format is rejected
    assert!(ExportFormat::parse("pdf").is_err());
}
