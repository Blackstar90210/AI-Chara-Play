use crate::db::{new_id, DatabaseManager, InstalledModel};
use crate::portable::path_to_display_string;
pub use crate::portable::{browse_win32_file, browse_win32_file_with_owner, BrowseFileResult};
use crate::runtime_manager::{build_https_only_client, compute_eta_seconds};
use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

pub const GGUF_MAGIC: &[u8; 4] = b"GGUF";
pub const EVENT_MODEL_DOWNLOAD_PROGRESS: &str = "model_download_progress";
const DISK_SAFETY_MARGIN_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct CatalogModelSpec {
    pub id: &'static str,
    pub role: &'static str,
    pub name: &'static str,
    pub badge: &'static str,
    pub size_gb: f64,
    pub mem_estimated_mb: u64,
    pub filename: &'static str,
    pub download_url: &'static str,
    pub description: &'static str,
}

pub const RECOMMENDED_CATALOG: [CatalogModelSpec; 6] = [
    CatalogModelSpec {
        id: "nemomix-unleashed-12b-q5km",
        role: "actor",
        name: "NemoMix Unleashed 12B — Roleplay Uncensored (Q5_K_M)",
        badge: "Consigliato (Bilanciato)",
        size_gb: 8.13,
        mem_estimated_mb: 9938,
        filename: "NemoMix-Unleashed-12B-Q5_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/NemoMix-Unleashed-12B-GGUF/resolve/main/NemoMix-Unleashed-12B-Q5_K_M.gguf",
        description: "Modello roleplay uncensored su base Mistral Nemo: italiano naturale, ottimo ritmo narrativo e zero rifiuti in Modalità Esplicita (ampio margine nei 16 GB VRAM).",
    },
    CatalogModelSpec {
        id: "cydonia-24b-v41-q4ks",
        role: "actor",
        name: "Cydonia 24B v4.1 — Prosa Letteraria Uncensored (Q4_K_S)",
        badge: "Qualità letteraria alta",
        size_gb: 12.62,
        mem_estimated_mb: 14904,
        filename: "TheDrummer_Cydonia-24B-v4.1-Q4_K_S.gguf",
        download_url: "https://huggingface.co/bartowski/TheDrummer_Cydonia-24B-v4.1-GGUF/resolve/main/TheDrummer_Cydonia-24B-v4.1-Q4_K_S.gguf",
        description: "Modello letterario uncensored su base Mistral Small 24B: prosa ricca, sfumature psicologiche profonde e zero censure, calibrato per i 16 GB VRAM.",
    },
    CatalogModelSpec {
        id: "gemma3-12b-abliterated-q5km",
        role: "actor",
        name: "Gemma 3 12B Abliterated — Dialoghi Uncensored (Q5_K_M)",
        badge: "Scorrevole",
        size_gb: 7.87,
        mem_estimated_mb: 9647,
        filename: "mlabonne_gemma-3-12b-it-abliterated-Q5_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/mlabonne_gemma-3-12b-it-abliterated-GGUF/resolve/main/mlabonne_gemma-3-12b-it-abliterated-Q5_K_M.gguf",
        description: "Versione abliterated (senza censure) di Gemma 3 12B: molto espressivo nei dialoghi in italiano e nelle scene intimiste o passionali.",
    },
    CatalogModelSpec {
        id: "qwen25-7b-abliterated-regista-q4km",
        role: "director",
        name: "Qwen 2.5 7B Abliterated — Regista Semantico (Q4_K_M)",
        badge: "Consigliato Regista (32 GB RAM)",
        size_gb: 4.36,
        mem_estimated_mb: 5373,
        filename: "Qwen2.5-7B-Instruct-abliterated.Q4_K_M.gguf",
        download_url: "https://huggingface.co/mradermacher/Qwen2.5-7B-Instruct-abliterated-GGUF/resolve/main/Qwen2.5-7B-Instruct-abliterated.Q4_K_M.gguf",
        description: "Regista semantico uncensored ad alta comprensione di spazi, barriere visive e percezione in italiano (~5,4 GB RAM su CPU, zero impatto sui 16 GB VRAM).",
    },
    CatalogModelSpec {
        id: "qwen25-3b-abliterated-regista-q4km",
        role: "director",
        name: "Qwen 2.5 3B Abliterated — Regista Uncensored (Q4_K_M)",
        badge: "Leggero (Veloce)",
        size_gb: 1.8,
        mem_estimated_mb: 2537,
        filename: "Qwen2.5-3B-Instruct-abliterated.Q4_K_M.gguf",
        download_url: "https://huggingface.co/mradermacher/Qwen2.5-3B-Instruct-abliterated-GGUF/resolve/main/Qwen2.5-3B-Instruct-abliterated.Q4_K_M.gguf",
        description: "Regista uncensored leggero in RAM e veloce su CPU Ryzen 5800X: aggiorna memoria e Lorebook anche con scene esplicite senza toccare la GPU.",
    },
    CatalogModelSpec {
        id: "dolphin3-llama32-3b-regista-q4km",
        role: "director",
        name: "Dolphin 3.0 Llama 3.2 3B — Regista Uncensored (Q4_K_M)",
        badge: "Alternativa leggera",
        size_gb: 1.88,
        mem_estimated_mb: 2629,
        filename: "Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf",
        download_url: "https://huggingface.co/bartowski/Dolphin3.0-Llama3.2-3B-GGUF/resolve/main/Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf",
        description: "Modello Dolphin uncensored compatto in RAM: alternativa rapida per continuità narrativa e appunti di regia senza filtri.",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogModelView {
    pub id: String,
    pub role: String,
    pub name: String,
    pub badge: String,
    pub size_gb: f64,
    pub mem_estimated_mb: u64,
    pub description: String,
    pub status: String,
    pub file_path: Option<String>,
    pub source: String,
    pub in_models_dir: bool,
    pub download_progress: Option<u8>,
    pub job_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDownloadStartResult {
    pub job_id: String,
    pub model_id: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDownloadProgressEvent {
    pub job_id: String,
    pub model_id: String,
    pub percent: u8,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub speed_mb_s: f64,
    pub eta_seconds: Option<u64>,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelDownloadResult {
    pub cancelled: bool,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDeleteResult {
    pub deleted: bool,
    pub id: String,
    pub role: String,
    pub file_deleted: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
struct DownloadJobState {
    job_id: String,
    model_id: String,
    total_bytes: u64,
    downloaded_bytes: u64,
    percent: u8,
    speed_mb_s: f64,
    eta_seconds: Option<u64>,
    status: String, // "downloading" | "completed" | "error" | "cancelled"
    cancel_flag: Arc<AtomicBool>,
}

/// Verifica i primi 4 byte `GGUF` del file.
pub fn has_gguf_magic(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 4];
    file.read_exact(&mut header).is_ok() && &header == GGUF_MAGIC
}

/// Verifica rapida che il file esista, termini in `.gguf` e inizi con i 4 byte `GGUF`.
pub fn is_valid_gguf_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let has_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("gguf"))
        .unwrap_or(false);
    has_ext && has_gguf_magic(path)
}

/// Stima conservativa della VRAM/RAM necessaria (peso file + KV cache base).
pub fn estimate_memory_mb_from_bytes(size_bytes: u64, role: &str) -> u64 {
    let base_mb = size_bytes / (1024 * 1024);
    let overhead = if role == "actor" { 950 } else { 550 };
    (((base_mb as f64) * 1.08) as u64 + overhead).max(512)
}

pub fn find_catalog_spec(model_id: &str) -> Option<&'static CatalogModelSpec> {
    RECOMMENDED_CATALOG.iter().find(|m| m.id == model_id)
}

pub fn validate_catalog_model_spec(spec: &CatalogModelSpec) -> Result<(), String> {
    if !spec.download_url.starts_with("https://huggingface.co/") {
        return Err("Origine download modello non autorizzata (ammesso solo https://huggingface.co/).".to_string());
    }
    if spec.filename.is_empty()
        || spec.filename.contains('/')
        || spec.filename.contains('\\')
        || spec.filename.contains("..")
        || !spec.filename.to_lowercase().ends_with(".gguf")
    {
        return Err("Nome file modello nel catalogo non valido.".to_string());
    }
    Ok(())
}

#[cfg(windows)]
pub fn available_disk_bytes(dir: &Path) -> Result<u64, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let display = path_to_display_string(dir);
    let wide: Vec<u16> = OsStr::new(&display)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_bytes_available: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_bytes_available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err("Impossibile verificare lo spazio libero su disco.".to_string());
    }
    Ok(free_bytes_available)
}

#[cfg(not(windows))]
pub fn available_disk_bytes(_dir: &Path) -> Result<u64, String> {
    Ok(u64::MAX / 2)
}

pub fn open_gguf_file_dialog(owner_hwnd: isize) -> Result<BrowseFileResult, String> {
    browse_win32_file_with_owner(
        owner_hwnd,
        "Seleziona un modello AI (.gguf)",
        &[("Modelli GGUF (*.gguf)", "*.gguf")],
    )
}

pub struct ModelManager {
    models_dir: PathBuf,
    db: Arc<DatabaseManager>,
    jobs: Arc<Mutex<HashMap<String, DownloadJobState>>>,
}

impl ModelManager {
    pub fn new(models_dir: PathBuf, db: Arc<DatabaseManager>) -> Self {
        let _ = fs::create_dir_all(&models_dir);
        Self {
            models_dir,
            db,
            jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    fn is_inside_models_dir(&self, file_path: &Path) -> bool {
        let Ok(meta) = fs::symlink_metadata(file_path) else {
            return false;
        };
        if meta.file_type().is_symlink() {
            return false;
        }
        let Ok(canonical_dir) = fs::canonicalize(&self.models_dir) else {
            return false;
        };
        let Ok(canonical_file) = fs::canonicalize(file_path) else {
            return false;
        };
        canonical_file != canonical_dir && canonical_file.starts_with(&canonical_dir)
    }

    /// Scansiona `models/*.gguf` validi evitando duplicati per percorso canonico.
    pub fn scan_models_directory(&self) -> Result<(), String> {
        fs::create_dir_all(&self.models_dir)
            .map_err(|e| format!("Impossibile creare la cartella models/: {e}"))?;

        let existing = self.db.list_installed_models()?;
        let mut known_paths: HashSet<PathBuf> = HashSet::new();
        for m in existing {
            if !m.file_path.trim().is_empty() {
                if let Ok(canon) = fs::canonicalize(&m.file_path) {
                    known_paths.insert(canon);
                } else {
                    known_paths.insert(PathBuf::from(&m.file_path));
                }
            }
        }

        let entries = fs::read_dir(&self.models_dir)
            .map_err(|e| format!("Impossibile leggere la cartella models/: {e}"))?;

        for entry_res in entries {
            let Ok(entry) = entry_res else {
                continue;
            };
            let path = entry.path();
            if !is_valid_gguf_file(&path) {
                continue;
            }
            let Ok(canonical) = fs::canonicalize(&path) else {
                continue;
            };
            if !known_paths.insert(canonical.clone()) {
                continue;
            }

            let size_bytes = fs::metadata(&canonical).map(|m| m.len()).unwrap_or(0);
            let file_name_low = canonical
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();

            let display_path = path_to_display_string(&canonical);

            if let Some(spec) = RECOMMENDED_CATALOG
                .iter()
                .find(|c| c.filename.eq_ignore_ascii_case(&file_name_low))
            {
                self.db.upsert_installed_model(
                    spec.id,
                    spec.role,
                    spec.name,
                    &display_path,
                    size_bytes,
                    spec.mem_estimated_mb,
                    "catalog",
                )?;
            } else {
                let stem = canonical
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("modello")
                    .to_string();
                let role = if size_bytes < 3_500_000_000 {
                    "director"
                } else {
                    "actor"
                };
                let model_id = format!("local_{}", stem.to_lowercase());
                let mem_est = estimate_memory_mb_from_bytes(size_bytes, role);
                self.db.upsert_installed_model(
                    &model_id,
                    role,
                    &stem,
                    &display_path,
                    size_bytes,
                    mem_est,
                    "local",
                )?;
            }
        }

        Ok(())
    }

    pub fn get_catalog_view(&self) -> Result<Vec<CatalogModelView>, String> {
        self.scan_models_directory()?;

        let installed_list = self.db.list_installed_models()?;
        let installed: HashMap<String, InstalledModel> = installed_list
            .into_iter()
            .filter(|m| Path::new(&m.file_path).is_file())
            .map(|m| (m.id.clone(), m))
            .collect();

        let active_downloads: HashMap<String, DownloadJobState> = self
            .jobs
            .lock()
            .map_err(|_| "Errore interno lock download modelli.".to_string())?
            .values()
            .filter(|j| j.status == "downloading")
            .map(|j| (j.model_id.clone(), j.clone()))
            .collect();

        let mut result = Vec::new();
        let mut seen_ids = HashSet::new();

        for entry in RECOMMENDED_CATALOG.iter() {
            seen_ids.insert(entry.id.to_string());
            let inst = installed.get(entry.id);
            let dl = active_downloads.get(entry.id);

            let status = if dl.is_some() {
                "downloading"
            } else if inst.map(|m| m.is_active).unwrap_or(false) {
                "active"
            } else if inst.is_some() {
                "installed"
            } else {
                "not_installed"
            };

            result.push(CatalogModelView {
                id: entry.id.to_string(),
                role: entry.role.to_string(),
                name: entry.name.to_string(),
                badge: entry.badge.to_string(),
                size_gb: entry.size_gb,
                mem_estimated_mb: entry.mem_estimated_mb,
                description: entry.description.to_string(),
                status: status.to_string(),
                file_path: inst.map(|m| m.file_path.clone()),
                source: inst
                    .map(|m| m.source.clone())
                    .unwrap_or_else(|| "catalog".to_string()),
                in_models_dir: inst
                    .map(|m| self.is_inside_models_dir(Path::new(&m.file_path)))
                    .unwrap_or(false),
                download_progress: dl.map(|d| d.percent),
                job_id: dl.map(|d| d.job_id.clone()),
            });
        }

        for (mid, inst) in installed {
            if seen_ids.contains(&mid) {
                continue;
            }
            let size_gb = ((inst.size_bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 100.0).round()
                / 100.0;
            result.push(CatalogModelView {
                id: mid,
                role: inst.role,
                name: inst.name,
                badge: "Importato dal PC".to_string(),
                size_gb,
                mem_estimated_mb: inst.mem_estimated_mb,
                description: "File .gguf locale registrato dal tuo computer.".to_string(),
                status: if inst.is_active {
                    "active".to_string()
                } else {
                    "installed".to_string()
                },
                in_models_dir: self.is_inside_models_dir(Path::new(&inst.file_path)),
                file_path: Some(inst.file_path),
                source: inst.source,
                download_progress: None,
                job_id: None,
            });
        }

        Ok(result)
    }

    pub fn import_local_model(
        &self,
        file_path: &str,
        role: &str,
        display_name: Option<&str>,
    ) -> Result<InstalledModel, String> {
        if role != "actor" && role != "director" {
            return Err("Il ruolo del modello deve essere 'actor' oppure 'director'.".to_string());
        }

        let trimmed = file_path.trim();
        if trimmed.is_empty() {
            return Err("Seleziona un percorso file .gguf valido.".to_string());
        }

        let raw_path = Path::new(trimmed);
        if !raw_path.is_file() {
            return Err(format!("Il file selezionato non esiste: {trimmed}"));
        }
        let canonical = fs::canonicalize(raw_path)
            .map_err(|e| format!("Impossibile verificare il percorso del file: {e}"))?;
        if !is_valid_gguf_file(&canonical) {
            return Err(
                "Il file scelto non è un modello .gguf valido (intestazione GGUF non trovata)."
                    .to_string(),
            );
        }

        let size_bytes = fs::metadata(&canonical)
            .map_err(|e| format!("Impossibile leggere la dimensione del file: {e}"))?
            .len();

        let fallback_name = canonical
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Modello Locale")
            .to_string();
        let name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or(fallback_name);

        let model_id = new_id("local");
        let mem_est = estimate_memory_mb_from_bytes(size_bytes, role);
        let display_path = path_to_display_string(&canonical);

        self.db.upsert_installed_model(
            &model_id,
            role,
            &name,
            &display_path,
            size_bytes,
            mem_est,
            "local",
        )
    }

    pub fn delete_model(&self, model_id: &str) -> Result<ModelDeleteResult, String> {
        {
            let guard = self
                .jobs
                .lock()
                .map_err(|_| "Errore interno lock download modelli.".to_string())?;
            if guard
                .values()
                .any(|j| j.model_id == model_id && j.status == "downloading")
            {
                return Err(
                    "Impossibile eliminare mentre il download del modello è in corso.".to_string(),
                );
            }
        }

        let existing = self
            .db
            .get_installed_model(model_id)?
            .ok_or_else(|| "Modello non trovato tra quelli installati.".to_string())?;

        let file_path = Path::new(&existing.file_path);
        let mut file_deleted = false;
        let canonical_dir = fs::canonicalize(&self.models_dir)
            .map_err(|e| format!("Impossibile verificare la cartella models/: {e}"))?;

        if self.is_inside_models_dir(file_path) && file_path.is_file() {
            let canonical_file = fs::canonicalize(file_path)
                .map_err(|e| format!("Impossibile verificare il file del modello: {e}"))?;
            if canonical_file != canonical_dir && canonical_file.starts_with(&canonical_dir) {
                fs::remove_file(&canonical_file)
                    .map_err(|e| format!("Impossibile eliminare il file del modello: {e}"))?;
                file_deleted = true;
            }
        }

        if let Some(fname) = file_path.file_name().and_then(|n| n.to_str()) {
            let part_path = file_path.with_file_name(format!("{fname}.part"));
            if self.is_inside_models_dir(&part_path) && part_path.is_file() {
                let canonical_part = fs::canonicalize(&part_path)
                    .map_err(|e| format!("Impossibile verificare il file .part del modello: {e}"))?;
                if canonical_part != canonical_dir && canonical_part.starts_with(&canonical_dir) {
                    fs::remove_file(&canonical_part).map_err(|e| {
                        format!("Impossibile eliminare il file residuo .part del modello: {e}")
                    })?;
                    file_deleted = true;
                }
            }
        }

        self.db.delete_installed_model(model_id)?;

        let message = if file_deleted {
            format!(
                "Modello «{}» eliminato dal disco (spazio liberato).",
                existing.name
            )
        } else {
            format!(
                "Modello «{}» rimosso dall'elenco (il file originale sul PC non è stato cancellato).",
                existing.name
            )
        };

        Ok(ModelDeleteResult {
            deleted: true,
            id: model_id.to_string(),
            role: existing.role,
            file_deleted,
            message,
        })
    }

    pub fn download_model(
        &self,
        app_handle: AppHandle,
        model_id: &str,
    ) -> Result<ModelDownloadStartResult, String> {
        let spec = find_catalog_spec(model_id)
            .ok_or_else(|| "Modello non presente nel catalogo consigliato.".to_string())?;

        fs::create_dir_all(&self.models_dir)
            .map_err(|e| format!("Impossibile preparare la cartella models/: {e}"))?;

        {
            let guard = self
                .jobs
                .lock()
                .map_err(|_| "Errore interno lock download modelli.".to_string())?;
            if let Some(existing) = guard
                .values()
                .find(|j| j.model_id == model_id && j.status == "downloading")
            {
                return Ok(ModelDownloadStartResult {
                    job_id: existing.job_id.clone(),
                    model_id: existing.model_id.clone(),
                    total_bytes: existing.total_bytes,
                });
            }
        }

        let expected_bytes = (spec.size_gb * 1024.0 * 1024.0 * 1024.0) as u64;
        let required_bytes = expected_bytes.saturating_add(DISK_SAFETY_MARGIN_BYTES);
        let free_bytes = available_disk_bytes(&self.models_dir)?;
        if free_bytes < required_bytes {
            let needed_gb = required_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            return Err(format!(
                "Spazio su disco insufficiente nella cartella models/: servono almeno {needed_gb:.1} GB liberi, disponibili {avail_gb:.1} GB."
            ));
        }

        let job_id = format!("dl_{}", Utc::now().timestamp_millis());
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let job = DownloadJobState {
            job_id: job_id.clone(),
            model_id: spec.id.to_string(),
            total_bytes: expected_bytes,
            downloaded_bytes: 0,
            percent: 0,
            speed_mb_s: 0.0,
            eta_seconds: None,
            status: "downloading".to_string(),
            cancel_flag: Arc::clone(&cancel_flag),
        };

        {
            let mut guard = self
                .jobs
                .lock()
                .map_err(|_| "Errore interno lock download modelli.".to_string())?;
            guard.insert(job_id.clone(), job.clone());
        }

        emit_model_download_progress(&app_handle, &job, "Avvio download modello...");

        let jobs_arc = Arc::clone(&self.jobs);
        let models_dir = self.models_dir.clone();
        let db = Arc::clone(&self.db);
        let job_id_clone = job_id.clone();

        tauri::async_runtime::spawn(async move {
            run_model_download_worker(
                app_handle,
                jobs_arc,
                models_dir,
                db,
                job_id_clone,
                spec,
                cancel_flag,
            )
            .await;
        });

        Ok(ModelDownloadStartResult {
            job_id,
            model_id: spec.id.to_string(),
            total_bytes: expected_bytes,
        })
    }

    pub fn cancel_download(&self, job_id: &str) -> CancelDownloadResult {
        let cancelled = if let Ok(guard) = self.jobs.lock() {
            if let Some(job) = guard.get(job_id) {
                if job.status == "downloading" {
                    job.cancel_flag.store(true, Ordering::SeqCst);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        CancelDownloadResult {
            cancelled,
            job_id: job_id.to_string(),
        }
    }
}

fn emit_model_download_progress(app_handle: &AppHandle, job: &DownloadJobState, message: &str) {
    let payload = ModelDownloadProgressEvent {
        job_id: job.job_id.clone(),
        model_id: job.model_id.clone(),
        percent: job.percent,
        downloaded_mb: ((job.downloaded_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0,
        total_mb: ((job.total_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0,
        speed_mb_s: job.speed_mb_s,
        eta_seconds: job.eta_seconds,
        status: job.status.clone(),
        message: message.to_string(),
    };
    let _ = app_handle.emit(EVENT_MODEL_DOWNLOAD_PROGRESS, payload);
}

async fn run_model_download_worker(
    app_handle: AppHandle,
    jobs: Arc<Mutex<HashMap<String, DownloadJobState>>>,
    models_dir: PathBuf,
    db: Arc<DatabaseManager>,
    job_id: String,
    spec: &'static CatalogModelSpec,
    cancel_flag: Arc<AtomicBool>,
) {
    let dest = models_dir.join(spec.filename);
    let part = models_dir.join(format!("{}.part", spec.filename));
    let started_at = Instant::now();

    let res: Result<bool, String> = async {
        validate_catalog_model_spec(spec)?;

        let client = build_https_only_client(None)?;
        let resp = client
            .get(spec.download_url)
            .send()
            .await
            .map_err(|e| format!("Errore di rete durante il download: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Il server ha risposto con stato HTTP {}.",
                resp.status()
            ));
        }

        let content_len = resp.content_length().unwrap_or(0);
        if content_len > 0 {
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.total_bytes = content_len;
                }
            }
        }

        let mut out = tokio::fs::File::create(&part)
            .await
            .map_err(|e| format!("Impossibile creare file temporaneo .part: {e}"))?;

        let mut stream = resp.bytes_stream();
        let mut last_emit = Instant::now();
        let mut downloaded_bytes: u64 = 0;

        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::SeqCst) {
                drop(out);
                let _ = fs::remove_file(&part);
                return Ok(true); // cancelled
            }

            let chunk = chunk_res.map_err(|e| format!("Errore lettura dati modello: {e}"))?;
            out.write_all(&chunk)
                .await
                .map_err(|e| format!("Errore scrittura file modello: {e}"))?;

            downloaded_bytes += chunk.len() as u64;
            let raw_elapsed = started_at.elapsed().as_secs_f64();
            let elapsed = raw_elapsed.max(0.1);
            let speed = ((downloaded_bytes as f64) / (1024.0 * 1024.0) / elapsed * 10.0).round()
                / 10.0;

            let maybe_snapshot = if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.downloaded_bytes = downloaded_bytes;
                    j.speed_mb_s = speed;
                    j.eta_seconds = compute_eta_seconds(downloaded_bytes, j.total_bytes, raw_elapsed);
                    if j.total_bytes > 0 {
                        let pct = ((downloaded_bytes as f64 / j.total_bytes as f64) * 100.0)
                            .floor() as u8;
                        j.percent = pct.min(99);
                    }
                    Some(j.clone())
                } else {
                    None
                }
            } else {
                None
            };

            if last_emit.elapsed() >= Duration::from_millis(300) {
                if let Some(ref snap) = maybe_snapshot {
                    emit_model_download_progress(
                        &app_handle,
                        snap,
                        &format!("Scaricamento {} ({}%)", spec.name, snap.percent),
                    );
                }
                last_emit = Instant::now();
            }
        }

        out.flush()
            .await
            .map_err(|e| format!("Errore salvataggio file modello: {e}"))?;
        drop(out);

        if cancel_flag.load(Ordering::SeqCst) {
            let _ = fs::remove_file(&part);
            return Ok(true);
        }

        if !has_gguf_magic(&part) {
            let _ = fs::remove_file(&part);
            return Err("Il file scaricato non è un modello GGUF valido (intestazione GGUF assente).".to_string());
        }

        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&part, &dest)
            .map_err(|e| format!("Impossibile completare il salvataggio del modello: {e}"))?;

        let canonical_dest = fs::canonicalize(&dest)
            .map_err(|e| format!("Impossibile verificare il percorso del modello: {e}"))?;
        let final_size = fs::metadata(&canonical_dest).map(|m| m.len()).unwrap_or(downloaded_bytes);
        let display_path = path_to_display_string(&canonical_dest);

        db.upsert_installed_model(
            spec.id,
            spec.role,
            spec.name,
            &display_path,
            final_size,
            spec.mem_estimated_mb,
            "catalog",
        )?;

        Ok(false)
    }
    .await;

    match res {
        Ok(true) => {
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.eta_seconds = None;
                    j.status = "cancelled".to_string();
                    emit_model_download_progress(&app_handle, j, "Download annullato dall'utente.");
                }
            }
        }
        Ok(false) => {
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.percent = 100;
                    j.eta_seconds = Some(0);
                    j.status = "completed".to_string();
                    emit_model_download_progress(
                        &app_handle,
                        j,
                        &format!("Modello «{}» scaricato e pronto.", spec.name),
                    );
                }
            }
        }
        Err(err) => {
            let _ = fs::remove_file(&part);
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.eta_seconds = None;
                    j.status = "error".to_string();
                    emit_model_download_progress(
                        &app_handle,
                        j,
                        &format!("Download non riuscito: {err}"),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{configure_connection, init_schema_conn, seed_if_empty_conn};
    use rusqlite::Connection;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn setup_models_test(label: &str) -> (PathBuf, Arc<DatabaseManager>, ModelManager) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "ai_chara_play_mm_test_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        let models_dir = root.join("models");
        fs::create_dir_all(&models_dir).unwrap();

        let mut conn = Connection::open_in_memory().unwrap();
        configure_connection(&conn).unwrap();
        init_schema_conn(&conn).unwrap();
        seed_if_empty_conn(&mut conn).unwrap();
        let db = Arc::new(DatabaseManager::from_connection(conn));
        let mgr = ModelManager::new(models_dir, Arc::clone(&db));
        (root, db, mgr)
    }

    fn write_dummy_gguf(path: &Path, body: &[u8]) {
        let mut f = File::create(path).unwrap();
        f.write_all(b"GGUF").unwrap();
        f.write_all(body).unwrap();
    }

    #[test]
    fn catalog_matches_expected_six_models_with_7b_director() {
        assert_eq!(RECOMMENDED_CATALOG.len(), 6);
        let ids: Vec<&str> = RECOMMENDED_CATALOG.iter().map(|m| m.id).collect();
        assert_eq!(
            ids,
            vec![
                "nemomix-unleashed-12b-q5km",
                "cydonia-24b-v41-q4ks",
                "gemma3-12b-abliterated-q5km",
                "qwen25-7b-abliterated-regista-q4km",
                "qwen25-3b-abliterated-regista-q4km",
                "dolphin3-llama32-3b-regista-q4km",
            ]
        );
        assert_eq!(RECOMMENDED_CATALOG[0].role, "actor");
        assert_eq!(RECOMMENDED_CATALOG[3].role, "director");
        assert_eq!(RECOMMENDED_CATALOG[4].role, "director");
        assert_eq!(RECOMMENDED_CATALOG[5].role, "director");
        for spec in &RECOMMENDED_CATALOG {
            validate_catalog_model_spec(spec).expect("catalog spec url & filename valid");
        }
    }

    #[test]
    fn validates_gguf_header_and_extension() {
        let (root, _db, _mgr) = setup_models_test("valid_gguf");
        let valid = root.join("ok.gguf");
        let bad_magic = root.join("bad.gguf");
        let bad_ext = root.join("ok.bin");

        write_dummy_gguf(&valid, b"123456");
        fs::write(&bad_magic, b"NOTG1234").unwrap();
        write_dummy_gguf(&bad_ext, b"123456");

        assert!(is_valid_gguf_file(&valid));
        assert!(!is_valid_gguf_file(&bad_magic));
        assert!(!is_valid_gguf_file(&bad_ext));
        assert!(!is_valid_gguf_file(&root));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scans_models_dir_without_duplicates_and_builds_catalog_view() {
        let (root, db, mgr) = setup_models_test("scan");
        let cat_file = mgr.models_dir().join("NemoMix-Unleashed-12B-Q5_K_M.gguf");
        let local_file = mgr.models_dir().join("mio_modello.gguf");
        let invalid_file = mgr.models_dir().join("corrotto.gguf");

        write_dummy_gguf(&cat_file, b"payload_cat");
        write_dummy_gguf(&local_file, b"payload_loc");
        fs::write(&invalid_file, b"ZIP_NOT_GGUF").unwrap();

        mgr.scan_models_directory().expect("first scan");
        mgr.scan_models_directory().expect("second scan idempotent");

        let installed = db.list_installed_models().unwrap();
        assert_eq!(installed.len(), 2);

        db.set_active_model("nemomix-unleashed-12b-q5km", "actor")
            .unwrap();
        let view = mgr.get_catalog_view().unwrap();
        // 6 catalog entries + 1 local custom entry
        assert_eq!(view.len(), 7);

        let nemo = view
            .iter()
            .find(|v| v.id == "nemomix-unleashed-12b-q5km")
            .unwrap();
        assert_eq!(nemo.status, "active");
        assert!(nemo.in_models_dir);

        let cydonia = view.iter().find(|v| v.id == "cydonia-24b-v41-q4ks").unwrap();
        assert_eq!(cydonia.status, "not_installed");
        assert!(!cydonia.in_models_dir);

        let custom = view.iter().find(|v| v.source == "local").unwrap();
        assert_eq!(custom.status, "installed");
        assert_eq!(custom.badge, "Importato dal PC");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn import_and_delete_respects_models_dir_boundary() {
        let (root, _db, mgr) = setup_models_test("import_del");
        let outside_dir = root.join("outside");
        fs::create_dir_all(&outside_dir).unwrap();

        let outside_gguf = outside_dir.join("esterno.gguf");
        write_dummy_gguf(&outside_gguf, b"external_bytes");

        let inside_gguf = mgr.models_dir().join("interno.gguf");
        write_dummy_gguf(&inside_gguf, b"internal_bytes");

        // Import external model -> delete must remove DB record ONLY, keeping original file on disk
        let ext_rec = mgr
            .import_local_model(&outside_gguf.to_string_lossy(), "actor", Some("Esterno"))
            .expect("import external");
        let del_ext = mgr.delete_model(&ext_rec.id).expect("delete external");
        assert!(!del_ext.file_deleted);
        assert!(outside_gguf.is_file(), "external file must not be deleted");

        // Import internal model -> delete must remove file inside models_dir
        let int_rec = mgr
            .import_local_model(&inside_gguf.to_string_lossy(), "director", None)
            .expect("import internal");
        let del_int = mgr.delete_model(&int_rec.id).expect("delete internal");
        assert!(del_int.file_deleted);
        assert!(!inside_gguf.exists(), "internal file should be deleted");

        // Rejects invalid role or non-GGUF file
        let bad_file = outside_dir.join("fake.gguf");
        fs::write(&bad_file, b"FAKE123").unwrap();
        assert!(mgr
            .import_local_model(&bad_file.to_string_lossy(), "actor", None)
            .is_err());
        assert!(mgr
            .import_local_model(&outside_gguf.to_string_lossy(), "invalid_role", None)
            .is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cancel_download_sets_atomic_flag_for_active_job() {
        let (root, _db, mgr) = setup_models_test("cancel");
        let flag = Arc::new(AtomicBool::new(false));
        {
            let mut guard = mgr.jobs.lock().unwrap();
            guard.insert(
                "dl_test_1".to_string(),
                DownloadJobState {
                    job_id: "dl_test_1".to_string(),
                    model_id: "nemomix-unleashed-12b-q5km".to_string(),
                    total_bytes: 1000,
                    downloaded_bytes: 100,
                    percent: 10,
                    speed_mb_s: 5.0,
                    eta_seconds: Some(12),
                    status: "downloading".to_string(),
                    cancel_flag: Arc::clone(&flag),
                },
            );
        }

        let res = mgr.cancel_download("dl_test_1");
        assert!(res.cancelled);
        assert!(flag.load(Ordering::SeqCst));

        let missing = mgr.cancel_download("dl_unknown");
        assert!(!missing.cancelled);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_model_removes_gguf_and_residual_part_inside_models_dir() {
        let (root, _db, mgr) = setup_models_test("del_part");
        let inside_gguf = mgr.models_dir().join("cleanup_test.gguf");
        let inside_part = mgr.models_dir().join("cleanup_test.gguf.part");
        write_dummy_gguf(&inside_gguf, b"gguf_data");
        fs::write(&inside_part, b"part_data").unwrap();

        let rec = mgr
            .import_local_model(&inside_gguf.to_string_lossy(), "actor", Some("Cleanup"))
            .expect("import");
        let del = mgr.delete_model(&rec.id).expect("delete");
        assert!(del.deleted);
        assert!(del.file_deleted);
        assert!(!inside_gguf.exists());
        assert!(!inside_part.exists(), "il file residuo .part deve essere eliminato");

        // File esterni con omonimo .part non devono mai essere toccati
        let outside_dir = root.join("outside");
        fs::create_dir_all(&outside_dir).unwrap();
        let ext_gguf = outside_dir.join("ext.gguf");
        let ext_part = outside_dir.join("ext.gguf.part");
        write_dummy_gguf(&ext_gguf, b"ext");
        fs::write(&ext_part, b"ext_part").unwrap();

        let ext_rec = mgr
            .import_local_model(&ext_gguf.to_string_lossy(), "director", None)
            .expect("import ext");
        let del_ext = mgr.delete_model(&ext_rec.id).expect("delete ext");
        assert!(!del_ext.file_deleted);
        assert!(ext_gguf.is_file());
        assert!(ext_part.is_file());

        let _ = fs::remove_dir_all(&root);
    }
}
