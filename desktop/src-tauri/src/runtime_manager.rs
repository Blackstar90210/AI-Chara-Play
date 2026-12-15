use crate::model_manager::available_disk_bytes;
use crate::portable::path_to_display_string;
use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use zip::ZipArchive;

pub const LLAMA_RELEASES_API: &str =
    "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=15";
pub const ALLOWED_LLAMA_URL_PREFIX: &str = "https://github.com/ggml-org/llama.cpp/";
pub const EVENT_RUNTIME_INSTALL_PROGRESS: &str = "runtime_install_progress";
pub const MIN_RUNTIME_FREE_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_RUNTIME_UNCOMPRESSED_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeStatus {
    pub status: String,
    pub message: String,
    pub cuda_ready: bool,
    pub cpu_ready: bool,
    pub cuda_path: Option<String>,
    pub cpu_path: Option<String>,
    pub active_job_id: Option<String>,
    pub install_percent: u8,
    pub eta_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeUninstallResult {
    pub uninstalled: bool,
    pub removed_entries: usize,
    pub message: String,
    pub runtime_status: RuntimeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInstallStartResult {
    pub job_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInstallProgressEvent {
    pub job_id: String,
    pub status: String,
    pub percent: u8,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub speed_mb_s: f64,
    pub eta_seconds: Option<u64>,
    pub message: String,
    pub release_tag: String,
}

#[derive(Debug, Clone)]
pub struct SelectedReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct SelectedReleaseAssets {
    pub tag: String,
    pub cpu: Option<SelectedReleaseAsset>,
    pub cuda: Option<SelectedReleaseAsset>,
    pub cudart: Option<SelectedReleaseAsset>,
}

#[derive(Debug, Clone)]
struct RuntimeInstallJob {
    job_id: String,
    status: String, // "running" | "completed" | "error"
    percent: u8,
    downloaded_mb: f64,
    total_mb: f64,
    speed_mb_s: f64,
    eta_seconds: Option<u64>,
    step_message: String,
    release_tag: String,
}

#[derive(Debug, Clone, Copy)]
struct RuntimeTransferMetrics {
    downloaded_mb: f64,
    total_mb: f64,
    speed_mb_s: f64,
    eta_seconds: Option<u64>,
}

/// Calcola il tempo stimato rimanente in secondi (ETA) oltre una soglia minima anti-oscillazione.
pub fn compute_eta_seconds(
    downloaded_bytes: u64,
    total_bytes: u64,
    elapsed_secs: f64,
) -> Option<u64> {
    if elapsed_secs.is_finite()
        && elapsed_secs >= 1.0
        && downloaded_bytes >= 512 * 1024
        && total_bytes > downloaded_bytes
    {
        let speed = downloaded_bytes as f64 / elapsed_secs;
        if speed > 1024.0 {
            Some(((total_bytes - downloaded_bytes) as f64 / speed).ceil() as u64)
        } else {
            None
        }
    } else {
        None
    }
}

fn bytes_to_mb_tenths(bytes: u64) -> f64 {
    ((bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0
}

/// Cerca il binario `llama-server.exe` in `runtime/cuda/` (actor) o `runtime/cpu/` (director)
/// con fallback su `runtime/llama-server.exe`.
pub fn find_llama_server_binary(runtime_dir: &Path, role: &str) -> Option<PathBuf> {
    let subfolder = if role == "actor" || role == "vision" {
        "cuda"
    } else {
        "cpu"
    };
    let exe_names = ["llama-server.exe", "llama-server"];

    for name in exe_names {
        let sub_candidate = runtime_dir.join(subfolder).join(name);
        if sub_candidate.is_file() {
            return Some(sub_candidate);
        }
    }

    for name in exe_names {
        let root_candidate = runtime_dir.join(name);
        if root_candidate.is_file() {
            return Some(root_candidate);
        }
    }

    None
}

pub fn build_https_only_client(timeout: Option<Duration>) -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.url().scheme() != "https" {
            return attempt.error("Redirect verso protocollo non HTTPS bloccato per sicurezza.");
        }
        if attempt.previous().len() > 10 {
            return attempt.error("Troppi redirect consecutivi durante il download.");
        }
        attempt.follow()
    });

    let mut builder = reqwest::Client::builder()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(30))
        .user_agent("AI-Chara-Play-Runtime-Setup/2.0");

    if let Some(t) = timeout {
        builder = builder.timeout(t);
    }

    builder
        .build()
        .map_err(|e| format!("Impossibile inizializzare il client HTTPS: {e}"))
}

pub fn validate_llama_asset_url(url: &str) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| "URL archivio llama.cpp non valido.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Origine archivio llama.cpp non autorizzata: richiesto HTTPS.".to_string());
    }
    if parsed.host_str() != Some("github.com") || parsed.port().is_some() {
        return Err("Origine archivio llama.cpp non autorizzata: host deve essere github.com.".to_string());
    }
    let path = parsed.path();
    let has_dotdot = path.split('/').any(|seg| seg == ".." || seg.eq_ignore_ascii_case("%2e%2e"));
    if has_dotdot || !path.starts_with("/ggml-org/llama.cpp/") {
        return Err(format!(
            "Origine archivio llama.cpp non autorizzata: percorso deve iniziare con {ALLOWED_LLAMA_URL_PREFIX}"
        ));
    }
    Ok(())
}

