use crate::chat_service::{
    regenerate_chat_variant_shared, send_chat_message_shared, start_story_with_ai_shared,
};
#[cfg(test)]
use crate::chat_service::{prepare_real_start_story_with_ai, start_story_with_ai_sim_core};
use crate::db::{
    Character, CharacterInput, DatabaseManager, DeleteResult, InstalledModel, LorebookEntry,
    LorebookInput, MemoryUpdateInput, Message, MigrationReport, Persona, PersonaInput, Scenario,
    ScenarioInput, SendMessageInput, Story, StoryCreateInput, StoryMemory, StorySettingsPatch,
    UiPreferences, UiPreferencesPatch,
};
use crate::events_hub::SharedEventHub;
use crate::exporters::{
    build_export_participants, export_story_to_disk, export_story_to_disk_with_participants,
    ExportFormat, ExportResult,
};
use crate::importers::{
    import_chat_file, inspect_chat_file, list_export_files_on_disk, ChatImportOptions,
    ChatImportPreview, ExportFileEntry,
};
use crate::lan_server::{LanServerManager, LanStatus};
use crate::llama_orchestrator::{
    query_nvidia_gpu, query_ram_mb, DualAIOrchestrator, DualAiStatusSnapshot, RoleInstanceSnapshot,
};
use crate::model_manager::{
    open_gguf_file_dialog, BrowseFileResult, CancelDownloadResult, CatalogModelView,
    ModelDeleteResult, ModelDownloadStartResult, ModelManager,
};
use crate::portable::{
    browse_win32_file_with_owner, path_to_display_string, PortableFolderKind, PortablePaths,
};
use crate::runtime_manager::{
    RuntimeInstallStartResult, RuntimeManager, RuntimeStatus, RuntimeUninstallResult,
};
use crate::simulator;
use crate::updater::{
    launch_staged_update, verify_app_root_writable, ApplyUpdateResult, UpdateDownloadStartResult,
    UpdateManager, UpdateZipInspection, UpdatesStatus,
};
use serde::Serialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, State, WebviewWindow};

pub const APP_NAME: &str = "AI Chara-Play";
pub const APP_PHASE: &str = "Fase 5 — Server LAN QR+PIN & Companion Android 15";
pub const RUNTIME_MODE: &str = "tauri-native-portable";

/// Stato applicativo condiviso tra i comandi IPC Tauri e il server LAN axum.
pub struct AppState {
    pub portable: PortablePaths,
    pub db: Arc<DatabaseManager>,
    pub migration: MigrationReport,
    pub models: Arc<ModelManager>,
    pub runtime: Arc<RuntimeManager>,
    pub orchestrator: Arc<DualAIOrchestrator>,
    pub updater: Arc<UpdateManager>,
    pub events: Arc<SharedEventHub>,
    pub lan: Arc<LanServerManager>,
}

