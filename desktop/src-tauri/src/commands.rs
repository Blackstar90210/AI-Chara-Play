use crate::portable::{path_to_display_string, PortableFolderKind, PortablePaths};
use serde::Serialize;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use tauri::{State, WebviewWindow};

pub const APP_NAME: &str = "AI Chara-Play";
pub const APP_PHASE: &str = "Fase 1 — Scheletro Nativo Portatile";
pub const RUNTIME_MODE: &str = "tauri-native-portable";

/// Stato applicativo condiviso tra i comandi IPC Tauri.
pub struct AppState {
    pub portable: PortablePaths,
}

impl AppState {
    pub fn new(portable: PortablePaths) -> Self {
        Self { portable }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppPathsInfo {
    pub data_dir: String,
    pub models_dir: String,
    pub runtime_dir: String,
    pub webview_data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub cpu_threads: usize,
    pub ram_total_mb: u64,
    pub os: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DualAiInfo {
    pub actor_status: String,
    pub actor_device: String,
    pub director_enabled: bool,
    pub director_status: String,
    pub director_device: String,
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
}

#[cfg(windows)]
fn detect_total_ram_mb() -> u64 {
    use std::mem;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status: MEMORYSTATUSEX = unsafe { mem::zeroed() };
    status.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;

    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 {
        status.ullTotalPhys / (1024 * 1024)
    } else {
        0
    }
}

#[cfg(not(windows))]
fn detect_total_ram_mb() -> u64 {
    0
}

pub fn detect_hardware_info() -> HardwareInfo {
    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let os_label = match std::env::consts::OS {
        "windows" => format!("Windows {}", std::env::consts::ARCH),
        other => format!("{other} {}", std::env::consts::ARCH),
    };

    HardwareInfo {
        cpu_threads,
        ram_total_mb: detect_total_ram_mb(),
        os: os_label,
    }
}

pub fn build_app_info(portable: &PortablePaths) -> AppInfo {
    let legacy = portable.detect_legacy_db();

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
        },
        legacy_db_detected: legacy.detected,
        legacy_db_name: legacy.file_name,
        hardware: detect_hardware_info(),
        dual_ai: DualAiInfo {
            actor_status: "standby".to_string(),
            actor_device: "GPU CUDA (16 GB VRAM)".to_string(),
            director_enabled: true,
            director_status: "standby".to_string(),
            director_device: "CPU + RAM (32 GB RAM)".to_string(),
        },
    }
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    Ok(build_app_info(&state.portable))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn app_info_matches_contract_v2_schema() {
        let portable = PortablePaths::from_root(PathBuf::from(r"C:\AI-Chara-Play"));
        let info = build_app_info(&portable);
        let json = serde_json::to_value(&info).expect("serializzazione JSON valida");

        assert_eq!(json["app_name"], "AI Chara-Play");
        assert_eq!(json["version"], "2.0.0-alpha.1");
        assert_eq!(json["runtime_mode"], "tauri-native-portable");
        assert!(json["phase"].is_string());
        assert_eq!(json["portable_root"], r"C:\AI-Chara-Play");
        assert_eq!(json["paths"]["data_dir"], r"C:\AI-Chara-Play\data");
        assert_eq!(json["paths"]["models_dir"], r"C:\AI-Chara-Play\models");
        assert_eq!(json["paths"]["runtime_dir"], r"C:\AI-Chara-Play\runtime");
        assert_eq!(
            json["paths"]["webview_data_dir"],
            r"C:\AI-Chara-Play\data\webview2"
        );
        assert!(json["legacy_db_detected"].is_boolean());
        assert!(json["legacy_db_name"].is_null() || json["legacy_db_name"].is_string());
        assert!(json["hardware"]["cpu_threads"].as_u64().unwrap_or(0) >= 1);
        assert!(json["hardware"]["os"].is_string());
        assert_eq!(json["dual_ai"]["actor_status"], "standby");
        assert_eq!(json["dual_ai"]["actor_device"], "GPU CUDA (16 GB VRAM)");
        assert_eq!(json["dual_ai"]["director_enabled"], true);
        assert_eq!(json["dual_ai"]["director_status"], "standby");
        assert_eq!(json["dual_ai"]["director_device"], "CPU + RAM (32 GB RAM)");
    }

    #[test]
    fn hardware_detection_reports_valid_host_resources() {
        let hw = detect_hardware_info();
        assert!(hw.cpu_threads >= 1);
        assert!(!hw.os.is_empty());
        #[cfg(windows)]
        assert!(hw.ram_total_mb > 0, "RAM totale attesa > 0 MiB su Windows");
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
}