pub fn select_windows_release_assets(releases: &[Value]) -> Option<SelectedReleaseAssets> {
    for rel in releases {
        let assets = rel.get("assets").and_then(|v| v.as_array())?;
        let mut parsed: Vec<(String, SelectedReleaseAsset)> = Vec::new();
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let size_bytes = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            if !name.is_empty() && !url.is_empty() {
                parsed.push((
                    name.to_ascii_lowercase(),
                    SelectedReleaseAsset {
                        name: name.to_string(),
                        download_url: url.to_string(),
                        size_bytes,
                    },
                ));
            }
        }

        let cpu = parsed
            .iter()
            .find(|(low, _)| low.ends_with("-bin-win-cpu-x64.zip"))
            .map(|(_, asset)| asset.clone());

        // Preferisce CUDA 12.4 (ampia compatibilità RTX 30/40/50), escludendo sempre i pacchetti cudart-*
        let mut cuda = parsed
            .iter()
            .find(|(low, _)| {
                low.contains("-bin-win-cuda-12.4-x64.zip") && !low.starts_with("cudart-")
            })
            .map(|(_, asset)| asset.clone());

        if cuda.is_none() {
            cuda = parsed
                .iter()
                .find(|(low, _)| {
                    low.contains("-bin-win-cuda-")
                        && low.ends_with("-x64.zip")
                        && !low.starts_with("cudart-")
                })
                .map(|(_, asset)| asset.clone());
        }

        let mut cudart = None;
        if let Some(ref cuda_asset) = cuda {
            let cuda_low = cuda_asset.name.to_ascii_lowercase();
            if cuda_low.contains("cuda-12.4") {
                cudart = parsed
                    .iter()
                    .find(|(low, _)| {
                        low.contains("cudart-") && low.contains("cuda-12.4-x64.zip")
                    })
                    .map(|(_, asset)| asset.clone());
            }
            if cudart.is_none() {
                cudart = parsed
                    .iter()
                    .find(|(low, _)| low.contains("cudart-") && low.ends_with("-x64.zip"))
                    .map(|(_, asset)| asset.clone());
            }
        }

        if cpu.is_some() || cuda.is_some() {
            let tag = rel
                .get("tag_name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("latest")
                .to_string();
            return Some(SelectedReleaseAssets {
                tag,
                cpu,
                cuda,
                cudart,
            });
        }
    }
    None
}

/// Estrae un archivio `.zip` bloccando zip-slip (`enclosed_name()`, `..`, percorsi assoluti, symlink),
/// verificando `canonicalize().starts_with(&canonical_dest)` e imponendo un tetto anti zip-bomb.
pub fn safe_extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<Vec<PathBuf>, String> {
    safe_extract_zip_with_limit(zip_path, dest_dir, MAX_RUNTIME_UNCOMPRESSED_BYTES)
}

pub fn safe_extract_zip_with_limit(
    zip_path: &Path,
    dest_dir: &Path,
    max_total_bytes: u64,
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Impossibile creare la cartella di estrazione: {e}"))?;
    let canonical_dest = fs::canonicalize(dest_dir)
        .map_err(|e| format!("Impossibile verificare la cartella di destinazione: {e}"))?;

    let file =
        File::open(zip_path).map_err(|e| format!("Impossibile aprire l'archivio ZIP: {e}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Archivio ZIP non valido o danneggiato: {e}"))?;

    let mut extracted = Vec::new();
    let mut total_extracted_bytes: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Errore lettura voce ZIP #{i}: {e}"))?;

        let raw_name = entry.name().to_string();
        if raw_name.starts_with('/') || raw_name.starts_with('\\') || raw_name.contains(':') {
            return Err(format!(
                "Percorso non sicuro rilevato nell'archivio: {raw_name}"
            ));
        }
        if entry.is_symlink() {
            return Err(format!(
                "Collegamento simbolico non consentito nell'archivio: {raw_name}"
            ));
        }
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(format!(
                    "Collegamento simbolico POSIX non consentito nell'archivio: {raw_name}"
                ));
            }
        }

        let enclosed = entry.enclosed_name().ok_or_else(|| {
            format!("Percorso non sicuro (zip-slip) rilevato nell'archivio: {raw_name}")
        })?;

        for comp in enclosed.components() {
            if matches!(
                comp,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            ) {
                return Err(format!(
                    "Percorso fuori perimetro rilevato nell'archivio: {raw_name}"
                ));
            }
        }

        let target = canonical_dest.join(&enclosed);
        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|e| format!("Impossibile creare sottocartella estratta: {e}"))?;
            let canonical_dir = fs::canonicalize(&target)
                .map_err(|e| format!("Errore verifica cartella estratta: {e}"))?;
            if !canonical_dir.starts_with(&canonical_dest) {
                return Err(format!(
                    "Tentativo di estrazione fuori cartella bloccato: {raw_name}"
                ));
            }
            continue;
        }

        let remaining_budget = max_total_bytes.saturating_sub(total_extracted_bytes);
        if entry.size() > remaining_budget {
            return Err(
                "Archivio ZIP supera il limite massimo di estrazione consentito (protezione zip-bomb)."
                    .to_string(),
            );
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Impossibile creare cartella padre per l'estrazione: {e}"))?;
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|e| format!("Errore verifica cartella padre estratta: {e}"))?;
            if !canonical_parent.starts_with(&canonical_dest) {
                return Err(format!(
                    "Tentativo di estrazione fuori cartella bloccato: {raw_name}"
                ));
            }
        }

        if let Ok(meta) = fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Destinazione symlink bloccata in sicurezza: {raw_name}"
                ));
            }
        }

        let mut out_file = File::create(&target)
            .map_err(|e| format!("Impossibile scrivere il file estratto {raw_name}: {e}"))?;
        let mut limited_reader = entry.take(remaining_budget.saturating_add(1));
        let copied = io::copy(&mut limited_reader, &mut out_file)
            .map_err(|e| format!("Errore scrittura file estratto {raw_name}: {e}"))?;
        drop(out_file);

        if copied > remaining_budget {
            let _ = fs::remove_file(&target);
            return Err(
                "Archivio ZIP supera il limite massimo di estrazione consentito (protezione zip-bomb)."
                    .to_string(),
            );
        }
        total_extracted_bytes = total_extracted_bytes.saturating_add(copied);

        let canonical_target = fs::canonicalize(&target)
            .map_err(|e| format!("Errore verifica percorso estratto {raw_name}: {e}"))?;
        if !canonical_target.starts_with(&canonical_dest) {
            let _ = fs::remove_file(&target);
            return Err(format!(
                "Tentativo di estrazione fuori cartella bloccato: {raw_name}"
            ));
        }

        extracted.push(canonical_target);
    }

    Ok(extracted)
}