impl AppState {
    pub fn new(portable: PortablePaths, db: DatabaseManager, migration: MigrationReport) -> Self {
        let db = Arc::new(db);
        let models = Arc::new(ModelManager::new(
            portable.models_dir.clone(),
            Arc::clone(&db),
        ));
        let _ = models.scan_models_directory();
        let runtime = Arc::new(RuntimeManager::new(portable.runtime_dir.clone()));
        let orchestrator = Arc::new(DualAIOrchestrator::new(
            portable.runtime_dir.clone(),
            Arc::clone(&db),
        ));
        let updater = Arc::new(UpdateManager::new(
            portable.root_dir.clone(),
            Arc::clone(&db),
        ));
        let events = Arc::new(SharedEventHub::new());
        let lan = LanServerManager::new(
            Arc::clone(&db),
            Arc::clone(&orchestrator),
            Arc::clone(&events),
        );
        Self {
            portable,
            db,
            migration,
            models,
            runtime,
            orchestrator,
            updater,
            events,
            lan,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppPathsInfo {
    pub data_dir: String,
    pub models_dir: String,
    pub runtime_dir: String,
    pub webview_data_dir: String,
    pub backups_dir: String,
    pub exports_dir: String,
    pub db_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub cpu_threads: usize,
    pub ram_total_mb: u64,
    pub ram_used_mb: u64,
    pub gpu_name: Option<String>,
    pub vram_total_mb: Option<u64>,
    pub vram_used_mb: Option<u64>,
    pub os: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DualAiInfo {
    pub actor_status: String,
    pub actor_device: String,
    pub actor_model_id: Option<String>,
    pub actor_model_name: String,
    pub actor_vram_estimated_mb: u64,
    pub actor_status_message: String,
    pub director_enabled: bool,
    pub director_status: String,
    pub director_device: String,
    pub director_model_id: Option<String>,
    pub director_model_name: String,
    pub director_ram_estimated_mb: u64,
    pub director_status_message: String,
    pub director_last_update_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub app_name: String,
    pub version: String,
    pub phase: String,
    pub runtime_mode: String,
    pub portable_root: String,
    pub paths: AppPathsInfo,
    pub legacy_db_detected: bool,
    pub legacy_db_name: Option<String>,
    pub hardware: HardwareInfo,
    pub dual_ai: DualAiInfo,
    pub migration: MigrationReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivateModelResult {
    pub model: InstalledModel,
    pub instance_status: String,
    pub status_message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StopGenerationResult {
    pub stopped: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatStartResult {
    pub story_id: String,
    pub message_id: String,
    pub speaker_id: String,
    pub speaker_name: String,
    pub variant_index: usize,
    pub variants_total: usize,
    pub simulated: bool,
    pub story: Option<Story>,
    pub message: Option<Message>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatStreamEvent {
    pub story_id: String,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variants_total: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_generated: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_updated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activated_lore_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_regeneration: Option<bool>,
}

pub fn detect_hardware_info() -> HardwareInfo {
    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let os_label = match std::env::consts::OS {
        "windows" => format!("Windows {}", std::env::consts::ARCH),
        other => format!("{other} {}", std::env::consts::ARCH),
    };

    let (ram_total_mb, ram_used_mb) = query_ram_mb();
    let gpu = query_nvidia_gpu();

    HardwareInfo {
        cpu_threads,
        ram_total_mb,
        ram_used_mb,
        gpu_name: gpu.as_ref().map(|g| g.gpu_name.clone()),
        vram_total_mb: gpu.as_ref().map(|g| g.vram_total_mb),
        vram_used_mb: gpu.as_ref().map(|g| g.vram_used_mb),
        os: os_label,
    }
}

pub fn build_dual_ai_info(
    director_enabled: bool,
    dual_ai_snapshot: Option<&DualAiStatusSnapshot>,
) -> DualAiInfo {
    match dual_ai_snapshot {
        Some(snap) => DualAiInfo {
            actor_status: snap.actor.status.clone(),
            actor_device: "GPU CUDA (16 GB VRAM)".to_string(),
            actor_model_id: snap.actor.model_id.clone(),
            actor_model_name: snap.actor.model_name.clone(),
            actor_vram_estimated_mb: snap.actor.mem_estimated_mb,
            actor_status_message: snap.actor.status_message.clone(),
            director_enabled: snap.director_enabled,
            director_status: snap.director.status.clone(),
            director_device: "CPU + RAM (32 GB RAM)".to_string(),
            director_model_id: snap.director.model_id.clone(),
            director_model_name: snap.director.model_name.clone(),
            director_ram_estimated_mb: snap.director.mem_estimated_mb,
            director_status_message: snap.director.status_message.clone(),
            director_last_update_ms: snap.director.last_update_ms,
        },
        None => DualAiInfo {
            actor_status: "standby".to_string(),
            actor_device: "GPU CUDA (16 GB VRAM)".to_string(),
            actor_model_id: None,
            actor_model_name: "Nessun modello attivo".to_string(),
            actor_vram_estimated_mb: 0,
            actor_status_message: String::new(),
            director_enabled,
            director_status: if director_enabled {
                "standby".to_string()
            } else {
                "disabled".to_string()
            },
            director_device: "CPU + RAM (32 GB RAM)".to_string(),
            director_model_id: None,
            director_model_name: "Nessun modello attivo".to_string(),
            director_ram_estimated_mb: 0,
            director_status_message: String::new(),
            director_last_update_ms: 0,
        },
    }
}

pub fn build_app_info(
    portable: &PortablePaths,
    migration: &MigrationReport,
    director_enabled: bool,
    dual_ai_snapshot: Option<&DualAiStatusSnapshot>,
) -> AppInfo {
    let is_migrated = migration.status == "migrated_v1";
    let dual_ai = build_dual_ai_info(director_enabled, dual_ai_snapshot);

    AppInfo {
        app_name: APP_NAME.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        phase: APP_PHASE.to_string(),
        runtime_mode: RUNTIME_MODE.to_string(),
        portable_root: path_to_display_string(&portable.root_dir),
        paths: AppPathsInfo {
            data_dir: path_to_display_string(&portable.data_dir),
            models_dir: path_to_display_string(&portable.models_dir),
            runtime_dir: path_to_display_string(&portable.runtime_dir),
            webview_data_dir: path_to_display_string(&portable.webview_data_dir),
            backups_dir: path_to_display_string(&portable.backups_dir),
            exports_dir: path_to_display_string(&portable.exports_dir),
            db_path: path_to_display_string(&portable.db_path),
        },
        legacy_db_detected: is_migrated,
        legacy_db_name: if is_migrated {
            migration.source_db.clone()
        } else {
            None
        },
        hardware: detect_hardware_info(),
        dual_ai,
        migration: migration.clone(),
    }
}

// ======================================================================
// Comandi Fase 1 (Finestra Nativa, AppInfo, Cartelle Portatili)
// ======================================================================

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let director_enabled = state.db.get_director_enabled()?;
    let snap = state.orchestrator.status_snapshot();
    Ok(build_app_info(
        &state.portable,
        &state.migration,
        director_enabled,
        Some(&snap),
    ))
}

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window
        .minimize()
        .map_err(|err| format!("Impossibile ridurre a icona la finestra: {err}"))
}

#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) -> Result<bool, String> {
    let currently_maximized = window
        .is_maximized()
        .map_err(|err| format!("Impossibile leggere lo stato della finestra: {err}"))?;

    if currently_maximized {
        window
            .unmaximize()
            .map_err(|err| format!("Impossibile ripristinare la finestra: {err}"))?;
    } else {
        window
            .maximize()
            .map_err(|err| format!("Impossibile ingrandire la finestra: {err}"))?;
    }

    window
        .is_maximized()
        .map_err(|err| format!("Impossibile verificare lo stato aggiornato della finestra: {err}"))
}

#[tauri::command]
pub fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window
        .is_maximized()
        .map_err(|err| format!("Impossibile verificare se la finestra è ingrandita: {err}"))
}

#[tauri::command]
pub fn window_close(window: WebviewWindow) -> Result<(), String> {
    window
        .close()
        .map_err(|err| format!("Impossibile chiudere la finestra: {err}"))
}

fn explorer_path_from_system_root(system_root: Option<OsString>) -> PathBuf {
    let base = system_root
        .filter(|val| !val.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    base.join("explorer.exe")
}

/// Risolve il percorso assoluto di sistema `<SystemRoot>\explorer.exe`
/// (con fallback `C:\Windows\explorer.exe`) per prevenire binary planting (CWE-427).
pub fn resolve_system_explorer_path() -> Result<PathBuf, String> {
    let explorer_path = explorer_path_from_system_root(std::env::var_os("SystemRoot"));
    if !explorer_path.is_file() {
        return Err(
            "Impossibile individuare Esplora File di sistema nel percorso Windows previsto."
                .to_string(),
        );
    }
    Ok(explorer_path)
}

#[tauri::command]
pub fn open_portable_folder(
    kind: PortableFolderKind,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let canonical_target = state.portable.validated_canonical_folder(kind)?;
    let display_target = path_to_display_string(&canonical_target);

    #[cfg(windows)]
    {
        let explorer_path = resolve_system_explorer_path()?;
        Command::new(&explorer_path)
            .arg(&display_target)
            .spawn()
            .map_err(|err| format!("Impossibile aprire Esplora File: {err}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = display_target;
        Err("Apertura cartella supportata solo su Windows.".to_string())
    }
}

// ======================================================================
// Comandi Fase 2 — Stato, Preferenze & Regista
// ======================================================================

#[tauri::command]
pub fn get_migration_status(state: State<'_, AppState>) -> Result<MigrationReport, String> {
    Ok(state.migration.clone())
}

#[tauri::command]
pub fn get_preferences(state: State<'_, AppState>) -> Result<UiPreferences, String> {
    state.db.get_preferences()
}

#[tauri::command]
pub fn update_preferences(
    patch: UiPreferencesPatch,
    state: State<'_, AppState>,
) -> Result<UiPreferences, String> {
    state.db.update_preferences(patch)
}

#[tauri::command]
pub fn get_director_enabled(state: State<'_, AppState>) -> Result<bool, String> {
    state.db.get_director_enabled()
}

#[tauri::command]
pub async fn set_director_enabled(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let saved = state.db.set_director_enabled(enabled)?;
    if saved {
        let _ = state.orchestrator.start_role("director").await;
    } else {
        state.orchestrator.stop_role("director");
        state.orchestrator.sync_metadata();
    }
    let snap = state.orchestrator.status_snapshot();
    state
        .events
        .emit_ai_status(build_dual_ai_info(saved, Some(&snap)));
    state.events.emit_stories_changed("director_toggled");
    Ok(saved)
}

// ======================================================================
// Comandi Fase 2 — Personaggi Utente (Personas)
// ======================================================================

#[tauri::command]
pub fn list_personas(state: State<'_, AppState>) -> Result<Vec<Persona>, String> {
    state.db.list_personas()
}

#[tauri::command]
pub fn create_persona(
    input: PersonaInput,
    state: State<'_, AppState>,
) -> Result<Persona, String> {
    state.db.create_persona(input)
}

#[tauri::command]
pub fn update_persona(
    persona_id: String,
    input: PersonaInput,
    state: State<'_, AppState>,
) -> Result<Persona, String> {
    state.db.update_persona(&persona_id, input)
}

#[tauri::command]
pub fn set_default_persona(
    persona_id: String,
    state: State<'_, AppState>,
) -> Result<Persona, String> {
    state.db.set_default_persona(&persona_id)
}

#[tauri::command]
pub fn delete_persona(
    persona_id: String,
    state: State<'_, AppState>,
) -> Result<DeleteResult, String> {
    state.db.delete_persona(&persona_id)
}

// ======================================================================
// Comandi Fase 2 — Personaggi AI
// ======================================================================

#[tauri::command]
pub fn list_characters(state: State<'_, AppState>) -> Result<Vec<Character>, String> {
    state.db.list_characters()
}

#[tauri::command]
pub fn create_character(
    input: CharacterInput,
    state: State<'_, AppState>,
) -> Result<Character, String> {
    state.db.create_character(input)
}

#[tauri::command]
pub fn update_character(
    character_id: String,
    input: CharacterInput,
    state: State<'_, AppState>,
) -> Result<Character, String> {
    state.db.update_character(&character_id, input)
}

#[tauri::command]
pub fn delete_character(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<DeleteResult, String> {
    state.db.delete_character(&character_id)
}

// ======================================================================
// Comandi Fase 2 — Scenari
// ======================================================================

#[tauri::command]
pub fn list_scenarios(state: State<'_, AppState>) -> Result<Vec<Scenario>, String> {
    state.db.list_scenarios()
}

#[tauri::command]
pub fn create_scenario(
    input: ScenarioInput,
    state: State<'_, AppState>,
) -> Result<Scenario, String> {
    state.db.create_scenario(input)
}

#[tauri::command]
pub fn update_scenario(
    scenario_id: String,
    input: ScenarioInput,
    state: State<'_, AppState>,
) -> Result<Scenario, String> {
    state.db.update_scenario(&scenario_id, input)
}

#[tauri::command]
pub fn delete_scenario(
    scenario_id: String,
    state: State<'_, AppState>,
) -> Result<DeleteResult, String> {
    state.db.delete_scenario(&scenario_id)
}

// ======================================================================
// Comandi Fase 2 — Storie, Messaggi & Simulazione
// ======================================================================

#[tauri::command]
pub fn list_stories(state: State<'_, AppState>) -> Result<Vec<Story>, String> {
    state.db.list_stories()
}

#[tauri::command]
pub fn get_story(story_id: String, state: State<'_, AppState>) -> Result<Story, String> {
    state.db.get_story(&story_id)
}

#[tauri::command]
pub fn create_story(
    input: StoryCreateInput,
    state: State<'_, AppState>,
) -> Result<Story, String> {
    let story = state.db.create_story(input)?;
    state.events.emit_story_updated(&story.id, "story_created");
    Ok(story)
}

#[tauri::command]
pub fn update_story_settings(
    story_id: String,
    patch: StorySettingsPatch,
    state: State<'_, AppState>,
) -> Result<Story, String> {
    let story = state.db.update_story_settings(&story_id, patch)?;
    state.events.emit_story_updated(&story_id, "settings_updated");
    Ok(story)
}

#[tauri::command]
pub fn delete_story(
    story_id: String,
    state: State<'_, AppState>,
) -> Result<DeleteResult, String> {
    let res = state.db.delete_story(&story_id)?;
    state.events.emit_stories_changed("story_deleted");
    Ok(res)
}

#[tauri::command]
pub fn send_simulated_message(
    story_id: String,
    input: SendMessageInput,
    state: State<'_, AppState>,
) -> Result<Story, String> {
    let story = simulator::send_simulated_message(&state.db, &story_id, input)?;
    state.events.emit_story_updated(&story_id, "message_sent");
    Ok(story)
}

#[tauri::command]
pub fn regenerate_simulated_variant(
    story_id: String,
    message_id: String,
    state: State<'_, AppState>,
) -> Result<Message, String> {
    let msg = simulator::regenerate_simulated_variant(&state.db, &story_id, &message_id)?;
    state.events.emit_story_updated(&story_id, "variant_regenerated");
    Ok(msg)
}

#[tauri::command]
pub fn edit_message(
    story_id: String,
    message_id: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<Message, String> {
    let msg = state.db.edit_message(&story_id, &message_id, &content)?;
    state.events.emit_story_updated(&story_id, "message_edited");
    Ok(msg)
}

#[tauri::command]
pub fn set_message_variant(
    story_id: String,
    message_id: String,
    variant_index: usize,
    state: State<'_, AppState>,
) -> Result<Message, String> {
    let msg = state
        .db
        .set_message_variant(&story_id, &message_id, variant_index)?;
    state.events.emit_story_updated(&story_id, "variant_switched");
    Ok(msg)
}

#[tauri::command]
pub fn rewind_story(
    story_id: String,
    to_message_id: String,
    state: State<'_, AppState>,
) -> Result<Story, String> {
    let story = state.db.rewind_story(&story_id, &to_message_id)?;
    state.events.emit_story_updated(&story_id, "story_rewound");
    Ok(story)
}

// ======================================================================
// Comandi Fase 2 — Memoria & Lorebook
// ======================================================================

#[tauri::command]
pub fn update_memory(
    story_id: String,
    input: MemoryUpdateInput,
    state: State<'_, AppState>,
) -> Result<StoryMemory, String> {
    let mem = state.db.update_memory(&story_id, input)?;
    state.events.emit_story_updated(&story_id, "memory_updated");
    Ok(mem)
}

#[tauri::command]
pub fn list_lorebook(
    story_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<LorebookEntry>, String> {
    state.db.list_lorebook(&story_id)
}

#[tauri::command]
pub fn create_lorebook_entry(
    story_id: String,
    input: LorebookInput,
    state: State<'_, AppState>,
) -> Result<LorebookEntry, String> {
    let entry = state.db.create_lorebook_entry(&story_id, input)?;
    state.events.emit_story_updated(&story_id, "lorebook_updated");
    Ok(entry)
}

#[tauri::command]
pub fn update_lorebook_entry(
    story_id: String,
    entry_id: String,
    input: LorebookInput,
    state: State<'_, AppState>,
) -> Result<LorebookEntry, String> {
    let entry = state.db.update_lorebook_entry(&story_id, &entry_id, input)?;
    state.events.emit_story_updated(&story_id, "lorebook_updated");
    Ok(entry)
}

#[tauri::command]
pub fn delete_lorebook_entry(
    story_id: String,
    entry_id: String,
    state: State<'_, AppState>,
) -> Result<DeleteResult, String> {
    let del = state.db.delete_lorebook_entry(&story_id, &entry_id)?;
    state.events.emit_story_updated(&story_id, "lorebook_updated");
    Ok(del)
}

// ======================================================================
// Comandi Fase 2 — Esportazione Storia
// ======================================================================

#[tauri::command]
pub fn export_story(
    story_id: String,
    format: String,
    state: State<'_, AppState>,
) -> Result<ExportResult, String> {
    let fmt = ExportFormat::parse(&format)?;
    let story = state.db.get_story(&story_id)?;
    if fmt == ExportFormat::Json {
        let personas = state.db.list_personas()?;
        let characters = state.db.list_characters()?;
        let participants = build_export_participants(&story, &personas, &characters);
        export_story_to_disk_with_participants(&state.portable, &story, fmt, Some(&participants))
    } else {
        export_story_to_disk(&state.portable, &story, fmt)
    }
}

// ======================================================================
// Comandi Fase 4c — Importazione Chat (.json, .jsonl, .md, .txt, .html)
// ======================================================================

async fn run_win32_picker_in_sta_thread<F>(
    window: WebviewWindow,
    task: F,
) -> Result<BrowseFileResult, String>
where
    F: FnOnce(isize) -> Result<BrowseFileResult, String> + Send + 'static,
{
    #[cfg(windows)]
    let owner_hwnd = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let owner_hwnd: isize = {
        let _ = window;
        0
    };

    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("win32-file-picker".to_string())
        .spawn(move || {
            let res = task(owner_hwnd);
            let _ = tx.send(res);
        })
        .map_err(|e| format!("Impossibile avviare la finestra di selezione file: {e}"))?;

    rx.await
        .map_err(|_| "Finestra di selezione file interrotta inattesamente.".to_string())?
}

#[tauri::command]
pub async fn browse_chat_import_file(window: WebviewWindow) -> Result<BrowseFileResult, String> {
    run_win32_picker_in_sta_thread(window, |owner_hwnd| {
        browse_win32_file_with_owner(
            owner_hwnd,
            "Seleziona chat da importare",
            &[
                (
                    "Chat supportate (.json; .jsonl; .md; .txt; .html)",
                    "*.json;*.jsonl;*.md;*.txt;*.html",
                ),
                ("File JSON (.json; .jsonl)", "*.json;*.jsonl"),
                ("Testo e Markdown (.md; .txt; .html)", "*.md;*.txt;*.html"),
                ("Tutti i file (*.*)", "*.*"),
            ],
        )
    })
    .await
}

#[tauri::command]
pub fn list_export_files(state: State<'_, AppState>) -> Result<Vec<ExportFileEntry>, String> {
    list_export_files_on_disk(&state.portable)
}

#[tauri::command]
pub fn inspect_chat_import_file(
    path: String,
    state: State<'_, AppState>,
) -> Result<ChatImportPreview, String> {
    inspect_chat_file(&path, &state.portable, &state.db)
}

#[tauri::command]
pub fn import_chat_from_file(
    path: String,
    options: Option<ChatImportOptions>,
    state: State<'_, AppState>,
) -> Result<Story, String> {
    import_chat_file(&path, options.unwrap_or_default(), &state.portable, &state.db)
}

// ======================================================================
// Comandi Fase 3+4 — Runtime llama-server, Gestore Modelli GGUF & Doppia AI
// ======================================================================

#[tauri::command]
pub fn get_runtime_status(state: State<'_, AppState>) -> Result<RuntimeStatus, String> {
    Ok(state.runtime.get_status())
}

#[tauri::command]
pub fn install_runtime(
    include_cuda: bool,
    include_cpu: bool,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeInstallStartResult, String> {
    let orch = Arc::clone(&state.orchestrator);
    let on_complete = Arc::new(move || {
        orch.sync_metadata();
    });
    state
        .runtime
        .install_runtime(app_handle, include_cuda, include_cpu, on_complete)
}

#[tauri::command]
pub fn uninstall_runtime(state: State<'_, AppState>) -> Result<RuntimeUninstallResult, String> {
    let was_active = state.orchestrator.has_live_processes();
    state.orchestrator.stop_role("actor");
    state.orchestrator.stop_role("director");
    if was_active {
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let result = state.runtime.uninstall_runtime()?;
    state.orchestrator.sync_metadata();
    Ok(result)
}

#[tauri::command]
pub fn list_models_catalog(state: State<'_, AppState>) -> Result<Vec<CatalogModelView>, String> {
    state.models.get_catalog_view()
}

#[tauri::command]
pub fn download_model(
    model_id: String,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<ModelDownloadStartResult, String> {
    state.models.download_model(app_handle, &model_id)
}

#[tauri::command]
pub fn cancel_model_download(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<CancelDownloadResult, String> {
    Ok(state.models.cancel_download(&job_id))
}

#[tauri::command]
pub async fn browse_gguf_file(window: WebviewWindow) -> Result<BrowseFileResult, String> {
    run_win32_picker_in_sta_thread(window, open_gguf_file_dialog).await
}

#[tauri::command]
pub fn import_local_model(
    file_path: String,
    role: String,
    display_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<InstalledModel, String> {
    let imported = state
        .models
        .import_local_model(&file_path, &role, display_name.as_deref())?;
    state.orchestrator.sync_metadata();
    Ok(imported)
}

#[tauri::command]
pub async fn activate_model(
    model_id: String,
    role: String,
    state: State<'_, AppState>,
) -> Result<ActivateModelResult, String> {
    if role != "actor" && role != "director" {
        return Err("Ruolo modello non valido (usa 'actor' o 'director').".to_string());
    }

    let existing = state
        .db
        .get_installed_model(&model_id)?
        .ok_or_else(|| "Modello non trovato tra quelli installati.".to_string())?;
    if existing.role != role {
        return Err("Il modello selezionato appartiene a un ruolo diverso.".to_string());
    }
    if !Path::new(&existing.file_path).is_file() {
        return Err("Il file .gguf del modello non è più presente sul disco.".to_string());
    }

    let activated = state
        .db
        .set_active_model(&model_id, &role)?
        .ok_or_else(|| "Modello non installato per questo ruolo.".to_string())?;

    let inst = state.orchestrator.start_role(&role).await?;
    Ok(ActivateModelResult {
        model: activated,
        instance_status: inst.status,
        status_message: inst.status_message,
    })
}

#[tauri::command]
pub fn delete_model(
    model_id: String,
    state: State<'_, AppState>,
) -> Result<ModelDeleteResult, String> {
    if let Some(existing) = state.db.get_installed_model(&model_id)? {
        if existing.is_active {
            state.orchestrator.stop_role(&existing.role);
        }
    }
    let result = state.models.delete_model(&model_id)?;
    state.orchestrator.sync_metadata();
    Ok(result)
}

#[tauri::command]
pub async fn start_ai_role(
    role: String,
    state: State<'_, AppState>,
) -> Result<RoleInstanceSnapshot, String> {
    state.orchestrator.start_role(&role).await
}

#[tauri::command]
pub fn stop_ai_role(
    role: String,
    state: State<'_, AppState>,
) -> Result<RoleInstanceSnapshot, String> {
    if role != "actor" && role != "director" {
        return Err("Ruolo AI non valido (usa 'actor' oppure 'director').".to_string());
    }
    Ok(state.orchestrator.stop_role(&role))
}

#[tauri::command]
pub async fn start_story_with_ai(
    app_handle: AppHandle,
    story_id: String,
    target_character_id: Option<String>,
    use_simulation: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ChatStartResult, String> {
    state.events.attach_app_handle(app_handle);
    start_story_with_ai_shared(
        Arc::clone(&state.db),
        Arc::clone(&state.orchestrator),
        Arc::clone(&state.events),
        &story_id,
        target_character_id.as_deref(),
        use_simulation,
    )
}

#[tauri::command]
pub fn send_chat_message(
    story_id: String,
    input: SendMessageInput,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<ChatStartResult, String> {
    state.events.attach_app_handle(app_handle);
    send_chat_message_shared(
        Arc::clone(&state.db),
        Arc::clone(&state.orchestrator),
        Arc::clone(&state.events),
        &story_id,
        input,
    )
}

#[tauri::command]
pub fn regenerate_chat_variant(
    story_id: String,
    message_id: String,
    use_simulation: Option<bool>,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<ChatStartResult, String> {
    state.events.attach_app_handle(app_handle);
    regenerate_chat_variant_shared(
        Arc::clone(&state.db),
        Arc::clone(&state.orchestrator),
        Arc::clone(&state.events),
        &story_id,
        &message_id,
        use_simulation,
    )
}

#[tauri::command]
pub fn stop_generation(
    story_id: String,
    state: State<'_, AppState>,
) -> Result<StopGenerationResult, String> {
    let stopped = state.orchestrator.request_stop_generation(&story_id);
    Ok(StopGenerationResult { stopped })
}

// ======================================================================
// Comandi Fase 4b — Aggiornamenti (.zip offline & GitHub Releases)
// ======================================================================

#[tauri::command]
pub fn get_updates_status(state: State<'_, AppState>) -> Result<UpdatesStatus, String> {
    Ok(state.updater.get_status())
}

#[tauri::command]
pub async fn check_github_updates(state: State<'_, AppState>) -> Result<UpdatesStatus, String> {
    state.updater.check_for_updates().await
}

#[tauri::command]
pub async fn browse_update_zip(window: WebviewWindow) -> Result<BrowseFileResult, String> {
    run_win32_picker_in_sta_thread(window, |owner_hwnd| {
        browse_win32_file_with_owner(
            owner_hwnd,
            "Seleziona pacchetto di aggiornamento (.zip)",
            &[("Pacchetto aggiornamento (.zip)", "*.zip")],
        )
    })
    .await
}

#[tauri::command]
pub async fn inspect_local_update_zip(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<UpdateZipInspection, String> {
    let updater = Arc::clone(&state.updater);
    tokio::task::spawn_blocking(move || updater.inspect_local_zip(&file_path))
        .await
        .map_err(|e| format!("Errore analisi pacchetto ZIP: {e}"))?
}

async fn execute_staged_update_and_exit(
    app_handle: AppHandle,
    state: &AppState,
    work_dir: PathBuf,
    stage_dir: PathBuf,
    version: String,
    relaunch: bool,
    cleanup_work_on_error: bool,
) -> Result<ApplyUpdateResult, String> {
    let root_dir = state.portable.root_dir.clone();
    if let Err(err) = tokio::task::spawn_blocking({
        let root_dir = root_dir.clone();
        move || verify_app_root_writable(&root_dir)
    })
    .await
    .map_err(|e| format!("Errore verifica permessi cartella: {e}"))?
    {
        if cleanup_work_on_error {
            let _ = std::fs::remove_dir_all(&work_dir);
        }
        return Err(err);
    }

    state.lan.stop_sync();
    state.orchestrator.shutdown_sync();
    state.db.checkpoint_wal();

    let launch_res = tokio::task::spawn_blocking({
        let work_dir = work_dir.clone();
        let stage_dir = stage_dir.clone();
        move || launch_staged_update(&root_dir, &work_dir, &stage_dir, relaunch, false)
    })
    .await
    .map_err(|e| format!("Errore avvio procedura aggiornamento: {e}"))?;

    if let Err(err) = launch_res {
        if cleanup_work_on_error {
            let _ = std::fs::remove_dir_all(&work_dir);
        }
        return Err(err);
    }

    let handle_bg = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        let handle_exit = handle_bg.clone();
        let _ = handle_bg.run_on_main_thread(move || {
            handle_exit.exit(0);
        });
    });

    Ok(ApplyUpdateResult {
        applying: true,
        version: version.clone(),
        message: format!(
            "Applicazione aggiornamento v{version} in corso. AI Chara-Play si chiuderà e si riavvierà automaticamente tra pochi secondi."
        ),
    })
}

#[tauri::command]
pub async fn apply_local_update_zip(
    file_path: String,
    relaunch: Option<bool>,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<ApplyUpdateResult, String> {
    let updater = Arc::clone(&state.updater);
    let (work_dir, stage_dir, inspection) =
        tokio::task::spawn_blocking(move || updater.stage_local_zip(&file_path))
            .await
            .map_err(|e| format!("Errore preparazione pacchetto ZIP: {e}"))??;
    execute_staged_update_and_exit(
        app_handle,
        &state,
        work_dir,
        stage_dir,
        inspection.version,
        relaunch.unwrap_or(true),
        true,
    )
    .await
}

#[tauri::command]
pub fn download_github_update(
    tag: Option<String>,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateDownloadStartResult, String> {
    state.updater.start_github_download(app_handle, tag)
}

#[tauri::command]
pub fn cancel_github_update(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<CancelDownloadResult, String> {
    Ok(state.updater.cancel_github_download(&job_id))
}

#[tauri::command]
pub async fn apply_github_update(
    job_id: String,
    relaunch: Option<bool>,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<ApplyUpdateResult, String> {
    let staged = state.updater.get_ready_github_job(&job_id)?;
    execute_staged_update_and_exit(
        app_handle,
        &state,
        staged.work_dir,
        staged.stage_dir,
        staged.inspection.version,
        relaunch.unwrap_or(true),
        false,
    )
    .await
}

// ======================================================================
// Comandi Fase 5 — Server LAN QR+PIN & Dispositivi Smartphone Android
// ======================================================================

#[tauri::command]
pub fn get_lan_status(state: State<'_, AppState>) -> Result<LanStatus, String> {
    Ok(state.lan.status())
}

#[tauri::command]
pub async fn set_lan_enabled(
    enabled: bool,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<LanStatus, String> {
    state.events.attach_app_handle(app_handle);
    state.lan.set_enabled(enabled).await
}

#[tauri::command]
pub async fn set_lan_port_config(
    port_mode: String,
    manual_port: Option<u16>,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<LanStatus, String> {
    state.events.attach_app_handle(app_handle);
    state.lan.set_port_config(&port_mode, manual_port).await
}

#[tauri::command]
pub fn set_lan_interface(ip: String, state: State<'_, AppState>) -> Result<LanStatus, String> {
    state.lan.set_interface(&ip)
}

#[tauri::command]
pub fn regenerate_lan_pin(
    custom_pin: Option<String>,
    state: State<'_, AppState>,
) -> Result<LanStatus, String> {
    state.lan.regenerate_pin(custom_pin.as_deref())
}

#[tauri::command]
pub fn disconnect_lan_device(
    device_id: String,
    state: State<'_, AppState>,
) -> Result<LanStatus, String> {
    Ok(state.lan.disconnect_device(&device_id))
}

#[tauri::command]
pub fn disconnect_all_lan_devices(state: State<'_, AppState>) -> Result<LanStatus, String> {
    Ok(state.lan.disconnect_all_devices())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::MigrationCounts;
    use std::path::PathBuf;

    #[test]
    fn app_info_matches_contract_v2_schema() {
        let portable = PortablePaths::from_root(PathBuf::from(r"C:\AI-Chara-Play"));
        let migration_fresh = MigrationReport {
            status: "fresh_seed".to_string(),
            source_db: None,
            backup_path: None,
            migrated_at: None,
            counts: MigrationCounts {
                personas: 2,
                characters: 3,
                scenarios: 2,
                stories: 2,
                messages: 4,
                lorebook_entries: 3,
            },
            message: "Nuovo archivio locale inizializzato con le storie di esempio.".to_string(),
        };

        let info = build_app_info(&portable, &migration_fresh, true, None);
        let json = serde_json::to_value(&info).expect("serializzazione JSON valida");

        assert_eq!(json["app_name"], "AI Chara-Play");
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(json["version"], "2.1.0-rc.10");
        assert_eq!(json["runtime_mode"], "tauri-native-portable");
        assert_eq!(
            json["phase"],
            "Fase 5 — Server LAN QR+PIN & Companion Android 15"
        );
        assert_eq!(json["portable_root"], r"C:\AI-Chara-Play");
        assert_eq!(json["paths"]["data_dir"], r"C:\AI-Chara-Play\data");
        assert_eq!(json["paths"]["models_dir"], r"C:\AI-Chara-Play\models");
        assert_eq!(json["paths"]["runtime_dir"], r"C:\AI-Chara-Play\runtime");
        assert_eq!(
            json["paths"]["webview_data_dir"],
            r"C:\AI-Chara-Play\data\webview2"
        );
        assert_eq!(
            json["paths"]["backups_dir"],
            r"C:\AI-Chara-Play\data\backups"
        );
        assert_eq!(
            json["paths"]["exports_dir"],
            r"C:\AI-Chara-Play\data\exports"
        );
        assert_eq!(
            json["paths"]["db_path"],
            r"C:\AI-Chara-Play\data\ai_chara_play.db"
        );
        assert_eq!(json["legacy_db_detected"], false);
        assert!(json["legacy_db_name"].is_null());
        assert!(json["hardware"]["cpu_threads"].as_u64().unwrap_or(0) >= 1);
        assert!(json["hardware"]["ram_used_mb"].is_u64());
        assert!(json["hardware"]["os"].is_string());
        assert!(json["hardware"].get("gpu_name").is_some());
        assert!(json["hardware"].get("vram_total_mb").is_some());
        assert!(json["hardware"].get("vram_used_mb").is_some());
        assert_eq!(json["dual_ai"]["actor_status"], "standby");
        assert_eq!(json["dual_ai"]["actor_device"], "GPU CUDA (16 GB VRAM)");
        assert!(json["dual_ai"].get("actor_model_id").is_some());
        assert_eq!(json["dual_ai"]["actor_model_name"], "Nessun modello attivo");
        assert_eq!(json["dual_ai"]["actor_vram_estimated_mb"], 0);
        assert!(json["dual_ai"]["actor_status_message"].is_string());
        assert_eq!(json["dual_ai"]["director_enabled"], true);
        assert_eq!(json["dual_ai"]["director_status"], "standby");
        assert_eq!(json["dual_ai"]["director_device"], "CPU + RAM (32 GB RAM)");
        assert!(json["dual_ai"].get("director_model_id").is_some());
        assert_eq!(
            json["dual_ai"]["director_model_name"],
            "Nessun modello attivo"
        );
        assert_eq!(json["dual_ai"]["director_ram_estimated_mb"], 0);
        assert!(json["dual_ai"]["director_status_message"].is_string());
        assert_eq!(json["dual_ai"]["director_last_update_ms"], 0);
        assert_eq!(json["migration"]["status"], "fresh_seed");
        assert_eq!(json["migration"]["counts"]["stories"], 2);

        // Quando director_enabled = false -> director_status = "disabled"
        let info_disabled = build_app_info(&portable, &migration_fresh, false, None);
        assert!(!info_disabled.dual_ai.director_enabled);
        assert_eq!(info_disabled.dual_ai.director_status, "disabled");

        // Quando migration.status = "migrated_v1" -> legacy_db_detected = true
        let migration_v1 = MigrationReport {
            status: "migrated_v1".to_string(),
            source_db: Some("project_master.db".to_string()),
            backup_path: Some(r"C:\AI-Chara-Play\data\backups\backup.db".to_string()),
            migrated_at: Some("2026-12-09T00:00:00Z".to_string()),
            counts: MigrationCounts::default(),
            message: "Migrazione completata.".to_string(),
        };
        let info_mig = build_app_info(&portable, &migration_v1, true, None);
        assert!(info_mig.legacy_db_detected);
        assert_eq!(info_mig.legacy_db_name.as_deref(), Some("project_master.db"));
    }

    #[test]
    fn hardware_detection_reports_valid_host_resources() {
        let hw = detect_hardware_info();
        assert!(hw.cpu_threads >= 1);
        assert!(!hw.os.is_empty());
        #[cfg(windows)]
        {
            assert!(hw.ram_total_mb > 0, "RAM totale attesa > 0 MiB su Windows");
            assert!(hw.ram_used_mb <= hw.ram_total_mb);
        }
    }

    #[test]
    fn system_explorer_path_is_absolute_and_prevents_relative_lookup() {
        assert_eq!(
            explorer_path_from_system_root(None),
            PathBuf::from(r"C:\Windows\explorer.exe")
        );
        assert_eq!(
            explorer_path_from_system_root(Some(OsString::from(""))),
            PathBuf::from(r"C:\Windows\explorer.exe")
        );
        assert_eq!(
            explorer_path_from_system_root(Some(OsString::from(r"D:\WinSys"))),
            PathBuf::from(r"D:\WinSys\explorer.exe")
        );

        #[cfg(windows)]
        {
            let resolved =
                resolve_system_explorer_path().expect("explorer.exe di sistema presente");
            assert!(resolved.is_absolute());
            assert!(resolved.is_file());
            assert_eq!(
                resolved.file_name().and_then(|n| n.to_str()),
                Some("explorer.exe")
            );
        }
    }

    #[test]
    fn chat_stream_event_serializes_is_regeneration_only_when_present() {
        let mut ev = crate::chat_service::make_chat_event("st1", "message_start");
        let json_none = serde_json::to_value(&ev).unwrap();
        assert!(json_none.get("is_regeneration").is_none());

        ev.is_regeneration = Some(true);
        let json_true = serde_json::to_value(&ev).unwrap();
        assert_eq!(json_true["is_regeneration"], true);
    }

    #[test]
    fn start_story_with_ai_sim_and_actor_not_ready_guards() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "ai_chara_play_cmd_test_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let paths = PortablePaths::from_root(tmp_dir.clone());
        paths.ensure_directories().expect("ensure directories");
        let (db, _) = DatabaseManager::open_and_migrate(&paths).expect("open db");
        let db = Arc::new(db);
        let orch = DualAIOrchestrator::new(paths.runtime_dir.clone(), Arc::clone(&db));

        let empty_story = db
            .create_story(StoryCreateInput {
                title: "Storia Vuota".to_string(),
                scenario_id: None,
                user_persona_id: None,
                active_character_ids: vec!["char_elena".to_string()],
            })
            .expect("create empty story");
        assert!(empty_story.messages.is_empty());

        // Real AI path when actor is not ready must return ACTOR_NOT_READY without mutating DB
        let real_err = prepare_real_start_story_with_ai(&db, &orch, &empty_story.id, None)
            .expect_err("must require ready actor");
        assert!(real_err.starts_with("ACTOR_NOT_READY:"));
        assert!(db
            .get_story(&empty_story.id)
            .expect("get story")
            .messages
            .is_empty());

        // Simulated path emits message_start -> token -> message_done and inserts 1 assistant message
        let mut events = Vec::new();
        let res = start_story_with_ai_sim_core(&db, &orch, &empty_story.id, None, |ev| {
            events.push(ev);
        })
        .expect("start simulated story");

        assert!(res.simulated);
        assert_eq!(res.story_id, empty_story.id);
        assert_eq!(res.speaker_id, "char_elena");
        assert_eq!(res.variant_index, 0);
        assert_eq!(res.variants_total, 1);
        let returned_story = res.story.expect("story returned");
        assert_eq!(returned_story.messages.len(), 1);
        let returned_msg = res.message.expect("message returned");
        assert_eq!(returned_msg.id, res.message_id);
        assert_eq!(returned_msg.role, "assistant");

        assert_eq!(events.len(), 3);
        assert_eq!(events[0].event, "message_start");
        assert_eq!(events[0].is_regeneration, Some(false));
        assert_eq!(events[1].event, "token");
        assert_eq!(events[2].event, "message_done");
        assert_eq!(events[2].is_regeneration, Some(false));

        // Second call on non-empty story must fail
        let second_err = start_story_with_ai_sim_core(&db, &orch, &empty_story.id, None, |_| {})
            .expect_err("must reject non-empty story");
        assert_eq!(
            second_err,
            "La storia è già iniziata: scrivi il prossimo turno o rigenera l'ultima risposta."
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