pub struct RuntimeManager {
    runtime_dir: PathBuf,
    jobs: Arc<Mutex<HashMap<String, RuntimeInstallJob>>>,
}

impl RuntimeManager {
    pub fn new(runtime_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&runtime_dir);
        Self {
            runtime_dir,
            jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    pub fn get_status(&self) -> RuntimeStatus {
        let cuda_bin = find_llama_server_binary(&self.runtime_dir, "actor");
        let cpu_bin = find_llama_server_binary(&self.runtime_dir, "director");
        let cuda_ready = cuda_bin.is_some();
        let cpu_ready = cpu_bin.is_some();

        let (base_status, base_message) = if cuda_ready && cpu_ready {
            (
                "ready".to_string(),
                "Motore AI pronto (GPU CUDA + CPU RAM).".to_string(),
            )
        } else if cuda_ready || cpu_ready {
            (
                "partial".to_string(),
                "Motore AI parzialmente pronto (manca uno dei due eseguibili).".to_string(),
            )
        } else {
            (
                "missing".to_string(),
                "Motore llama-server non ancora installato in runtime/.".to_string(),
            )
        };

        let active_job = self
            .jobs
            .lock()
            .ok()
            .and_then(|map| map.values().find(|j| j.status == "running").cloned());

        if let Some(job) = active_job {
            RuntimeStatus {
                status: "installing".to_string(),
                message: job.step_message,
                cuda_ready,
                cpu_ready,
                cuda_path: cuda_bin.as_deref().map(path_to_display_string),
                cpu_path: cpu_bin.as_deref().map(path_to_display_string),
                active_job_id: Some(job.job_id),
                install_percent: job.percent,
                eta_seconds: job.eta_seconds,
            }
        } else {
            let install_percent = if base_status == "ready" { 100 } else { 0 };
            RuntimeStatus {
                status: base_status,
                message: base_message,
                cuda_ready,
                cpu_ready,
                cuda_path: cuda_bin.as_deref().map(path_to_display_string),
                cpu_path: cpu_bin.as_deref().map(path_to_display_string),
                active_job_id: None,
                install_percent,
                eta_seconds: None,
            }
        }
    }

    pub fn uninstall_runtime(&self) -> Result<RuntimeUninstallResult, String> {
        {
            let guard = self
                .jobs
                .lock()
                .map_err(|_| "Errore interno lock installazione runtime.".to_string())?;
            if guard.values().any(|j| j.status == "running") {
                return Err(
                    "Impossibile disinstallare mentre l'installazione del motore è in corso."
                        .to_string(),
                );
            }
        }

        if !self.runtime_dir.exists() {
            fs::create_dir_all(&self.runtime_dir)
                .map_err(|e| format!("Impossibile preparare la cartella runtime/: {e}"))?;
        }
        let root_meta = fs::symlink_metadata(&self.runtime_dir)
            .map_err(|e| format!("Impossibile verificare la cartella runtime/: {e}"))?;
        if is_symlink_or_reparse(&root_meta) {
            return Err(
                "La cartella runtime/ è un collegamento simbolico: disinstallazione bloccata per sicurezza."
                    .to_string(),
            );
        }
        let canonical_runtime = fs::canonicalize(&self.runtime_dir)
            .map_err(|e| format!("Impossibile verificare la cartella runtime/: {e}"))?;

        let mut removed_entries: usize = 0;
        let entries = fs::read_dir(&canonical_runtime)
            .map_err(|e| format!("Impossibile leggere la cartella runtime/: {e}"))?;

        for entry_res in entries {
            let entry =
                entry_res.map_err(|e| format!("Errore lettura voce in runtime/: {e}"))?;
            let entry_path = entry.path();
            let meta = fs::symlink_metadata(&entry_path)
                .map_err(|e| format!("Impossibile ispezionare voce in runtime/: {e}"))?;

            if is_symlink_or_reparse(&meta) {
                remove_symlink_only(&entry_path, &meta)?;
            } else if meta.is_dir() {
                remove_dir_tree_safe(&entry_path, &canonical_runtime)?;
            } else {
                fs::remove_file(&entry_path)
                    .map_err(|e| format!("Impossibile rimuovere file in runtime/: {e}"))?;
            }
            removed_entries += 1;
        }

        if let Ok(mut guard) = self.jobs.lock() {
            guard.retain(|_, j| j.status == "running");
        }

        let remaining = fs::read_dir(&canonical_runtime)
            .map_err(|e| format!("Impossibile verificare la pulizia di runtime/: {e}"))?
            .count();
        if remaining != 0 {
            return Err(format!(
                "Disinstallazione incompleta: risultano ancora {remaining} elementi residui in runtime/."
            ));
        }

        let runtime_status = self.get_status();
        let message = if removed_entries == 0 {
            "Nessun componente del motore presente: la cartella runtime/ è già vuota.".to_string()
        } else {
            format!(
                "Motore llama-server disinstallato completamente ({removed_entries} elementi rimossi da runtime/, zero tracce residue)."
            )
        };

        Ok(RuntimeUninstallResult {
            uninstalled: true,
            removed_entries,
            message,
            runtime_status,
        })
    }

    pub fn install_runtime(
        &self,
        app_handle: AppHandle,
        include_cuda: bool,
        include_cpu: bool,
        on_complete: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<RuntimeInstallStartResult, String> {
        if !include_cuda && !include_cpu {
            return Err("Seleziona almeno un componente da installare (CUDA oppure CPU).".to_string());
        }

        fs::create_dir_all(&self.runtime_dir)
            .map_err(|e| format!("Impossibile preparare la cartella runtime/: {e}"))?;
        let free_bytes = available_disk_bytes(&self.runtime_dir)?;
        if free_bytes < MIN_RUNTIME_FREE_BYTES {
            let avail_mb = free_bytes / (1024 * 1024);
            return Err(format!(
                "Spazio su disco insufficiente nella cartella runtime/: serve almeno 1 GiB libero (disponibili {avail_mb} MiB)."
            ));
        }

        let job = {
            let mut guard = self
                .jobs
                .lock()
                .map_err(|_| "Errore interno lock installazione runtime.".to_string())?;
            if let Some(existing) = guard.values().find(|j| j.status == "running") {
                return Ok(RuntimeInstallStartResult {
                    job_id: existing.job_id.clone(),
                    status: existing.status.clone(),
                    message: existing.step_message.clone(),
                });
            }

            let job_id = format!("rt_{}", Utc::now().timestamp_millis());
            let new_job = RuntimeInstallJob {
                job_id: job_id.clone(),
                status: "running".to_string(),
                percent: 0,
                downloaded_mb: 0.0,
                total_mb: 0.0,
                speed_mb_s: 0.0,
                eta_seconds: None,
                step_message: "Ricerca dell'ultima versione ufficiale di llama.cpp...".to_string(),
                release_tag: String::new(),
            };
            guard.insert(job_id.clone(), new_job.clone());
            new_job
        };

        let jobs_arc = Arc::clone(&self.jobs);
        let runtime_dir = self.runtime_dir.clone();
        let job_id = job.job_id.clone();

        emit_runtime_progress(&app_handle, &job);

        tauri::async_runtime::spawn(async move {
            run_install_worker(
                app_handle,
                jobs_arc,
                runtime_dir,
                job_id,
                include_cuda,
                include_cpu,
                on_complete,
            )
            .await;
        });

        Ok(RuntimeInstallStartResult {
            job_id: job.job_id,
            status: job.status,
            message: job.step_message,
        })
    }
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

fn remove_symlink_only(path: &Path, meta: &fs::Metadata) -> Result<(), String> {
    if meta.is_dir() {
        fs::remove_dir(path).or_else(|_| fs::remove_file(path))
    } else {
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))
    }
    .map_err(|e| format!("Impossibile rimuovere collegamento simbolico in runtime/: {e}"))
}

fn remove_dir_tree_safe(dir: &Path, canonical_root: &Path) -> Result<(), String> {
    let canonical_dir = fs::canonicalize(dir)
        .map_err(|e| format!("Impossibile verificare sottocartella in runtime/: {e}"))?;
    if !canonical_dir.starts_with(canonical_root) {
        return Err("Tentativo di rimozione fuori dalla cartella runtime/ bloccato.".to_string());
    }
    let entries = fs::read_dir(&canonical_dir)
        .map_err(|e| format!("Impossibile leggere sottocartella in runtime/: {e}"))?;
    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("Errore lettura voce in runtime/: {e}"))?;
        let entry_path = entry.path();
        let meta = fs::symlink_metadata(&entry_path)
            .map_err(|e| format!("Impossibile ispezionare voce in runtime/: {e}"))?;
        if is_symlink_or_reparse(&meta) {
            remove_symlink_only(&entry_path, &meta)?;
        } else if meta.is_dir() {
            remove_dir_tree_safe(&entry_path, canonical_root)?;
        } else {
            fs::remove_file(&entry_path)
                .map_err(|e| format!("Impossibile rimuovere file in runtime/: {e}"))?;
        }
    }
    if canonical_dir != canonical_root {
        fs::remove_dir(&canonical_dir)
            .map_err(|e| format!("Impossibile rimuovere sottocartella in runtime/: {e}"))?;
    }
    Ok(())
}

fn emit_runtime_progress(app_handle: &AppHandle, job: &RuntimeInstallJob) {
    let payload = RuntimeInstallProgressEvent {
        job_id: job.job_id.clone(),
        status: job.status.clone(),
        percent: job.percent,
        downloaded_mb: job.downloaded_mb,
        total_mb: job.total_mb,
        speed_mb_s: job.speed_mb_s,
        eta_seconds: job.eta_seconds,
        message: job.step_message.clone(),
        release_tag: job.release_tag.clone(),
    };
    let _ = app_handle.emit(EVENT_RUNTIME_INSTALL_PROGRESS, payload);
}

fn update_and_emit_job(
    app_handle: &AppHandle,
    jobs: &Arc<Mutex<HashMap<String, RuntimeInstallJob>>>,
    job_id: &str,
    status: Option<&str>,
    percent: Option<u8>,
    message: Option<String>,
    release_tag: Option<String>,
    metrics: Option<RuntimeTransferMetrics>,
) {
    let snapshot = {
        let Ok(mut guard) = jobs.lock() else {
            return;
        };
        let Some(job) = guard.get_mut(job_id) else {
            return;
        };
        if let Some(s) = status {
            job.status = s.to_string();
        }
        if let Some(p) = percent {
            job.percent = p;
        }
        if let Some(m) = message {
            job.step_message = m;
        }
        if let Some(t) = release_tag {
            job.release_tag = t;
        }
        if let Some(mt) = metrics {
            job.downloaded_mb = mt.downloaded_mb;
            job.total_mb = mt.total_mb;
            job.speed_mb_s = mt.speed_mb_s;
            job.eta_seconds = mt.eta_seconds;
        }
        job.clone()
    };
    emit_runtime_progress(app_handle, &snapshot);
}

async fn download_runtime_asset(
    app_handle: &AppHandle,
    jobs: &Arc<Mutex<HashMap<String, RuntimeInstallJob>>>,
    job_id: &str,
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    pct_start: f64,
    pct_end: f64,
    dl_started_at: Instant,
    completed_assets_bytes: u64,
    expected_asset_bytes: u64,
    total_planned_bytes: u64,
) -> Result<(u64, u64), String> {
    validate_llama_asset_url(url)?;

    let part = dest.with_extension("zip.part");
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Errore di rete durante lo scaricamento: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Il server GitHub ha risposto con stato HTTP {}.",
            resp.status()
        ));
    }

    let content_len = resp.content_length().unwrap_or(0);
    let total = if content_len > 0 {
        content_len
    } else {
        expected_asset_bytes
    };
    let effective_planned_total = if expected_asset_bytes == 0 {
        total_planned_bytes.saturating_add(total)
    } else if content_len > 0 {
        total_planned_bytes
            .saturating_sub(expected_asset_bytes)
            .saturating_add(content_len)
    } else {
        total_planned_bytes
    };

    let mut done: u64 = 0;
    let mut out = tokio::fs::File::create(&part)
        .await
        .map_err(|e| format!("Impossibile creare file temporaneo: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut last_emit = Instant::now();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Errore lettura stream download: {e}"))?;
        out.write_all(&chunk)
            .await
            .map_err(|e| format!("Errore scrittura file temporaneo: {e}"))?;
        done += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(250) {
            let cumulative_downloaded = completed_assets_bytes.saturating_add(done);
            let raw_elapsed = dl_started_at.elapsed().as_secs_f64();
            let elapsed = raw_elapsed.max(0.1);
            let speed_mb_s =
                ((cumulative_downloaded as f64) / (1024.0 * 1024.0) / elapsed * 10.0).round()
                    / 10.0;
            let pct = if total > 0 {
                let ratio = (done as f64 / total as f64).min(1.0);
                Some((pct_start + ratio * (pct_end - pct_start)).round() as u8)
            } else {
                None
            };
            let metrics = RuntimeTransferMetrics {
                downloaded_mb: bytes_to_mb_tenths(cumulative_downloaded),
                total_mb: bytes_to_mb_tenths(effective_planned_total),
                speed_mb_s,
                eta_seconds: compute_eta_seconds(
                    cumulative_downloaded,
                    effective_planned_total,
                    raw_elapsed,
                ),
            };
            update_and_emit_job(
                app_handle,
                jobs,
                job_id,
                None,
                pct,
                None,
                None,
                Some(metrics),
            );
            last_emit = Instant::now();
        }
    }

    out.flush()
        .await
        .map_err(|e| format!("Errore salvataggio file temporaneo: {e}"))?;
    drop(out);

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest)
        .map_err(|e| format!("Impossibile finalizzare l'archivio scaricato: {e}"))?;
    Ok((done, effective_planned_total))
}

async fn run_install_worker(
    app_handle: AppHandle,
    jobs: Arc<Mutex<HashMap<String, RuntimeInstallJob>>>,
    runtime_dir: PathBuf,
    job_id: String,
    include_cuda: bool,
    include_cpu: bool,
    on_complete: Arc<dyn Fn() + Send + Sync>,
) {
    let tmp_dir = runtime_dir.join("_tmp_download");
    let mut final_total_mb = 0.0_f64;
    let res: Result<String, String> = async {
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Impossibile creare cartella temporanea _tmp_download: {e}"))?;

        let api_client = build_https_only_client(Some(Duration::from_secs(60)))?;
        update_and_emit_job(
            &app_handle,
            &jobs,
            &job_id,
            None,
            Some(5),
            Some("Controllo ultima versione ufficiale di llama.cpp...".to_string()),
            None,
            None,
        );

        let rel_resp = api_client
            .get(LLAMA_RELEASES_API)
            .send()
            .await
            .map_err(|e| format!("Impossibile contattare GitHub Releases: {e}"))?;
        if !rel_resp.status().is_success() {
            return Err(format!(
                "GitHub Releases ha risposto con stato HTTP {}.",
                rel_resp.status()
            ));
        }
        let releases: Vec<Value> = rel_resp
            .json()
            .await
            .map_err(|e| format!("Risposta GitHub Releases non valida: {e}"))?;

        let selected = select_windows_release_assets(&releases).ok_or_else(|| {
            "Nessun archivio Windows trovato nelle release ufficiali di llama.cpp.".to_string()
        })?;

        let release_tag = selected.tag.clone();
        update_and_emit_job(
            &app_handle,
            &jobs,
            &job_id,
            None,
            Some(10),
            None,
            Some(release_tag.clone()),
            None,
        );

        let mut plan: Vec<(&str, SelectedReleaseAsset, PathBuf)> = Vec::new();
        if include_cpu {
            if let Some(cpu) = selected.cpu {
                plan.push(("Motore Regista (CPU/RAM)", cpu, runtime_dir.join("cpu")));
            }
        }
        if include_cuda {
            if let Some(cuda) = selected.cuda {
                plan.push(("Motore Attore (GPU CUDA)", cuda, runtime_dir.join("cuda")));
            }
            if let Some(cudart) = selected.cudart {
                plan.push(("Librerie CUDA Runtime", cudart, runtime_dir.join("cuda")));
            }
        }

        if plan.is_empty() {
            return Err("Nessun pacchetto compatibile disponibile da scaricare.".to_string());
        }

        let dl_client = build_https_only_client(None)?;
        let span = 85.0 / (plan.len() as f64);
        let mut cursor: f64 = 10.0;
        let mut total_planned_bytes: u64 = plan.iter().map(|(_, a, _)| a.size_bytes).sum();
        let mut completed_assets_bytes: u64 = 0;
        let dl_started_at = Instant::now();

        for (label, asset, dest_dir) in plan {
            let safe_asset_name = Path::new(&asset.name)
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| "Nome file archivio non valido.".to_string())?;
            let zip_file = tmp_dir.join(safe_asset_name);

            update_and_emit_job(
                &app_handle,
                &jobs,
                &job_id,
                None,
                Some(cursor.round() as u8),
                Some(format!("Scaricamento {label} ({release_tag})...")),
                None,
                Some(RuntimeTransferMetrics {
                    downloaded_mb: bytes_to_mb_tenths(completed_assets_bytes),
                    total_mb: bytes_to_mb_tenths(total_planned_bytes),
                    speed_mb_s: 0.0,
                    eta_seconds: compute_eta_seconds(
                        completed_assets_bytes,
                        total_planned_bytes,
                        dl_started_at.elapsed().as_secs_f64(),
                    ),
                }),
            );

            let (done_bytes, updated_planned) = download_runtime_asset(
                &app_handle,
                &jobs,
                &job_id,
                &dl_client,
                &asset.download_url,
                &zip_file,
                cursor,
                cursor + span * 0.78,
                dl_started_at,
                completed_assets_bytes,
                asset.size_bytes,
                total_planned_bytes,
            )
            .await?;

            completed_assets_bytes = completed_assets_bytes.saturating_add(done_bytes);
            total_planned_bytes = updated_planned;
            final_total_mb = bytes_to_mb_tenths(total_planned_bytes);

            let raw_elapsed = dl_started_at.elapsed().as_secs_f64();
            let elapsed = raw_elapsed.max(0.1);
            let speed_mb_s =
                ((completed_assets_bytes as f64) / (1024.0 * 1024.0) / elapsed * 10.0).round()
                    / 10.0;

            update_and_emit_job(
                &app_handle,
                &jobs,
                &job_id,
                None,
                Some((cursor + span * 0.80).round() as u8),
                Some(format!("Estrazione sicura di {label}...")),
                None,
                Some(RuntimeTransferMetrics {
                    downloaded_mb: bytes_to_mb_tenths(completed_assets_bytes),
                    total_mb: bytes_to_mb_tenths(total_planned_bytes),
                    speed_mb_s,
                    eta_seconds: compute_eta_seconds(
                        completed_assets_bytes,
                        total_planned_bytes,
                        raw_elapsed,
                    ),
                }),
            );

            let zip_clone = zip_file.clone();
            let dest_clone = dest_dir.clone();
            tokio::task::spawn_blocking(move || safe_extract_zip(&zip_clone, &dest_clone))
                .await
                .map_err(|e| format!("Errore task di estrazione: {e}"))??;

            let _ = fs::remove_file(&zip_file);
            cursor += span;
            update_and_emit_job(
                &app_handle,
                &jobs,
                &job_id,
                None,
                Some((cursor.round() as u8).min(98)),
                None,
                None,
                None,
            );
        }

        Ok(release_tag)
    }
    .await;

    let _ = fs::remove_dir_all(&tmp_dir);

    match res {
        Ok(tag) => {
            on_complete();
            update_and_emit_job(
                &app_handle,
                &jobs,
                &job_id,
                Some("completed"),
                Some(100),
                Some(format!("Motore AI pronto (llama.cpp {tag}).")),
                Some(tag),
                Some(RuntimeTransferMetrics {
                    downloaded_mb: final_total_mb,
                    total_mb: final_total_mb,
                    speed_mb_s: 0.0,
                    eta_seconds: Some(0),
                }),
            );
        }
        Err(err) => {
            update_and_emit_job(
                &app_handle,
                &jobs,
                &job_id,
                Some("error"),
                None,
                Some(format!("Installazione motore non riuscita: {err}")),
                None,
                Some(RuntimeTransferMetrics {
                    downloaded_mb: 0.0,
                    total_mb: final_total_mb,
                    speed_mb_s: 0.0,
                    eta_seconds: None,
                }),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ai_chara_play_rt_test_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn find_llama_server_binary_respects_role_and_root_fallback() {
        let rt = temp_dir("bins");
        assert!(find_llama_server_binary(&rt, "actor").is_none());
        assert!(find_llama_server_binary(&rt, "director").is_none());

        fs::create_dir_all(rt.join("cuda")).unwrap();
        fs::create_dir_all(rt.join("cpu")).unwrap();

        let root_bin = rt.join("llama-server.exe");
        fs::write(&root_bin, b"MZ").unwrap();
        assert_eq!(find_llama_server_binary(&rt, "actor"), Some(root_bin.clone()));
        assert_eq!(
            find_llama_server_binary(&rt, "director"),
            Some(root_bin.clone())
        );

        let cuda_bin = rt.join("cuda").join("llama-server.exe");
        let cpu_bin = rt.join("cpu").join("llama-server.exe");
        fs::write(&cuda_bin, b"MZ").unwrap();
        fs::write(&cpu_bin, b"MZ").unwrap();

        assert_eq!(find_llama_server_binary(&rt, "actor"), Some(cuda_bin));
        assert_eq!(find_llama_server_binary(&rt, "director"), Some(cpu_bin));

        let mgr = RuntimeManager::new(rt.clone());
        let st = mgr.get_status();
        assert_eq!(st.status, "ready");
        assert!(st.cuda_ready);
        assert!(st.cpu_ready);

        let _ = fs::remove_dir_all(&rt);
    }

    #[test]
    fn runtime_status_reports_missing_and_partial() {
        let rt = temp_dir("status");
        let mgr = RuntimeManager::new(rt.clone());
        assert_eq!(mgr.get_status().status, "missing");

        fs::create_dir_all(rt.join("cuda")).unwrap();
        fs::write(rt.join("cuda").join("llama-server.exe"), b"MZ").unwrap();
        let partial = mgr.get_status();
        assert_eq!(partial.status, "partial");
        assert!(partial.cuda_ready);
        assert!(!partial.cpu_ready);

        let _ = fs::remove_dir_all(&rt);
    }

    #[test]
    fn selects_cuda_12_4_cudart_and_cpu_assets_excluding_cudart_as_cuda() {
        let releases = vec![
            json!({
                "tag_name": "b4500",
                "assets": [
                    {
                        "name": "cudart-llama-bin-win-cuda-12.4-x64.zip",
                        "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b4500/cudart-llama-bin-win-cuda-12.4-x64.zip",
                        "size": 104857600
                    },
                    {
                        "name": "llama-b4500-bin-win-cuda-12.4-x64.zip",
                        "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b4500/llama-b4500-bin-win-cuda-12.4-x64.zip",
                        "size": 52428800
                    },
                    {
                        "name": "llama-b4500-bin-win-cpu-x64.zip",
                        "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b4500/llama-b4500-bin-win-cpu-x64.zip",
                        "size": 31457280
                    }
                ]
            }),
        ];

        let sel = select_windows_release_assets(&releases).expect("selected");
        assert_eq!(sel.tag, "b4500");
        assert_eq!(
            sel.cuda.as_ref().unwrap().name,
            "llama-b4500-bin-win-cuda-12.4-x64.zip"
        );
        assert_eq!(sel.cuda.as_ref().unwrap().size_bytes, 52_428_800);
        assert_eq!(
            sel.cudart.as_ref().unwrap().name,
            "cudart-llama-bin-win-cuda-12.4-x64.zip"
        );
        assert_eq!(sel.cudart.as_ref().unwrap().size_bytes, 104_857_600);
        assert_eq!(
            sel.cpu.as_ref().unwrap().name,
            "llama-b4500-bin-win-cpu-x64.zip"
        );
        assert_eq!(sel.cpu.as_ref().unwrap().size_bytes, 31_457_280);
    }

    #[test]
    fn safe_extract_zip_extracts_valid_files_and_blocks_zip_slip_and_symlinks() {
        let dir = temp_dir("zip");
        let valid_zip = dir.join("valid.zip");
        {
            let f = File::create(&valid_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("sub/llama-server.exe", opts).unwrap();
            zw.write_all(b"MZ_OK").unwrap();
            zw.finish().unwrap();
        }
        let dest = dir.join("out");
        let extracted = safe_extract_zip(&valid_zip, &dest).expect("valid extract");
        assert_eq!(extracted.len(), 1);
        assert!(dest.join("sub").join("llama-server.exe").is_file());

        // Zip-slip with ..
        let slip_zip = dir.join("slip.zip");
        {
            let f = File::create(&slip_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("../evil.txt", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        assert!(safe_extract_zip(&slip_zip, &dest).is_err());
        assert!(!dir.join("evil.txt").exists());

        // Absolute path
        let abs_zip = dir.join("abs.zip");
        {
            let f = File::create(&abs_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("/Windows/evil.txt", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        assert!(safe_extract_zip(&abs_zip, &dest).is_err());

        // Symlink entry
        let sym_zip = dir.join("sym.zip");
        {
            let f = File::create(&sym_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.add_symlink("link_to_secret", "/etc/passwd", opts)
                .unwrap();
            zw.finish().unwrap();
        }
        assert!(safe_extract_zip(&sym_zip, &dest).is_err());
        assert!(!dest.join("link_to_secret").exists());

        // Zip-bomb limit enforcement
        let bomb_zip = dir.join("bomb.zip");
        {
            let f = File::create(&bomb_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            zw.start_file("big.bin", opts).unwrap();
            zw.write_all(&vec![b'A'; 4096]).unwrap();
            zw.finish().unwrap();
        }
        let bomb_dest = dir.join("bomb_out");
        assert!(safe_extract_zip_with_limit(&bomb_zip, &bomb_dest, 1024).is_err());
        assert!(!bomb_dest.join("big.bin").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_llama_cpp_url_prefix() {
        assert!(validate_llama_asset_url(
            "https://github.com/ggml-org/llama.cpp/releases/download/b4500/llama-b4500-bin-win-cpu-x64.zip"
        )
        .is_ok());
        assert!(validate_llama_asset_url("http://github.com/ggml-org/llama.cpp/x.zip").is_err());
        assert!(validate_llama_asset_url("https://github.com.evil.com/ggml-org/llama.cpp/x.zip").is_err());
        assert!(validate_llama_asset_url("https://github.com:8443/ggml-org/llama.cpp/x.zip").is_err());
        assert!(validate_llama_asset_url("https://github.com/ggml-org/llama.cpp/../other/x.zip").is_err());
        assert!(validate_llama_asset_url("https://github.com/ggml-org/llama.cpp/%2e%2e/other/x.zip").is_err());
        assert!(validate_llama_asset_url("https://evil.example.com/llama.zip").is_err());
    }

    #[test]
    fn compute_eta_seconds_handles_thresholds_and_exact_rates() {
        // Sotto soglia temporale (< 1.0s) o byte (< 512 KiB) -> None
        assert_eq!(compute_eta_seconds(1_000_000, 10_000_000, 0.5), None);
        assert_eq!(compute_eta_seconds(256 * 1024, 10_000_000, 2.0), None);
        // Download già completato o totale <= scaricato -> None
        assert_eq!(compute_eta_seconds(10_000_000, 10_000_000, 5.0), None);
        assert_eq!(compute_eta_seconds(10_000_000, 5_000_000, 5.0), None);
        // Velocità <= 1024 B/s -> None
        assert_eq!(
            compute_eta_seconds(512 * 1024, 10_000_000, 1000.0),
            None
        );
        // Valori non finiti -> None
        assert_eq!(
            compute_eta_seconds(1_000_000, 10_000_000, f64::NAN),
            None
        );

        // 10 MB/s esatti: 10 MB scaricati su 100 MB in 1.0s -> 9s rimanenti
        assert_eq!(
            compute_eta_seconds(10 * 1024 * 1024, 100 * 1024 * 1024, 1.0),
            Some(9)
        );

        // Arrotondamento ceil(): 1 MB in 2.0s (0.5 MB/s) su 2.2 MB -> 1.2 / 0.5 = 2.4 -> 3s
        assert_eq!(
            compute_eta_seconds(1_000_000, 2_200_000, 2.0),
            Some(3)
        );
    }

    #[test]
    fn uninstall_runtime_removes_all_subfolders_and_traces_and_rejects_running_job() {
        let rt = temp_dir("uninstall_all");
        let mgr = RuntimeManager::new(rt.clone());

        fs::create_dir_all(rt.join("cuda").join("nested")).unwrap();
        fs::create_dir_all(rt.join("cpu")).unwrap();
        fs::create_dir_all(rt.join("_tmp_download")).unwrap();
        fs::write(rt.join("cuda").join("llama-server.exe"), b"MZ").unwrap();
        fs::write(rt.join("cuda").join("nested").join("cublas64.dll"), b"DLL").unwrap();
        fs::write(rt.join("cpu").join("llama-server.exe"), b"MZ").unwrap();
        fs::write(rt.join("_tmp_download").join("partial.zip.part"), b"PART").unwrap();
        fs::write(rt.join("stray.log"), b"LOG").unwrap();

        // Con job running deve rifiutare senza toccare i file
        {
            let mut guard = mgr.jobs.lock().unwrap();
            guard.insert(
                "rt_running".to_string(),
                RuntimeInstallJob {
                    job_id: "rt_running".to_string(),
                    status: "running".to_string(),
                    percent: 42,
                    downloaded_mb: 10.0,
                    total_mb: 50.0,
                    speed_mb_s: 5.0,
                    eta_seconds: Some(8),
                    step_message: "In corso".to_string(),
                    release_tag: "b4500".to_string(),
                },
            );
        }
        assert!(mgr.uninstall_runtime().is_err());
        assert!(rt.join("cuda").join("llama-server.exe").is_file());

        // Marca il job completato: ora deve disinstallare tutto e svuotare i job finiti
        {
            let mut guard = mgr.jobs.lock().unwrap();
            guard.get_mut("rt_running").unwrap().status = "completed".to_string();
        }
        let res = mgr.uninstall_runtime().expect("uninstall succeeds");
        assert!(res.uninstalled);
        assert_eq!(res.removed_entries, 4);
        assert_eq!(res.runtime_status.status, "missing");
        assert!(!res.runtime_status.cuda_ready);
        assert!(!res.runtime_status.cpu_ready);
        assert!(rt.is_dir(), "cartella radice runtime/ deve rimanere");
        assert_eq!(fs::read_dir(&rt).unwrap().count(), 0);
        assert!(mgr.jobs.lock().unwrap().is_empty());

        let _ = fs::remove_dir_all(&rt);
    }

    #[test]
    fn uninstall_runtime_does_not_follow_external_symlinks_or_junctions() {
        let base = temp_dir("uninstall_sym");
        let rt = base.join("runtime");
        let outside = base.join("outside_secret");
        fs::create_dir_all(&rt).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let outside_file = outside.join("keep_me.txt");
        fs::write(&outside_file, b"DO_NOT_DELETE").unwrap();

        let mgr = RuntimeManager::new(rt.clone());
        let link_in_rt = rt.join("external_link");
        let mut link_created = false;

        #[cfg(windows)]
        {
            if std::os::windows::fs::symlink_dir(&outside, &link_in_rt).is_ok() {
                link_created = true;
            } else {
                let status = std::process::Command::new("cmd")
                    .args([
                        "/C",
                        "mklink",
                        "/J",
                        &link_in_rt.to_string_lossy(),
                        &outside.to_string_lossy(),
                    ])
                    .status();
                if let Ok(st) = status {
                    link_created = st.success();
                }
            }
        }
        #[cfg(unix)]
        {
            if std::os::unix::fs::symlink(&outside, &link_in_rt).is_ok() {
                link_created = true;
            }
        }

        assert!(link_created, "deve essere possibile creare symlink o junction di test");

        let res = mgr.uninstall_runtime().expect("uninstall removes link only");
        assert!(res.uninstalled);
        assert_eq!(fs::read_dir(&rt).unwrap().count(), 0);
        assert!(
            outside_file.is_file(),
            "il file esterno puntato dal symlink/junction NON deve essere toccato"
        );

        let _ = fs::remove_dir_all(&base);
    }
}
