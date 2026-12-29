use crate::db::{new_id, DatabaseManager};
use crate::portable::path_to_display_string;
use crate::runtime_manager::compute_eta_seconds;
use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use zip::ZipArchive;

pub const GITHUB_REPO: &str = "Blackstar90210/AI-Chara-Play";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/Blackstar90210/AI-Chara-Play/releases";
pub const MAX_UPDATE_ZIP_BYTES: u64 = 250 * 1024 * 1024;
pub const MAX_UPDATE_UNCOMPRESSED_BYTES: u64 = 600 * 1024 * 1024;
pub const MAX_UPDATE_ZIP_FILES: usize = 5000;
pub const MAX_SHA256_ASSET_BYTES: u64 = 64 * 1024;
pub const PROTECTED_USER_DIRS: [&str; 3] = ["data/", "models/", "runtime/"];
pub const EVENT_UPDATE_DOWNLOAD_PROGRESS: &str = "update_download_progress";
pub const DB_UPDATE_STATE_KEY: &str = "update_state";
pub const DB_UPDATE_INCLUDE_PRERELEASES_KEY: &str = "update_include_prereleases";
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const ALLOWED_DOWNLOAD_HOSTS: [&str; 4] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

const EMBEDDED_CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

const ALLOWED_EXACT_ROOT_FILES: [&str; 5] = [
    "AI-Chara-Play.exe",
    "WebView2Loader.dll",
    "README.md",
    "CHANGELOG.md",
    "version.txt",
];

const FORBIDDEN_TOP_PREFIXES: [&str; 8] = [
    "data",
    "models",
    "runtime",
    "backups",
    "exports",
    "webview2",
    ".git",
    ".env",
];

const NON_PRERELEASE_FILENAME_TOKENS: [&str; 8] = [
    "win64", "win32", "portable", "windows", "x64", "x86_64", "setup", "release",
];

/// Script PowerShell statico costante (zero interpolazione di input utente: legge tutto dal JSON manifest).
/// Scritto in puro ASCII per compatibilità garantita su Windows PowerShell 5.1 con qualsiasi locale.
const POWERSHELL_APPLIER_SCRIPT: &str = r#"param(
    [Parameter(Mandatory=$true)]
    [string]$ManifestPath
)
$ErrorActionPreference = "Stop"

$manifest = Get-Content -LiteralPath $ManifestPath -Raw -Encoding utf8 | ConvertFrom-Json
$targetPid = [int]$manifest.pid
$appRoot = [string]$manifest.app_root
$stageDir = [string]$manifest.stage_dir
$backupDir = [string]$manifest.backup_dir
$workDir = [string]$manifest.work_dir
$relaunchExe = [string]$manifest.relaunch_exe
$shouldRelaunch = [bool]$manifest.relaunch
$allowFiles = @($manifest.allow_files)

$logDir = Join-Path $appRoot "data\logs"
New-Item -ItemType Directory -Path $logDir -Force | Out-Null
$logFile = Join-Path $logDir "update.log"

function Write-UpdateLog([string]$msg) {
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Add-Content -LiteralPath $logFile -Value "$ts [UPDATE] $msg" -Encoding utf8
}

Write-UpdateLog "Avvio applicazione aggiornamento (PID attesa: $targetPid)."

# 1. Attende uscita pulita del processo AI-Chara-Play corrente (max 25s)
if ($targetPid -gt 0) {
    for ($i = 0; $i -lt 50; $i++) {
        $proc = Get-Process -Id $targetPid -ErrorAction SilentlyContinue
        if (-not $proc) { break }
        Start-Sleep -Milliseconds 500
    }
}

try {
    New-Item -ItemType Directory -Path $backupDir -Force | Out-Null

    # 2. Backup di sicurezza dei soli file radice in allowlist (mai data/, models/, runtime/)
    foreach ($fileName in $allowFiles) {
        if (-not $fileName) { continue }
        if ([System.IO.Path]::GetFileName($fileName) -ne $fileName) {
            throw "Nome file non valido nel manifest: $fileName"
        }
        $src = Join-Path $appRoot $fileName
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $backupDir $fileName) -Force
        }
    }

    # 3. Sovrascrittura pulita dei soli file validati dallo staging (con retry per eventuali lock WebView2/AV)
    foreach ($fileName in $allowFiles) {
        if (-not $fileName) { continue }
        $staged = Join-Path $stageDir $fileName
        $dest = Join-Path $appRoot $fileName
        if (Test-Path -LiteralPath $staged) {
            $copied = $false
            for ($attempt = 1; $attempt -le 15; $attempt++) {
                try {
                    Copy-Item -LiteralPath $staged -Destination $dest -Force
                    $copied = $true
                    break
                }
                catch {
                    if ($attempt -ge 15) { throw }
                    Start-Sleep -Milliseconds 400
                }
            }
            if (-not $copied) {
                throw "Impossibile sostituire $fileName dopo 15 tentativi."
            }
        }
    }

    Write-UpdateLog "Aggiornamento applicato con successo."
}
catch {
    Write-UpdateLog "ERRORE durante aggiornamento: $($_.Exception.Message). Avvio ripristino backup..."
    try {
        foreach ($fileName in $allowFiles) {
            if (-not $fileName) { continue }
            $bak = Join-Path $backupDir $fileName
            if (Test-Path -LiteralPath $bak) {
                Copy-Item -LiteralPath $bak -Destination (Join-Path $appRoot $fileName) -Force
            }
        }
        Write-UpdateLog "Ripristino backup completato."
    }
    catch {
        Write-UpdateLog "ERRORE durante ripristino backup: $($_.Exception.Message)"
    }
    exit 1
}
finally {
    if ($stageDir -and (Test-Path -LiteralPath $stageDir)) {
        Remove-Item -LiteralPath $stageDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($backupDir -and (Test-Path -LiteralPath $backupDir)) {
        Remove-Item -LiteralPath $backupDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($workDir -and (Test-Path -LiteralPath $workDir)) {
        Get-ChildItem -LiteralPath $workDir -Force -ErrorAction SilentlyContinue | Where-Object {
            $_.Name -ne "apply_update.ps1"
        } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# 4. Riavvio automatico di AI-Chara-Play.exe
if ($shouldRelaunch -and $relaunchExe -and (Test-Path -LiteralPath $relaunchExe)) {
    Start-Sleep -Milliseconds 350
    Write-UpdateLog "Riavvio applicazione: $relaunchExe"
    try {
        Start-Process -FilePath $relaunchExe -WorkingDirectory $appRoot
    }
    catch {
        Write-UpdateLog "ERRORE riavvio applicazione: $($_.Exception.Message)"
        exit 1
    }
}
"#;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreToken {
    Text(String),
    Stage(u8), // alpha=1, beta=2, rc=3
    Numeric(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub is_stable: bool, // false < true => stable > pre-release
    pub pre: Vec<PreToken>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub source: String,
    pub is_prerelease: bool,
    pub notes: String,
    pub highlights: Vec<String>,
    pub url: String,
    pub download_url: String,
    pub download_name: String,
    pub download_size_mb: Option<f64>,
    pub sha256_url: String,
    pub sha256_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatesStatus {
    pub app_name: String,
    pub current_version: String,
    pub github_repo: String,
    pub releases_url: String,
    pub status: String,
    pub checked_at: Option<String>,
    pub message: String,
    pub update_available: bool,
    pub latest_version: String,
    pub latest_release: Option<ReleaseInfo>,
    pub remote_releases: Vec<ReleaseInfo>,
    pub local_history: Vec<ReleaseInfo>,
    pub protected_dirs: Vec<String>,
    pub supports_in_app_update: bool,
    pub include_prereleases: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateZipInspection {
    pub valid: bool,
    pub file_path: String,
    pub file_name: String,
    pub version: String,
    pub current_version: String,
    pub comparison: String,
    pub size_mb: f64,
    pub file_count: usize,
    pub will_update: Vec<String>,
    pub protected_dirs: Vec<String>,
    pub sha256: String,
    pub warning: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDownloadStartResult {
    pub job_id: String,
    pub tag: String,
    pub version: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDownloadProgressEvent {
    pub job_id: String,
    pub tag: String,
    pub version: String,
    pub status: String,
    pub percent: u8,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub speed_mb_s: f64,
    pub eta_seconds: Option<u64>,
    pub message: String,
    pub sha256_verified: bool,
    pub inspection: Option<UpdateZipInspection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyUpdateResult {
    pub applying: bool,
    pub version: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct PreparedUpdateHelper {
    pub script_path: PathBuf,
    pub manifest_path: PathBuf,
    pub allow_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UpdateManifest {
    pid: u32,
    app_root: String,
    stage_dir: String,
    backup_dir: String,
    work_dir: String,
    relaunch_exe: String,
    relaunch: bool,
    allow_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredUpdateState {
    status: String,
    checked_at: Option<String>,
    message: String,
    update_available: bool,
    latest_version: String,
    latest_release: Option<ReleaseInfo>,
    remote_releases: Vec<ReleaseInfo>,
}

#[derive(Debug, Clone)]
pub struct StagedGitHubJob {
    pub work_dir: PathBuf,
    pub stage_dir: PathBuf,
    pub inspection: UpdateZipInspection,
}

#[derive(Debug, Clone)]
struct UpdateDownloadJobState {
    job_id: String,
    tag: String,
    version: String,
    status: String, // "queued" | "downloading" | "verifying" | "ready" | "error" | "cancelled"
    percent: u8,
    downloaded_mb: f64,
    total_mb: f64,
    speed_mb_s: f64,
    eta_seconds: Option<u64>,
    message: String,
    sha256_verified: bool,
    work_dir: Option<PathBuf>,
    stage_dir: Option<PathBuf>,
    inspection: Option<UpdateZipInspection>,
    cancel_flag: Arc<AtomicBool>,
}

impl UpdateDownloadJobState {
    fn to_event(&self) -> UpdateDownloadProgressEvent {
        UpdateDownloadProgressEvent {
            job_id: self.job_id.clone(),
            tag: self.tag.clone(),
            version: self.version.clone(),
            status: self.status.clone(),
            percent: self.percent,
            downloaded_mb: self.downloaded_mb,
            total_mb: self.total_mb,
            speed_mb_s: self.speed_mb_s,
            eta_seconds: self.eta_seconds,
            message: self.message.clone(),
            sha256_verified: self.sha256_verified,
            inspection: if self.status == "ready" {
                self.inspection.clone()
            } else {
                None
            },
        }
    }
}

fn round_2_decimals(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn bytes_to_mb_2(bytes: u64) -> f64 {
    round_2_decimals(bytes as f64 / (1024.0 * 1024.0))
}

fn utc_now_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Converte una versione SemVer (es. `v2.0.0-alpha.6` o `2.0.0`) in struttura ordinabile.
/// Ordine pre-release: `alpha < beta < rc < stable`.
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);

    let (core, pre_opt) = match without_v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_v, None),
    };

    let mut core_parts = core.split('.');
    let major_s = core_parts.next()?;
    let minor_s = core_parts.next()?;
    let patch_s = core_parts.next()?;
    if core_parts.next().is_some() {
        return None;
    }

    if major_s.is_empty()
        || minor_s.is_empty()
        || patch_s.is_empty()
        || !major_s.bytes().all(|b| b.is_ascii_digit())
        || !minor_s.bytes().all(|b| b.is_ascii_digit())
        || !patch_s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let major = major_s.parse::<u64>().ok()?;
    let minor = minor_s.parse::<u64>().ok()?;
    let patch = patch_s.parse::<u64>().ok()?;

    let Some(pre_raw) = pre_opt else {
        return Some(SemVer {
            major,
            minor,
            patch,
            is_stable: true,
            pre: Vec::new(),
        });
    };

    if pre_raw.is_empty()
        || !pre_raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }

    let mut tokens = Vec::new();
    for part in pre_raw.split('.') {
        if part.is_empty() {
            return None;
        }
        if part.bytes().all(|b| b.is_ascii_digit()) {
            let n = part.parse::<u64>().ok()?;
            tokens.push(PreToken::Numeric(n));
        } else {
            let low = part.to_ascii_lowercase();
            match low.as_str() {
                "alpha" => tokens.push(PreToken::Stage(1)),
                "beta" => tokens.push(PreToken::Stage(2)),
                "rc" => tokens.push(PreToken::Stage(3)),
                _ => tokens.push(PreToken::Text(low)),
            }
        }
    }

    Some(SemVer {
        major,
        minor,
        patch,
        is_stable: false,
        pre: tokens,
    })
}

/// Confronta due versioni SemVer: `"newer"`, `"same"`, `"older"`, oppure `"unknown"`.
pub fn compare_versions(candidate: &str, current: &str) -> &'static str {
    let Some(cand) = parse_semver(candidate) else {
        return "unknown";
    };
    let Some(curr) = parse_semver(current) else {
        return "unknown";
    };
    if cand > curr {
        "newer"
    } else if cand < curr {
        "older"
    } else {
        "same"
    }
}

/// Restituisce `true` solo se `candidate` è strettamente più recente di `current`.
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(cand), Some(curr)) => cand > curr,
        _ => false,
    }
}

fn normalize_semver_string(raw: &str) -> Option<String> {
    if parse_semver(raw).is_none() {
        return None;
    }
    let trimmed = raw.trim();
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    Some(without_v.to_string())
}

/// Verifica nomi sicuri `LEGGIMI_*.txt` o `LEGGIMI_*.md` (solo ASCII alfanumerico + `_`, `-`, `.`).
pub fn is_safe_leggimi_filename(name: &str) -> bool {
    let stem = if let Some(s) = name.strip_suffix(".txt") {
        s
    } else if let Some(s) = name.strip_suffix(".md") {
        s
    } else {
        return false;
    };
    let Some(suffix) = stem.strip_prefix("LEGGIMI_") else {
        return false;
    };
    if suffix.is_empty() || name.contains("..") {
        return false;
    }
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Allowlist rigorosa V2: sono ammessi solo i file radice dell'applicazione portatile.
/// Qualsiasi file in `data/`, `models/`, `runtime/`, `.env`, `.git/` o sottocartelle viene escluso.
pub fn is_allowlisted_rel_parts(rel_parts: &[&str]) -> bool {
    if rel_parts.len() != 1 {
        return false;
    }
    let name = rel_parts[0];
    ALLOWED_EXACT_ROOT_FILES.contains(&name) || is_safe_leggimi_filename(name)
}

fn normalize_zip_entry_parts(raw_name: &str) -> Result<Vec<&str>, String> {
    if raw_name.is_empty() || raw_name.contains('\0') {
        return Err("Percorso non valido all'interno del pacchetto ZIP.".to_string());
    }
    if raw_name.contains('\\') {
        return Err("Il pacchetto ZIP contiene separatori Windows non consentiti.".to_string());
    }
    if raw_name.contains(':') {
        return Err(
            "Il pacchetto ZIP contiene caratteri di unità o stream (':') non consentiti."
                .to_string(),
        );
    }
    if raw_name.starts_with('/') {
        return Err("Il pacchetto ZIP contiene un percorso assoluto non consentito.".to_string());
    }
    let parts: Vec<&str> = raw_name.split('/').filter(|s| !s.is_empty()).collect();
    if parts.iter().any(|p| *p == "." || *p == "..") {
        return Err("Il pacchetto ZIP contiene un tentativo di path traversal ('..').".to_string());
    }
    Ok(parts)
}

fn detect_zip_root_prefix(all_parts: &[Vec<&str>]) -> Option<String> {
    if all_parts.is_empty() || !all_parts.iter().any(|p| p.len() >= 2) {
        return None;
    }
    let first_segments: BTreeSet<&str> = all_parts
        .iter()
        .filter_map(|p| p.first().copied())
        .collect();
    if first_segments.len() != 1 {
        return None;
    }
    let sole = first_segments.into_iter().next()?;
    if FORBIDDEN_TOP_PREFIXES
        .iter()
        .any(|f| sole.eq_ignore_ascii_case(f))
    {
        return None;
    }
    if is_allowlisted_rel_parts(&[sole]) {
        return None;
    }
    Some(sole.to_string())
}

fn read_zip_entry_text_limited<R: Read + io::Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
    max_bytes: u64,
) -> Result<String, String> {
    let entry = archive
        .by_index(index)
        .map_err(|e| format!("Errore lettura voce ZIP #{index}: {e}"))?;
    let mut buf = Vec::new();
    let mut limited = entry.take(max_bytes.saturating_add(1));
    limited
        .read_to_end(&mut buf)
        .map_err(|e| format!("Errore lettura testo nello ZIP: {e}"))?;
    if buf.len() as u64 > max_bytes {
        return Err("File di metadati troppo grande all'interno del pacchetto ZIP.".to_string());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn extract_semver_from_label(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    for i in 0..bytes.len() {
        let valid_boundary =
            i == 0 || matches!(bytes[i - 1], b'-' | b'_' | b' ' | b'v' | b'V' | b'[' | b'/');
        if !valid_boundary || !bytes[i].is_ascii_digit() {
            continue;
        }
        let rest = &text[i..];
        let mut idx = 0;
        let mut dot_count = 0;
        let mut digit_run = 0;
        while idx < rest.len() {
            let b = rest.as_bytes()[idx];
            if b.is_ascii_digit() {
                digit_run += 1;
                idx += 1;
            } else if b == b'.' && digit_run > 0 && dot_count < 2 {
                dot_count += 1;
                digit_run = 0;
                idx += 1;
            } else {
                break;
            }
        }
        if dot_count != 2 || digit_run == 0 {
            continue;
        }
        let core = &rest[..idx];
        let after_core = &rest[idx..];
        if let Some(pre_rest) = after_core.strip_prefix('-') {
            let mut end = 0;
            while end < pre_rest.len() {
                let b = pre_rest.as_bytes()[end];
                if b.is_ascii_alphanumeric() || b == b'.' || b == b'-' {
                    end += 1;
                } else {
                    break;
                }
            }
            let pre_raw = &pre_rest[..end];
            // Taglia eventuali suffissi piattaforma/packaging (es. -win64-portable)
            let mut pre_segments: Vec<&str> = Vec::new();
            for seg in pre_raw.split('-') {
                if seg.is_empty()
                    || NON_PRERELEASE_FILENAME_TOKENS
                        .iter()
                        .any(|tok| seg.eq_ignore_ascii_case(tok))
                {
                    break;
                }
                pre_segments.push(seg);
            }
            if !pre_segments.is_empty() {
                let candidate = format!("{core}-{}", pre_segments.join("-"));
                if let Some(norm) = normalize_semver_string(&candidate) {
                    return Some(norm);
                }
            }
        }
        if let Some(norm) = normalize_semver_string(core) {
            return Some(norm);
        }
    }
    None
}

fn extract_version_from_leggimi_text(text: &str) -> Option<String> {
    let first_line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    if !first_line
        .to_ascii_lowercase()
        .contains("ai chara-play")
    {
        return None;
    }
    extract_semver_from_label(first_line)
}

fn parse_changelog_header_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let after_hashes = trimmed.strip_prefix("##")?.trim_start();
    let after_open = after_hashes.strip_prefix('[')?;
    let close_idx = after_open.find(']')?;
    let ver_raw = after_open[..close_idx].trim();
    let rest = after_open[close_idx + 1..].trim();
    let date = rest.strip_prefix('-').map(str::trim).unwrap_or("").to_string();
    let ver = normalize_semver_string(ver_raw)?;
    Some((ver, date))
}

fn extract_version_from_changelog_text(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some((ver, _)) = parse_changelog_header_line(line) {
            return Some(ver);
        }
    }
    None
}

/// Calcola il checksum SHA-256 esadecimale minuscolo di un file su disco.
pub fn compute_sha256(file_path: &Path) -> Result<String, String> {
    let mut file =
        File::open(file_path).map_err(|e| format!("Impossibile aprire file per SHA-256: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Errore lettura file durante calcolo SHA-256: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn find_sha256_hex_in_line(line: &str) -> Option<String> {
    let mut run_start: Option<usize> = None;
    let bytes = line.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b.is_ascii_hexdigit() {
            if run_start.is_none() {
                run_start = Some(idx);
            }
        } else if let Some(start) = run_start.take() {
            if idx - start == 64 {
                return Some(line[start..idx].to_ascii_lowercase());
            }
        }
    }
    if let Some(start) = run_start {
        if bytes.len() - start == 64 {
            return Some(line[start..].to_ascii_lowercase());
        }
    }
    None
}

/// Estrae il digest SHA-256 (64 hex) dal testo di un file `.sha256`, abbinando il nome file se fornito.
pub fn parse_sha256_text(text: &str, expected_filename: Option<&str>) -> Option<String> {
    if let Some(fname) = expected_filename {
        let target = fname.trim().to_ascii_lowercase();
        if !target.is_empty() {
            for line in text.lines() {
                if line.to_ascii_lowercase().contains(&target) {
                    if let Some(hex) = find_sha256_hex_in_line(line) {
                        return Some(hex);
                    }
                }
            }
        }
    }
    for line in text.lines() {
        if let Some(hex) = find_sha256_hex_in_line(line) {
            return Some(hex);
        }
    }
    None
}

/// Verifica obbligatoria dell'integrità SHA-256 tra un file scaricato e il contenuto del file `.sha256`.
pub fn verify_zip_sha256(
    zip_path: &Path,
    sha256_text: &str,
    expected_filename: Option<&str>,
) -> Result<String, String> {
    let expected = parse_sha256_text(sha256_text, expected_filename).ok_or_else(|| {
        "Verifica integrità SHA-256 fallita: il file .sha256 ufficiale non contiene un digest valido."
            .to_string()
    })?;
    let actual = compute_sha256(zip_path)?;
    if expected != actual {
        return Err(
            "Verifica integrità SHA-256 fallita: il pacchetto scaricato non corrisponde al checksum ufficiale."
                .to_string(),
        );
    }
    Ok(actual)
}

/// Valida e ispeziona un pacchetto `.zip` di AI Chara-Play senza estrarre file sull'app.
pub fn inspect_update_zip(
    zip_path: &Path,
    current_version: &str,
) -> Result<UpdateZipInspection, String> {
    inspect_update_zip_with_limits(
        zip_path,
        current_version,
        MAX_UPDATE_ZIP_BYTES,
        MAX_UPDATE_UNCOMPRESSED_BYTES,
        MAX_UPDATE_ZIP_FILES,
    )
}

pub fn inspect_update_zip_with_limits(
    zip_path: &Path,
    current_version: &str,
    max_zip_bytes: u64,
    max_uncompressed_bytes: u64,
    max_zip_files: usize,
) -> Result<UpdateZipInspection, String> {
    if !zip_path.is_file() {
        return Err("Il file ZIP selezionato non esiste.".to_string());
    }
    let has_zip_ext = zip_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("zip"))
        .unwrap_or(false);
    if !has_zip_ext {
        return Err("Seleziona un file di aggiornamento con estensione .zip.".to_string());
    }

    let meta = fs::metadata(zip_path)
        .map_err(|e| format!("Impossibile leggere i metadati del file ZIP: {e}"))?;
    let zip_size = meta.len();
    if zip_size == 0 || zip_size > max_zip_bytes {
        return Err(format!(
            "Dimensione pacchetto ZIP non valida (massimo consentito: {} MB).",
            max_zip_bytes / (1024 * 1024)
        ));
    }

    let file = File::open(zip_path)
        .map_err(|e| format!("Impossibile aprire il file ZIP selezionato: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|_| {
        "Il file selezionato non è un archivio ZIP valido o è danneggiato.".to_string()
    })?;

    let entry_count = archive.len();
    if entry_count == 0 {
        return Err("Il pacchetto ZIP è vuoto.".to_string());
    }
    if entry_count > max_zip_files {
        return Err(
            "Il pacchetto ZIP supera il limite massimo di file consentito.".to_string(),
        );
    }

    let mut total_uncompressed: u64 = 0;
    let mut raw_file_entries: Vec<(usize, Vec<String>)> = Vec::new();

    for i in 0..entry_count {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Errore lettura voce ZIP #{i}: {e}"))?;

        if entry.is_symlink() {
            return Err(
                "Il pacchetto ZIP contiene collegamenti simbolici non consentiti.".to_string(),
            );
        }
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err(
                    "Il pacchetto ZIP contiene collegamenti simbolici non consentiti.".to_string(),
                );
            }
        }

        let raw_name = entry.name().to_string();
        let parts_owned: Vec<String> = normalize_zip_entry_parts(&raw_name)?
            .into_iter()
            .map(str::to_string)
            .collect();

        if entry.enclosed_name().is_none() {
            return Err(
                "Il pacchetto ZIP contiene un percorso non sicuro (zip-slip).".to_string(),
            );
        }

        if parts_owned.is_empty() || entry.is_dir() {
            continue;
        }

        total_uncompressed = total_uncompressed.saturating_add(entry.size());
        if total_uncompressed > max_uncompressed_bytes {
            return Err(
                "Il pacchetto ZIP supera la dimensione massima decompressa consentita.".to_string(),
            );
        }

        raw_file_entries.push((i, parts_owned));
    }

    if raw_file_entries.is_empty() {
        return Err("Il pacchetto ZIP non contiene file dell'applicazione.".to_string());
    }

    let raw_parts_refs: Vec<Vec<&str>> = raw_file_entries
        .iter()
        .map(|(_, parts)| parts.iter().map(String::as_str).collect())
        .collect();
    let prefix = detect_zip_root_prefix(&raw_parts_refs);

    let mut normalized_indices: HashMap<String, usize> = HashMap::new();
    let mut will_update_set: BTreeSet<String> = BTreeSet::new();
    let mut leggimi_candidates: Vec<(String, usize)> = Vec::new();

    for (idx, parts) in &raw_file_entries {
        let rel_slice: &[String] = match prefix.as_deref() {
            Some(p) if parts.first().map(String::as_str) == Some(p) => &parts[1..],
            _ => parts.as_slice(),
        };
        if rel_slice.is_empty() {
            continue;
        }
        let rel_refs: Vec<&str> = rel_slice.iter().map(String::as_str).collect();
        let rel_posix = rel_refs.join("/");
        normalized_indices.insert(rel_posix.clone(), *idx);

        if is_allowlisted_rel_parts(&rel_refs) {
            let root_name = rel_refs[0].to_string();
            will_update_set.insert(root_name.clone());
            if is_safe_leggimi_filename(&root_name) {
                leggimi_candidates.push((root_name, *idx));
            }
        }
    }

    if !normalized_indices.contains_key("AI-Chara-Play.exe") {
        return Err(
            "Questo archivio ZIP non sembra un pacchetto valido di AI Chara-Play (manca AI-Chara-Play.exe)."
                .to_string(),
        );
    }

    // Estrazione affidabile della versione con priorità:
    // (1) version.txt, (2) LEGGIMI_*.txt/md, (3) CHANGELOG.md, (4) cartella wrapper o nome file .zip
    let mut target_version: Option<String> = None;

    if let Some(&idx) = normalized_indices.get("version.txt") {
        let txt = read_zip_entry_text_limited(&mut archive, idx, 4096)?;
        if let Some(first_non_empty) = txt.lines().map(str::trim).find(|l| !l.is_empty()) {
            target_version = normalize_semver_string(first_non_empty);
        }
    }

    if target_version.is_none() && !leggimi_candidates.is_empty() {
        leggimi_candidates.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, idx) in &leggimi_candidates {
            let txt = read_zip_entry_text_limited(&mut archive, *idx, 8192)?;
            if let Some(ver) = extract_version_from_leggimi_text(&txt) {
                target_version = Some(ver);
                break;
            }
        }
    }

    if target_version.is_none() {
        if let Some(&idx) = normalized_indices.get("CHANGELOG.md") {
            let txt = read_zip_entry_text_limited(&mut archive, idx, 256 * 1024)?;
            target_version = extract_version_from_changelog_text(&txt);
        }
    }

    if target_version.is_none() {
        if let Some(ref wrapper) = prefix {
            target_version = extract_semver_from_label(wrapper);
        }
    }

    if target_version.is_none() {
        if let Some(stem) = zip_path.file_stem().and_then(|s| s.to_str()) {
            target_version = extract_semver_from_label(stem);
        }
    }

    let version = target_version.ok_or_else(|| {
        "Impossibile individuare un numero di versione SemVer valido nel pacchetto ZIP."
            .to_string()
    })?;

    let comparison = compare_versions(&version, current_version).to_string();
    let warning = match comparison.as_str() {
        "same" => format!(
            "Il pacchetto contiene la stessa versione già installata (v{version}). Puoi comunque proseguire per reinstallare i file del programma."
        ),
        "older" => format!(
            "Attenzione: il pacchetto contiene una versione precedente (v{version}) rispetto a quella attuale (v{current_version})."
        ),
        _ => String::new(),
    };

    let canonical_zip = fs::canonicalize(zip_path).unwrap_or_else(|_| zip_path.to_path_buf());
    let file_name = zip_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("update.zip")
        .to_string();

    Ok(UpdateZipInspection {
        valid: true,
        file_path: path_to_display_string(&canonical_zip),
        file_name,
        version,
        current_version: current_version.to_string(),
        comparison,
        size_mb: bytes_to_mb_2(zip_size),
        file_count: will_update_set.len(),
        will_update: will_update_set.into_iter().collect(),
        protected_dirs: PROTECTED_USER_DIRS.iter().map(|s| s.to_string()).collect(),
        sha256: compute_sha256(zip_path)?,
        warning,
    })
}

/// Estrae nello staging esclusivamente i file radice in allowlist con controllo streaming anti zip-bomb.
pub fn extract_allowlisted_update_zip(
    zip_path: &Path,
    stage_dir: &Path,
    current_version: &str,
) -> Result<(UpdateZipInspection, usize, PathBuf), String> {
    let inspection = inspect_update_zip(zip_path, current_version)?;

    fs::create_dir_all(stage_dir)
        .map_err(|e| format!("Impossibile creare la cartella di staging: {e}"))?;
    let canonical_stage = fs::canonicalize(stage_dir)
        .map_err(|e| format!("Impossibile verificare la cartella di staging: {e}"))?;

    let file = File::open(zip_path)
        .map_err(|e| format!("Impossibile aprire il file ZIP per estrazione: {e}"))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Archivio ZIP non valido durante estrazione: {e}"))?;

    let mut raw_entries: Vec<(usize, Vec<String>)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Errore lettura voce ZIP #{i}: {e}"))?;
        if entry.is_symlink() {
            return Err("Collegamento simbolico non consentito nello ZIP.".to_string());
        }
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err("Collegamento simbolico non consentito nello ZIP.".to_string());
            }
        }
        let raw_name = entry.name().to_string();
        let parts: Vec<String> = normalize_zip_entry_parts(&raw_name)?
            .into_iter()
            .map(str::to_string)
            .collect();
        if entry.enclosed_name().is_none() {
            return Err("Percorso ZIP non sicuro (zip-slip) bloccato.".to_string());
        }
        if parts.is_empty() || entry.is_dir() {
            continue;
        }
        raw_entries.push((i, parts));
    }

    let raw_parts_refs: Vec<Vec<&str>> = raw_entries
        .iter()
        .map(|(_, parts)| parts.iter().map(String::as_str).collect())
        .collect();
    let prefix = detect_zip_root_prefix(&raw_parts_refs);

    let mut extracted_files: usize = 0;
    let mut extracted_bytes: u64 = 0;

    for (idx, parts) in raw_entries {
        let rel_slice: &[String] = match prefix.as_deref() {
            Some(p) if parts.first().map(String::as_str) == Some(p) => &parts[1..],
            _ => parts.as_slice(),
        };
        if rel_slice.is_empty() {
            continue;
        }
        let rel_refs: Vec<&str> = rel_slice.iter().map(String::as_str).collect();
        if !is_allowlisted_rel_parts(&rel_refs) {
            continue;
        }

        let target = canonical_stage.join(rel_refs[0]);
        if let Ok(meta) = fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err("Destinazione symlink bloccata in staging.".to_string());
            }
        }

        let remaining = MAX_UPDATE_UNCOMPRESSED_BYTES.saturating_sub(extracted_bytes);
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("Errore estrazione voce ZIP #{idx}: {e}"))?;
        if entry.size() > remaining {
            return Err(
                "Il pacchetto ZIP supera la dimensione massima decompressa consentita.".to_string(),
            );
        }

        let mut out_file = File::create(&target)
            .map_err(|e| format!("Impossibile scrivere file estratto nello staging: {e}"))?;
        let mut limited_reader = entry.take(remaining.saturating_add(1));
        let copied = io::copy(&mut limited_reader, &mut out_file)
            .map_err(|e| format!("Errore scrittura file estratto nello staging: {e}"))?;
        drop(out_file);

        if copied > remaining {
            let _ = fs::remove_file(&target);
            return Err(
                "Il pacchetto ZIP supera la dimensione massima decompressa reale consentita."
                    .to_string(),
            );
        }

        let canonical_target = fs::canonicalize(&target)
            .map_err(|e| format!("Errore verifica percorso estratto: {e}"))?;
        if !canonical_target.starts_with(&canonical_stage) {
            let _ = fs::remove_file(&target);
            return Err("Tentativo di scrittura fuori dalla cartella di staging.".to_string());
        }

        extracted_bytes = extracted_bytes.saturating_add(copied);
        extracted_files += 1;
    }

    if !canonical_stage.join("AI-Chara-Play.exe").is_file() {
        return Err("Impossibile trovare AI-Chara-Play.exe nello staging estratto.".to_string());
    }

    Ok((inspection, extracted_files, canonical_stage))
}

/// Estrae la cronologia versioni dal testo di un file `CHANGELOG.md`.
pub fn parse_changelog_text(text: &str, max_entries: usize) -> Vec<ReleaseInfo> {
    let mut entries = Vec::new();
    let mut current: Option<ReleaseInfo> = None;
    let mut body_lines: Vec<String> = Vec::new();

    let flush = |curr_opt: &mut Option<ReleaseInfo>,
                 lines: &mut Vec<String>,
                 out: &mut Vec<ReleaseInfo>| {
        if let Some(mut item) = curr_opt.take() {
            let clean_body = lines.join("\n").trim().to_string();
            let highlights: Vec<String> = lines
                .iter()
                .filter_map(|ln| {
                    let s = ln.trim();
                    s.strip_prefix("- ")
                        .or_else(|| s.strip_prefix("* "))
                        .map(|t| t.trim().to_string())
                })
                .take(6)
                .collect();
            item.notes = clean_body;
            item.highlights = highlights;
            out.push(item);
            lines.clear();
        }
    };

    for line in text.lines() {
        if let Some((ver, date)) = parse_changelog_header_line(line) {
            flush(&mut current, &mut body_lines, &mut entries);
            current = Some(ReleaseInfo {
                tag: format!("v{ver}"),
                name: format!("AI Chara-Play v{ver}"),
                is_prerelease: ver.contains('-'),
                version: ver,
                published_at: date,
                source: "local".to_string(),
                notes: String::new(),
                highlights: Vec::new(),
                url: String::new(),
                download_url: String::new(),
                download_name: String::new(),
                download_size_mb: None,
                sha256_url: String::new(),
                sha256_name: String::new(),
            });
        } else if current.is_some() {
            body_lines.push(line.to_string());
        }
    }

    flush(&mut current, &mut body_lines, &mut entries);
    entries.truncate(max_entries);
    entries
}

/// Legge `root_dir/CHANGELOG.md` se presente, altrimenti usa il CHANGELOG incorporato nel binario.
pub fn parse_local_changelog(root_dir: &Path, max_entries: usize) -> Vec<ReleaseInfo> {
    let disk_path = root_dir.join("CHANGELOG.md");
    if disk_path.is_file() {
        if let Ok(text) = fs::read_to_string(&disk_path) {
            let parsed = parse_changelog_text(&text, max_entries);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    parse_changelog_text(EMBEDDED_CHANGELOG, max_entries)
}

fn has_explicit_port(url: &str) -> bool {
    if let Some((_, after_scheme)) = url.split_once("://") {
        let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        return authority.contains(':');
    }
    false
}

/// Consente solo URL HTTPS ufficiali verso `https://github.com/<repo>/...` senza porte, credenziali o `..`.
pub fn is_allowed_github_repo_url(url: &str, repo: &str) -> bool {
    if url.is_empty()
        || url.contains('\\')
        || url.bytes().any(|b| b < 32 || b.is_ascii_whitespace())
        || has_explicit_port(url)
    {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https"
        || !parsed
            .host_str()
            .map(|h| h.eq_ignore_ascii_case("github.com"))
            .unwrap_or(false)
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let raw_path = parsed.path();
    if raw_path.contains('\\') || raw_path.contains('\0') {
        return false;
    }
    let low_path = raw_path.to_ascii_lowercase();
    if low_path.contains("%5c") || low_path.contains("%00") {
        return false;
    }
    for seg in raw_path.split('/') {
        let low_seg = seg.to_ascii_lowercase();
        if seg == "."
            || seg == ".."
            || low_seg == "%2e"
            || low_seg == "%2e%2e"
            || low_seg.contains("..")
        {
            return false;
        }
    }
    let exact_repo = format!("/{repo}");
    let prefix_repo = format!("/{repo}/");
    raw_path == exact_repo || raw_path.starts_with(&prefix_repo)
}

/// Consente redirect HTTPS esclusivamente verso host CDN ufficiali GitHub senza porte o credenziali.
pub fn is_allowed_download_redirect_url(url: &str) -> bool {
    if url.is_empty()
        || url.contains('\\')
        || url.bytes().any(|b| b < 32 || b.is_ascii_whitespace())
        || has_explicit_port(url)
    {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https"
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_low = host.to_ascii_lowercase();
    ALLOWED_DOWNLOAD_HOSTS.contains(&host_low.as_str())
}

fn build_github_api_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("Impossibile inizializzare il client HTTPS GitHub: {e}"))
}

fn build_github_download_client() -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 5 {
            return attempt.error("Troppi reindirizzamenti durante il download da GitHub.");
        }
        let target_url = attempt.url().as_str();
        if !is_allowed_download_redirect_url(target_url) {
            return attempt
                .error("Redirect di download bloccato per sicurezza (host non autorizzato).");
        }
        attempt.follow()
    });

    reqwest::Client::builder()
        .https_only(true)
        .redirect(policy)
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Impossibile inizializzare il client di download HTTPS: {e}"))
}

pub fn normalize_github_release(item: &Value, repo: &str) -> Option<ReleaseInfo> {
    let obj = item.as_object()?;
    if obj.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let tag = obj
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let version = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(&tag)
        .to_string();

    let raw_html = obj.get("html_url").and_then(|v| v.as_str()).unwrap_or("");
    let html_url = if is_allowed_github_repo_url(raw_html, repo) {
        raw_html.to_string()
    } else {
        format!("https://github.com/{repo}/releases")
    };

    let mut zip_assets: Vec<(String, String, Option<f64>)> = Vec::new();
    let mut sha_assets: Vec<(String, String)> = Vec::new();

    if let Some(assets) = obj.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let Some(a_obj) = asset.as_object() else {
                continue;
            };
            let name = a_obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let dl = a_obj
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if name.is_empty() || !is_allowed_github_repo_url(dl, repo) {
                continue;
            }
            let low = name.to_ascii_lowercase();
            if low.ends_with(".zip") {
                let size_mb = a_obj
                    .get("size")
                    .and_then(|v| v.as_u64())
                    .filter(|&sz| sz > 0)
                    .map(bytes_to_mb_2);
                zip_assets.push((name.to_string(), dl.to_string(), size_mb));
            } else if low.ends_with(".sha256") {
                sha_assets.push((name.to_string(), dl.to_string()));
            }
        }
    }

    // Preferisce il pacchetto portatile Windows se presenti più archivi .zip
    let chosen_zip = zip_assets
        .iter()
        .find(|(name, _, _)| {
            let low = name.to_ascii_lowercase();
            low.contains("win") || low.contains("portable")
        })
        .or_else(|| zip_assets.first())
        .cloned();

    let (download_name, download_url, download_size_mb) = match chosen_zip {
        Some((n, u, sz)) => (n, u, sz),
        None => (String::new(), String::new(), None),
    };

    // Abbina preferibilmente il .sha256 specifico dello ZIP selezionato
    let chosen_sha = if !download_name.is_empty() {
        let zip_sha_prefix = format!("{}.sha256", download_name.to_ascii_lowercase());
        sha_assets
            .iter()
            .find(|(n, _)| n.to_ascii_lowercase() == zip_sha_prefix)
            .or_else(|| {
                sha_assets
                    .iter()
                    .find(|(n, _)| n.to_ascii_lowercase().contains("win"))
            })
            .or_else(|| sha_assets.first())
            .cloned()
    } else {
        sha_assets.first().cloned()
    };

    let (sha256_name, sha256_url) = chosen_sha.unwrap_or_default();

    let body = obj
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let highlights: Vec<String> = body
        .lines()
        .filter_map(|ln| {
            let s = ln.trim();
            s.strip_prefix("- ")
                .or_else(|| s.strip_prefix("* "))
                .map(|t| t.trim().to_string())
        })
        .take(6)
        .collect();

    let published_raw = obj
        .get("published_at")
        .or_else(|| obj.get("created_at"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let published_at = published_raw
        .get(..10)
        .unwrap_or(published_raw)
        .to_string();

    let is_prerelease = obj
        .get("prerelease")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || version.contains('-');

    let name = obj
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("AI Chara-Play {tag}"));

    Some(ReleaseInfo {
        version,
        tag,
        name,
        published_at,
        source: "github".to_string(),
        is_prerelease,
        notes: body,
        highlights,
        url: html_url,
        download_url,
        download_name,
        download_size_mb,
        sha256_url,
        sha256_name,
    })
}

fn is_inside_cargo_target(path: &Path) -> bool {
    let mut seen_src_tauri = false;
    let components: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    for (idx, comp) in components.iter().enumerate() {
        if comp == "src-tauri" {
            seen_src_tauri = true;
            if components.get(idx + 1).map(String::as_str) == Some("target") {
                return true;
            }
        }
    }
    let _ = seen_src_tauri;
    false
}

pub fn verify_app_root_writable(app_root: &Path) -> Result<PathBuf, String> {
    if is_inside_cargo_target(app_root) {
        return Err(
            "Aggiornamento automatico non consentito dentro la cartella di compilazione target/."
                .to_string(),
        );
    }
    if !app_root.is_dir() {
        return Err("La cartella radice dell'applicazione non esiste.".to_string());
    }
    let canonical_root = fs::canonicalize(app_root)
        .map_err(|e| format!("Impossibile verificare la cartella radice: {e}"))?;
    if is_inside_cargo_target(&canonical_root) {
        return Err(
            "Aggiornamento automatico non consentito dentro la cartella di compilazione target/."
                .to_string(),
        );
    }

    let probe = canonical_root.join(format!(".aicp_write_probe_{}", std::process::id()));
    fs::write(&probe, b"ok").map_err(|_| {
        "La cartella dell'applicazione non è scrivibile. Sposta AI Chara-Play in una cartella utente (es. Desktop o Documenti) per applicare l'aggiornamento."
            .to_string()
    })?;
    let _ = fs::remove_file(&probe);
    Ok(canonical_root)
}

fn powershell_path_from_system_root(system_root: Option<OsString>) -> PathBuf {
    let base = system_root
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    base.join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// Risolve il percorso assoluto di `<SystemRoot>\System32\WindowsPowerShell\v1.0\powershell.exe` (zero CWE-427).
pub fn resolve_system_powershell_path() -> Result<PathBuf, String> {
    let ps_path = powershell_path_from_system_root(std::env::var_os("SystemRoot"));
    if !ps_path.is_file() {
        return Err(
            "Impossibile individuare Windows PowerShell nel percorso di sistema atteso."
                .to_string(),
        );
    }
    Ok(ps_path)
}

/// Prepara il manifest JSON e lo script statico `apply_update.ps1` nella cartella temporanea di lavoro.
pub fn prepare_update_helper(
    app_root: &Path,
    stage_dir: &Path,
    work_dir: &Path,
    current_pid: u32,
    relaunch: bool,
) -> Result<PreparedUpdateHelper, String> {
    let canonical_root = verify_app_root_writable(app_root)?;
    let canonical_stage = fs::canonicalize(stage_dir)
        .map_err(|e| format!("Impossibile verificare la cartella di staging: {e}"))?;
    fs::create_dir_all(work_dir)
        .map_err(|e| format!("Impossibile creare la cartella temporanea di aggiornamento: {e}"))?;
    let canonical_work = fs::canonicalize(work_dir)
        .map_err(|e| format!("Impossibile verificare la cartella temporanea: {e}"))?;

    let mut allow_files_set = BTreeSet::new();
    let entries = fs::read_dir(&canonical_stage)
        .map_err(|e| format!("Impossibile leggere i file estratti nello staging: {e}"))?;
    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("Errore lettura voce staging: {e}"))?;
        let meta = entry
            .metadata()
            .map_err(|e| format!("Errore metadati voce staging: {e}"))?;
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_allowlisted_rel_parts(&[name.as_str()]) {
            allow_files_set.insert(name);
        }
    }

    if !allow_files_set.contains("AI-Chara-Play.exe") {
        return Err(
            "Staging incompleto: AI-Chara-Play.exe non è presente nella cartella estratta."
                .to_string(),
        );
    }

    let allow_files: Vec<String> = allow_files_set.into_iter().collect();
    let backup_dir = canonical_work.join("backup");
    let manifest_path = canonical_work.join("update_manifest.json");
    let script_path = canonical_work.join("apply_update.ps1");

    let manifest = UpdateManifest {
        pid: current_pid,
        app_root: path_to_display_string(&canonical_root),
        stage_dir: path_to_display_string(&canonical_stage),
        backup_dir: path_to_display_string(&backup_dir),
        work_dir: path_to_display_string(&canonical_work),
        relaunch_exe: path_to_display_string(&canonical_root.join("AI-Chara-Play.exe")),
        relaunch,
        allow_files: allow_files.clone(),
    };

    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Errore serializzazione manifest aggiornamento: {e}"))?;
    fs::write(&manifest_path, manifest_json.as_bytes())
        .map_err(|e| format!("Impossibile scrivere update_manifest.json: {e}"))?;
    fs::write(&script_path, POWERSHELL_APPLIER_SCRIPT.as_bytes())
        .map_err(|e| format!("Impossibile scrivere apply_update.ps1: {e}"))?;

    Ok(PreparedUpdateHelper {
        script_path,
        manifest_path,
        allow_files,
    })
}

/// Avvia l'helper PowerShell separato tramite percorso assoluto di sistema (`CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`).
/// Nota Windows: `DETACHED_PROCESS` non va combinato con `CREATE_NO_WINDOW`, altrimenti `powershell.exe` termina subito senza eseguire lo script.
pub fn launch_staged_update(
    app_root: &Path,
    work_dir: &Path,
    stage_dir: &Path,
    relaunch: bool,
    dry_run: bool,
) -> Result<PreparedUpdateHelper, String> {
    if !cfg!(windows) {
        return Err("L'installazione automatica in-place è supportata solo su Windows.".to_string());
    }

    let prepared = prepare_update_helper(
        app_root,
        stage_dir,
        work_dir,
        std::process::id(),
        relaunch,
    )?;

    if !dry_run {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

            let ps_exe = resolve_system_powershell_path()?;
            let mut child = Command::new(&ps_exe)
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &path_to_display_string(&prepared.script_path),
                    "-ManifestPath",
                    &path_to_display_string(&prepared.manifest_path),
                ])
                .current_dir(work_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
                .spawn()
                .map_err(|e| {
                    format!("Impossibile avviare il processo di aggiornamento PowerShell: {e}")
                })?;

            // Verifica rapida anti-uscita immediata: mentre AI-Chara-Play è ancora vivo, l'helper deve restare in attesa.
            std::thread::sleep(std::time::Duration::from_millis(120));
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!(
                    "Il processo di aggiornamento PowerShell si è chiuso inattesamente prima della sostituzione (codice {}).",
                    status.code().unwrap_or(-1)
                ));
            }
        }
    }

    Ok(prepared)
}

pub struct UpdateManager {
    root_dir: PathBuf,
    db: Arc<DatabaseManager>,
    current_version: String,
    github_repo: String,
    jobs: Arc<Mutex<HashMap<String, UpdateDownloadJobState>>>,
}

impl UpdateManager {
    pub fn new(root_dir: PathBuf, db: Arc<DatabaseManager>) -> Self {
        Self::cleanup_stale_temp_dirs();
        Self {
            root_dir,
            db,
            current_version: CURRENT_APP_VERSION.to_string(),
            github_repo: GITHUB_REPO.to_string(),
            jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn with_config(
        root_dir: PathBuf,
        db: Arc<DatabaseManager>,
        current_version: String,
        github_repo: String,
    ) -> Self {
        Self {
            root_dir,
            db,
            current_version,
            github_repo,
            jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn cleanup_stale_temp_dirs() {
        let tmp_root = std::env::temp_dir();
        if let Ok(entries) = fs::read_dir(&tmp_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with("aicp_upd_") {
                    let _ = fs::remove_dir_all(&path);
                }
            }
        }
    }

    fn releases_url(&self) -> String {
        if self.github_repo == GITHUB_REPO {
            GITHUB_RELEASES_URL.to_string()
        } else {
            format!("https://github.com/{}/releases", self.github_repo)
        }
    }

    fn api_releases_url(&self) -> String {
        format!(
            "https://api.github.com/repos/{}/releases?per_page=15",
            self.github_repo
        )
    }

    fn load_saved_state(&self) -> StoredUpdateState {
        if let Ok(Some(val)) = self.db.get_json_preference(DB_UPDATE_STATE_KEY) {
            if let Ok(parsed) = serde_json::from_value::<StoredUpdateState>(val) {
                return parsed;
            }
        }
        StoredUpdateState {
            status: "never_checked".to_string(),
            checked_at: None,
            message: "Nessun controllo effettuato. Clicca «Controlla su GitHub» oppure scegli un file ZIP locale."
                .to_string(),
            update_available: false,
            latest_version: self.current_version.clone(),
            latest_release: None,
            remote_releases: Vec::new(),
        }
    }

    fn save_state(&self, state: &StoredUpdateState) -> Result<(), String> {
        let val = serde_json::to_value(state)
            .map_err(|e| format!("Errore serializzazione stato aggiornamenti: {e}"))?;
        self.db.set_json_preference(DB_UPDATE_STATE_KEY, &val)
    }

    pub fn get_include_prereleases(&self) -> bool {
        if let Ok(Some(val)) = self.db.get_json_preference(DB_UPDATE_INCLUDE_PRERELEASES_KEY) {
            if let Some(b) = val.as_bool() {
                return b;
            }
        }
        self.current_version.contains('-')
    }

    pub fn set_include_prereleases(&self, include: bool) -> Result<UpdatesStatus, String> {
        let val = Value::Bool(include);
        self.db
            .set_json_preference(DB_UPDATE_INCLUDE_PRERELEASES_KEY, &val)?;

        let saved = self.load_saved_state();
        if !saved.remote_releases.is_empty() {
            let checked_at = saved.checked_at.unwrap_or_else(utc_now_iso);
            let recomputed =
                self.compute_state_from_releases(saved.remote_releases, checked_at, include);
            self.save_state(&recomputed)?;
        }
        Ok(self.get_status())
    }

    /// Restituisce lo stato salvato in locale + cronologia `CHANGELOG.md` (zero traffico di rete).
    pub fn get_status(&self) -> UpdatesStatus {
        let saved = self.load_saved_state();
        let include_prereleases = self.get_include_prereleases();
        let local_history = parse_local_changelog(&self.root_dir, 15);
        let effective_latest_release = saved
            .latest_release
            .clone()
            .filter(|r| include_prereleases || !r.is_prerelease);
        let latest_version = if let Some(ref rel) = effective_latest_release {
            rel.version.clone()
        } else if saved.latest_version.trim().is_empty() {
            self.current_version.clone()
        } else if !include_prereleases && saved.latest_version.contains('-') {
            self.current_version.clone()
        } else {
            saved.latest_version.clone()
        };
        let update_available = effective_latest_release.is_some()
            && is_newer_version(&latest_version, &self.current_version);
        let mut status = if saved.status.trim().is_empty() {
            "never_checked".to_string()
        } else {
            saved.status.clone()
        };
        if status == "update_available" && !update_available {
            status = "up_to_date".to_string();
        }
        let message = if saved.message.trim().is_empty() {
            "Clicca «Controlla su GitHub» per verificare se ci sono aggiornamenti online."
                .to_string()
        } else if !include_prereleases
            && saved.latest_release.as_ref().is_some_and(|r| r.is_prerelease)
        {
            "Build pre-release (alpha / rc) disattivate: verranno mostrate e scaricate solo le release stabili."
                .to_string()
        } else {
            saved.message
        };

        UpdatesStatus {
            app_name: "AI Chara-Play".to_string(),
            current_version: self.current_version.clone(),
            github_repo: self.github_repo.clone(),
            releases_url: self.releases_url(),
            status,
            checked_at: saved.checked_at,
            message,
            update_available,
            latest_version,
            latest_release: effective_latest_release,
            remote_releases: saved.remote_releases,
            local_history,
            protected_dirs: PROTECTED_USER_DIRS.iter().map(|s| s.to_string()).collect(),
            supports_in_app_update: cfg!(windows),
            include_prereleases,
        }
    }

    fn compute_state_from_releases(
        &self,
        releases: Vec<ReleaseInfo>,
        checked_at: String,
        include_prereleases: bool,
    ) -> StoredUpdateState {
        if releases.is_empty() {
            return StoredUpdateState {
                status: "no_releases".to_string(),
                checked_at: Some(checked_at),
                message: "Nessuna release pubblicata trovata al momento su GitHub.".to_string(),
                update_available: false,
                latest_version: self.current_version.clone(),
                latest_release: None,
                remote_releases: Vec::new(),
            };
        }

        // Rispetta rigorosamente l'interruttore "Consenti build pre-release (alpha / rc)".
        let eligible: Vec<&ReleaseInfo> = releases
            .iter()
            .filter(|r| include_prereleases || !r.is_prerelease)
            .collect();

        if eligible.is_empty() {
            return StoredUpdateState {
                status: "up_to_date".to_string(),
                checked_at: Some(checked_at),
                message: "Nessuna release stabile trovata al momento su GitHub (build pre-release disattivate).".to_string(),
                update_available: false,
                latest_version: self.current_version.clone(),
                latest_release: None,
                remote_releases: releases,
            };
        }

        // Filtra prioritariamente le release che offrono un pacchetto ZIP + SHA-256 scaricabile
        let downloadable: Vec<&ReleaseInfo> = eligible
            .iter()
            .copied()
            .filter(|r| !r.download_url.is_empty() && !r.sha256_url.is_empty())
            .collect();
        let pool: Vec<&ReleaseInfo> = if downloadable.is_empty() {
            eligible
        } else {
            downloadable
        };

        let latest = pool
            .iter()
            .filter_map(|r| parse_semver(&r.version).map(|sv| (sv, *r)))
            .max_by(|(a, _), (b, _)| a.cmp(b))
            .map(|(_, r)| r.clone())
            .unwrap_or_else(|| pool[0].clone());

        let has_update = is_newer_version(&latest.version, &self.current_version);
        let (status, message) = if has_update {
            let tag_note = if latest.is_prerelease {
                " (pre-release)"
            } else {
                ""
            };
            (
                "update_available".to_string(),
                format!(
                    "Nuova versione disponibile: v{}{tag_note} (attualmente installata: v{}).",
                    latest.version, self.current_version
                ),
            )
        } else {
            (
                "up_to_date".to_string(),
                format!(
                    "AI Chara-Play è aggiornato all'ultima versione disponibile (v{}).",
                    self.current_version
                ),
            )
        };

        StoredUpdateState {
            status,
            checked_at: Some(checked_at),
            message,
            update_available: has_update,
            latest_version: latest.version.clone(),
            latest_release: Some(latest),
            remote_releases: releases,
        }
    }

    pub fn apply_github_payload(
        &self,
        payload: &[Value],
        checked_at: String,
    ) -> Result<UpdatesStatus, String> {
        let releases: Vec<ReleaseInfo> = payload
            .iter()
            .filter_map(|item| normalize_github_release(item, &self.github_repo))
            .collect();

        let include_prereleases = self.get_include_prereleases();
        let state = self.compute_state_from_releases(releases, checked_at, include_prereleases);
        self.save_state(&state)?;
        Ok(self.get_status())
    }

    /// Interroga GitHub Releases su richiesta esplicita dell'utente e salva lo stato in SQLite.
    pub async fn check_for_updates(&self) -> Result<UpdatesStatus, String> {
        let checked_at = utc_now_iso();
        let client = build_github_api_client()?;

        let resp_res = client
            .get(self.api_releases_url())
            .header("Accept", "application/vnd.github+json")
            .header(
                "User-Agent",
                format!("AI-Chara-Play/{}", self.current_version),
            )
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await;

        let resp = match resp_res {
            Ok(r) => r,
            Err(_) => {
                let state = StoredUpdateState {
                    status: "network_error".to_string(),
                    checked_at: Some(checked_at),
                    message: "Impossibile contattare GitHub. Controlla la connessione Internet e riprova.".to_string(),
                    update_available: false,
                    latest_version: self.current_version.clone(),
                    latest_release: None,
                    remote_releases: Vec::new(),
                };
                self.save_state(&state)?;
                return Ok(self.get_status());
            }
        };

        let code = resp.status().as_u16();
        let rate_remaining = resp
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .unwrap_or("");
        if code == 403 && rate_remaining == "0" {
            let state = StoredUpdateState {
                status: "rate_limited".to_string(),
                checked_at: Some(checked_at),
                message: "Limite temporaneo delle richieste API GitHub raggiunto (60 richieste/ora). Riprova tra qualche minuto oppure usa un pacchetto .zip locale.".to_string(),
                update_available: false,
                latest_version: self.current_version.clone(),
                latest_release: None,
                remote_releases: Vec::new(),
            };
            self.save_state(&state)?;
            return Ok(self.get_status());
        }
        if matches!(code, 401 | 403 | 404) {
            let state = StoredUpdateState {
                status: "private_or_unavailable".to_string(),
                checked_at: Some(checked_at),
                message: format!(
                    "La repository GitHub ({}) è attualmente privata o non accessibile pubblicamente. Puoi comunque aggiornare in qualsiasi momento usando un pacchetto .zip locale.",
                    self.github_repo
                ),
                update_available: false,
                latest_version: self.current_version.clone(),
                latest_release: None,
                remote_releases: Vec::new(),
            };
            self.save_state(&state)?;
            return Ok(self.get_status());
        }

        if code != 200 {
            let state = StoredUpdateState {
                status: "error".to_string(),
                checked_at: Some(checked_at),
                message: format!("GitHub ha risposto con stato HTTP {code}. Riprova più tardi."),
                update_available: false,
                latest_version: self.current_version.clone(),
                latest_release: None,
                remote_releases: Vec::new(),
            };
            self.save_state(&state)?;
            return Ok(self.get_status());
        }

        let payload = resp
            .json::<Vec<Value>>()
            .await
            .unwrap_or_default();
        self.apply_github_payload(&payload, checked_at)
    }

    pub fn inspect_local_zip(&self, file_path: &str) -> Result<UpdateZipInspection, String> {
        inspect_update_zip(Path::new(file_path.trim()), &self.current_version)
    }

    pub fn stage_local_zip(
        &self,
        file_path: &str,
    ) -> Result<(PathBuf, PathBuf, UpdateZipInspection), String> {
        let id = new_id("upd");
        let suffix = id.strip_prefix("upd_").unwrap_or(&id);
        let work_dir = std::env::temp_dir().join(format!("aicp_upd_local_{suffix}"));
        let stage_dir = work_dir.join("stage");
        fs::create_dir_all(&work_dir)
            .map_err(|e| format!("Impossibile creare cartella temporanea staging: {e}"))?;

        match extract_allowlisted_update_zip(
            Path::new(file_path.trim()),
            &stage_dir,
            &self.current_version,
        ) {
            Ok((inspection, _, canonical_stage)) => Ok((work_dir, canonical_stage, inspection)),
            Err(err) => {
                let _ = fs::remove_dir_all(&work_dir);
                Err(err)
            }
        }
    }

    fn find_release_by_tag(&self, tag: Option<&str>) -> Option<ReleaseInfo> {
        let saved = self.load_saved_state();
        let wanted = tag.map(str::trim).filter(|s| !s.is_empty());
        let Some(wanted_tag) = wanted else {
            return saved.latest_release;
        };
        if let Some(found) = saved
            .remote_releases
            .into_iter()
            .find(|r| r.tag == wanted_tag)
        {
            return Some(found);
        }
        saved
            .latest_release
            .filter(|r| r.tag == wanted_tag)
    }

    pub fn start_github_download(
        &self,
        app_handle: AppHandle,
        tag: Option<String>,
    ) -> Result<UpdateDownloadStartResult, String> {
        let release = self.find_release_by_tag(tag.as_deref()).ok_or_else(|| {
            "Nessuna release GitHub disponibile in memoria. Clicca prima «Controlla su GitHub»."
                .to_string()
        })?;

        if release.is_prerelease && !self.get_include_prereleases() {
            return Err(
                "Il download delle build pre-release (alpha / rc) è disattivato nelle impostazioni aggiornamenti."
                    .to_string(),
            );
        }

        if release.download_url.is_empty()
            || !is_allowed_github_repo_url(&release.download_url, &self.github_repo)
        {
            return Err(
                "La release selezionata non contiene un pacchetto ZIP valido da scaricare."
                    .to_string(),
            );
        }
        if release.sha256_url.is_empty()
            || !is_allowed_github_repo_url(&release.sha256_url, &self.github_repo)
        {
            return Err(
                "Verifica integrità SHA-256 obbligatoria: la GitHub Release non contiene il file .sha256 ufficiale."
                    .to_string(),
            );
        }

        let job_id = new_id("upd");
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let initial_msg = format!(
            "Scaricamento AI Chara-Play v{} da GitHub Releases...",
            release.version
        );
        let job = UpdateDownloadJobState {
            job_id: job_id.clone(),
            tag: release.tag.clone(),
            version: release.version.clone(),
            status: "downloading".to_string(),
            percent: 0,
            downloaded_mb: 0.0,
            total_mb: release.download_size_mb.unwrap_or(0.0),
            speed_mb_s: 0.0,
            eta_seconds: None,
            message: initial_msg.clone(),
            sha256_verified: false,
            work_dir: None,
            stage_dir: None,
            inspection: None,
            cancel_flag: Arc::clone(&cancel_flag),
        };

        if let Ok(mut guard) = self.jobs.lock() {
            guard.insert(job_id.clone(), job.clone());
        }
        let _ = app_handle.emit(EVENT_UPDATE_DOWNLOAD_PROGRESS, job.to_event());

        let jobs = Arc::clone(&self.jobs);
        let github_repo = self.github_repo.clone();
        let current_version = self.current_version.clone();
        let jid = job_id.clone();

        tauri::async_runtime::spawn(async move {
            run_github_download_worker(
                app_handle,
                jobs,
                jid,
                release,
                github_repo,
                current_version,
                cancel_flag,
            )
            .await;
        });

        Ok(UpdateDownloadStartResult {
            job_id,
            tag: job.tag,
            version: job.version,
            status: "downloading".to_string(),
            message: initial_msg,
        })
    }

    pub fn cancel_github_download(&self, job_id: &str) -> crate::model_manager::CancelDownloadResult {
        let mut cancelled = false;
        let mut dir_to_clean: Option<PathBuf> = None;

        if let Ok(mut guard) = self.jobs.lock() {
            if let Some(job) = guard.get_mut(job_id) {
                job.cancel_flag.store(true, Ordering::SeqCst);
                if matches!(job.status.as_str(), "queued" | "downloading" | "verifying") {
                    job.status = "cancelled".to_string();
                    job.message = "Download aggiornamento annullato dall'utente.".to_string();
                    cancelled = true;
                } else if job.status == "ready" {
                    dir_to_clean = job.work_dir.take();
                    job.stage_dir = None;
                    job.status = "cancelled".to_string();
                    job.message = "Aggiornamento preparato annullato.".to_string();
                    cancelled = true;
                }
            }
        }

        if let Some(dir) = dir_to_clean {
            let _ = fs::remove_dir_all(&dir);
        }

        crate::model_manager::CancelDownloadResult {
            cancelled,
            job_id: job_id.to_string(),
        }
    }

    pub fn get_ready_github_job(&self, job_id: &str) -> Result<StagedGitHubJob, String> {
        let guard = self
            .jobs
            .lock()
            .map_err(|_| "Errore interno accesso coda aggiornamenti.".to_string())?;
        let job = guard
            .get(job_id)
            .ok_or_else(|| "Job di aggiornamento GitHub non trovato.".to_string())?;
        if job.status != "ready" {
            return Err(format!(
                "Il pacchetto GitHub non è ancora pronto (stato attuale: {}).",
                job.status
            ));
        }
        let work_dir = job
            .work_dir
            .clone()
            .ok_or_else(|| "Cartella di lavoro staging mancante.".to_string())?;
        let stage_dir = job
            .stage_dir
            .clone()
            .ok_or_else(|| "Cartella staging mancante.".to_string())?;
        let inspection = job
            .inspection
            .clone()
            .ok_or_else(|| "Metadati pacchetto verificato mancanti.".to_string())?;
        Ok(StagedGitHubJob {
            work_dir,
            stage_dir,
            inspection,
        })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }
}

fn emit_job_snapshot(
    app_handle: &AppHandle,
    jobs: &Arc<Mutex<HashMap<String, UpdateDownloadJobState>>>,
    job_id: &str,
) {
    if let Ok(guard) = jobs.lock() {
        if let Some(job) = guard.get(job_id) {
            let _ = app_handle.emit(EVENT_UPDATE_DOWNLOAD_PROGRESS, job.to_event());
        }
    }
}

async fn download_github_asset_to_file(
    client: &reqwest::Client,
    url: &str,
    github_repo: &str,
    user_agent: &str,
    dest_file: &Path,
    max_bytes: u64,
    cancel_flag: &AtomicBool,
    progress_ctx: Option<(&AppHandle, &Arc<Mutex<HashMap<String, UpdateDownloadJobState>>>, &str)>,
) -> Result<(), String> {
    if !is_allowed_github_repo_url(url, github_repo) {
        return Err("URL di download non appartenente alla repository GitHub ufficiale.".to_string());
    }

    let resp = client
        .get(url)
        .header("User-Agent", user_agent)
        .send()
        .await
        .map_err(|e| format!("Errore di rete durante il download da GitHub: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Download fallito da GitHub (HTTP {}).",
            resp.status().as_u16()
        ));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    if total_bytes > max_bytes {
        return Err("Il file di aggiornamento supera il limite massimo consentito.".to_string());
    }

    if let Some((app_handle, jobs, job_id)) = progress_ctx {
        if total_bytes > 0 {
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(job_id) {
                    j.total_mb = bytes_to_mb_2(total_bytes);
                }
            }
            emit_job_snapshot(app_handle, jobs, job_id);
        }
    }

    let mut out = tokio::fs::File::create(dest_file)
        .await
        .map_err(|e| format!("Impossibile creare file temporaneo download: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut written: u64 = 0;
    let started_at = Instant::now();
    let mut last_emit = Instant::now();

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::SeqCst) {
            drop(out);
            return Err("CANCELLED".to_string());
        }
        let chunk = chunk_res.map_err(|e| format!("Errore lettura dati da GitHub: {e}"))?;
        written = written.saturating_add(chunk.len() as u64);
        if written > max_bytes {
            drop(out);
            return Err("Il file scaricato supera il limite massimo consentito.".to_string());
        }
        out.write_all(&chunk)
            .await
            .map_err(|e| format!("Errore scrittura file scaricato: {e}"))?;

        if let Some((app_handle, jobs, job_id)) = progress_ctx {
            let raw_elapsed = started_at.elapsed().as_secs_f64();
            let elapsed = raw_elapsed.max(0.1);
            let speed = round_2_decimals((written as f64) / (1024.0 * 1024.0) / elapsed);
            let eta = if total_bytes > 0 {
                compute_eta_seconds(written, total_bytes, raw_elapsed)
            } else {
                None
            };
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(job_id) {
                    j.downloaded_mb = bytes_to_mb_2(written);
                    j.speed_mb_s = speed;
                    j.eta_seconds = eta;
                    if total_bytes > 0 {
                        let pct = ((written as f64 / total_bytes as f64) * 100.0).floor() as u8;
                        j.percent = pct.min(99);
                    }
                }
            }
            if last_emit.elapsed() >= Duration::from_millis(250) {
                emit_job_snapshot(app_handle, jobs, job_id);
                last_emit = Instant::now();
            }
        }
    }

    out.flush()
        .await
        .map_err(|e| format!("Errore finalizzazione file scaricato: {e}"))?;
    Ok(())
}

async fn run_github_download_worker(
    app_handle: AppHandle,
    jobs: Arc<Mutex<HashMap<String, UpdateDownloadJobState>>>,
    job_id: String,
    release: ReleaseInfo,
    github_repo: String,
    current_version: String,
    cancel_flag: Arc<AtomicBool>,
) {
    let suffix = job_id.strip_prefix("upd_").unwrap_or(&job_id);
    let work_dir = std::env::temp_dir().join(format!("aicp_upd_gh_{suffix}"));
    let zip_path = work_dir.join("release.zip");
    let sha_path = work_dir.join("release.sha256");
    let stage_dir = work_dir.join("stage");

    let worker_res: Result<(UpdateZipInspection, PathBuf), String> = async {
        fs::create_dir_all(&work_dir)
            .map_err(|e| format!("Impossibile creare la cartella temporanea di download: {e}"))?;

        let client = build_github_download_client()?;
        let user_agent = format!("AI-Chara-Play/{current_version}");

        download_github_asset_to_file(
            &client,
            &release.download_url,
            &github_repo,
            &user_agent,
            &zip_path,
            MAX_UPDATE_ZIP_BYTES,
            &cancel_flag,
            Some((&app_handle, &jobs, &job_id)),
        )
        .await?;

        if cancel_flag.load(Ordering::SeqCst) {
            return Err("CANCELLED".to_string());
        }

        if let Ok(mut guard) = jobs.lock() {
            if let Some(j) = guard.get_mut(&job_id) {
                j.status = "verifying".to_string();
                j.percent = 99;
                j.eta_seconds = None;
                j.message =
                    "Verifica integrità SHA-256 e controllo sicurezza del pacchetto...".to_string();
            }
        }
        emit_job_snapshot(&app_handle, &jobs, &job_id);

        if release.sha256_url.is_empty()
            || !is_allowed_github_repo_url(&release.sha256_url, &github_repo)
        {
            return Err(
                "Verifica integrità SHA-256 obbligatoria: la GitHub Release non contiene il file .sha256 ufficiale."
                    .to_string(),
            );
        }

        download_github_asset_to_file(
            &client,
            &release.sha256_url,
            &github_repo,
            &user_agent,
            &sha_path,
            MAX_SHA256_ASSET_BYTES,
            &cancel_flag,
            None,
        )
        .await?;

        let sha_text = fs::read_to_string(&sha_path)
            .map_err(|e| format!("Impossibile leggere il file .sha256 scaricato: {e}"))?;

        let zp = zip_path.clone();
        let sd = stage_dir.clone();
        let dl_name = release.download_name.clone();
        let cv = current_version.clone();

        let res = tokio::task::spawn_blocking(move || {
            let expected_opt = (!dl_name.is_empty()).then_some(dl_name.as_str());
            verify_zip_sha256(&zp, &sha_text, expected_opt)?;
            let (inspection, _, canonical_stage) = extract_allowlisted_update_zip(&zp, &sd, &cv)?;
            Ok::<(UpdateZipInspection, PathBuf), String>((inspection, canonical_stage))
        })
        .await
        .map_err(|e| format!("Errore thread di verifica ed estrazione ZIP: {e}"))??;
        Ok(res)
    }
    .await;

    match worker_res {
        Ok((inspection, canonical_stage)) => {
            if cancel_flag.load(Ordering::SeqCst) {
                let _ = fs::remove_dir_all(&work_dir);
                return;
            }
            if let Ok(mut guard) = jobs.lock() {
                if let Some(j) = guard.get_mut(&job_id) {
                    j.status = "ready".to_string();
                    j.percent = 100;
                    j.eta_seconds = Some(0);
                    j.sha256_verified = true;
                    j.work_dir = Some(work_dir);
                    j.stage_dir = Some(canonical_stage);
                    j.message = format!(
                        "Pacchetto v{} verificato e pronto per l'installazione (SHA-256 confermato).",
                        inspection.version
                    );
                    j.inspection = Some(inspection);
                }
            }
            emit_job_snapshot(&app_handle, &jobs, &job_id);
        }
        Err(err) => {
            let _ = fs::remove_dir_all(&work_dir);
            if err == "CANCELLED" {
                if let Ok(mut guard) = jobs.lock() {
                    if let Some(j) = guard.get_mut(&job_id) {
                        j.status = "cancelled".to_string();
                        j.eta_seconds = None;
                        j.message = "Download aggiornamento annullato.".to_string();
                    }
                }
            } else {
                if let Ok(mut guard) = jobs.lock() {
                    if let Some(j) = guard.get_mut(&job_id) {
                        j.status = "error".to_string();
                        j.eta_seconds = None;
                        j.message = format!("Aggiornamento non riuscito: {err}");
                    }
                }
            }
            emit_job_snapshot(&app_handle, &jobs, &job_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;
    use std::sync::atomic::AtomicU64;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;

    static UPD_TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempUpdaterDir {
        root: PathBuf,
    }

    impl TempUpdaterDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let seq = UPD_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "aicp_updater_unit_{label}_{}_{}_{}",
                std::process::id(),
                nanos,
                seq
            ));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }
    }

    impl Drop for TempUpdaterDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn create_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let f = File::create(path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        for (name, content) in entries {
            zw.start_file(*name, SimpleFileOptions::default()).unwrap();
            zw.write_all(content).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn semver_prerelease_and_stable_ordering() {
        assert_eq!(compare_versions("2.0.0-alpha.10", "2.0.0-alpha.9"), "newer");
        assert_eq!(compare_versions("2.0.0-beta.1", "2.0.0-alpha.99"), "newer");
        assert_eq!(compare_versions("2.0.0-rc.1", "2.0.0-beta.4"), "newer");
        assert_eq!(compare_versions("2.0.0", "2.0.0-rc.1"), "newer");
        assert_eq!(compare_versions("v2.0.0-alpha.6", "1.1.0-rc.3"), "newer");
        assert_eq!(compare_versions("2.0.0-alpha.6", "2.0.0-alpha.6"), "same");
        assert_eq!(compare_versions("2.0.0-alpha.5", "2.0.0-alpha.6"), "older");
        assert_eq!(compare_versions("invalid", "2.0.0"), "unknown");

        assert!(is_newer_version("2.0.0", "2.0.0-rc.1"));
        assert!(is_newer_version("2.0.0-rc.1", "2.0.0-alpha.6"));
        assert!(is_newer_version("2.0.0-alpha.6", "1.1.0-rc.3"));
        assert!(!is_newer_version("2.0.0-alpha.6", "2.0.0-alpha.6"));
    }

    #[test]
    fn url_and_redirect_allowlists_reject_untrusted_origins() {
        assert!(is_allowed_github_repo_url(
            "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.0.0-alpha.6/pkg.zip",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "http://github.com/Blackstar90210/AI-Chara-Play/releases",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "https://github.com:443/Blackstar90210/AI-Chara-Play/releases",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "https://user@github.com/Blackstar90210/AI-Chara-Play/releases",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "https://github.com/Blackstar90210/AI-Chara-Play/../other/repo",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "https://github.com/Blackstar90210/AI-Chara-Play/%2e%2e/other",
            GITHUB_REPO
        ));
        assert!(!is_allowed_github_repo_url(
            "https://github.com/SomeoneElse/AI-Chara-Play/releases",
            GITHUB_REPO
        ));

        for host in ALLOWED_DOWNLOAD_HOSTS {
            assert!(is_allowed_download_redirect_url(&format!(
                "https://{host}/assets/file.zip"
            )));
        }
        assert!(!is_allowed_download_redirect_url(
            "http://objects.githubusercontent.com/assets/file.zip"
        ));
        assert!(!is_allowed_download_redirect_url(
            "https://objects.githubusercontent.com:8443/assets/file.zip"
        ));
        assert!(!is_allowed_download_redirect_url(
            "https://evil.example.com/file.zip"
        ));
    }

    #[test]
    fn allowlist_permits_only_root_app_files_and_safe_leggimi() {
        assert!(is_allowlisted_rel_parts(&["AI-Chara-Play.exe"]));
        assert!(is_allowlisted_rel_parts(&["WebView2Loader.dll"]));
        assert!(is_allowlisted_rel_parts(&["README.md"]));
        assert!(is_allowlisted_rel_parts(&["CHANGELOG.md"]));
        assert!(is_allowlisted_rel_parts(&["version.txt"]));
        assert!(is_allowlisted_rel_parts(&["LEGGIMI_GUIDA.txt"]));
        assert!(is_allowlisted_rel_parts(&["LEGGIMI_V2-0.md"]));

        assert!(!is_allowlisted_rel_parts(&["LEGGIMI_.txt"]));
        assert!(!is_allowlisted_rel_parts(&["LEGGIMI_a..b.txt"]));
        assert!(!is_allowlisted_rel_parts(&["LEGGIMI_guida.exe"]));
        assert!(!is_allowlisted_rel_parts(&["data", "ai_chara_play.db"]));
        assert!(!is_allowlisted_rel_parts(&["models", "m.gguf"]));
        assert!(!is_allowlisted_rel_parts(&["runtime", "llama-server.exe"]));
        assert!(!is_allowlisted_rel_parts(&[".env"]));
        assert!(!is_allowlisted_rel_parts(&[".git", "config"]));
        assert!(!is_allowlisted_rel_parts(&["sub", "AI-Chara-Play.exe"]));
    }

    #[test]
    fn sha256_verification_and_mismatch_rejection() {
        let tmp = TempUpdaterDir::new("sha");
        let zip_path = tmp.root.join("AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip");
        create_zip(
            &zip_path,
            &[
                ("AI-Chara-Play.exe", b"MZ-EXE"),
                ("version.txt", b"2.0.0-alpha.7\n"),
            ],
        );

        let actual = compute_sha256(&zip_path).expect("sha256");
        assert_eq!(actual.len(), 64);

        let manifest = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.apk\n{actual}  AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip\n"
        );
        let verified = verify_zip_sha256(
            &zip_path,
            &manifest,
            Some("AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip"),
        )
        .expect("sha matches");
        assert_eq!(verified, actual);

        let wrong = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff  AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip\n";
        assert!(verify_zip_sha256(
            &zip_path,
            wrong,
            Some("AI-Chara-Play-v2.0.0-alpha.7-win64-portable.zip"),
        )
        .is_err());

        assert!(verify_zip_sha256(&zip_path, "no-hash-here", None).is_err());
    }

    #[test]
    fn inspect_and_extract_zip_with_wrapper_excludes_protected_dirs() {
        let tmp = TempUpdaterDir::new("wrapper");
        let zip_path = tmp.root.join("update.zip");
        create_zip(
            &zip_path,
            &[
                ("AI-Chara-Play-v2.0.0-alpha.7/AI-Chara-Play.exe", b"MZ-NEW-EXE"),
                ("AI-Chara-Play-v2.0.0-alpha.7/WebView2Loader.dll", b"MZ-DLL"),
                (
                    "AI-Chara-Play-v2.0.0-alpha.7/LEGGIMI_GUIDA.txt",
                    b"AI Chara-Play v2.0.0-alpha.7\nGuida rapida.",
                ),
                ("AI-Chara-Play-v2.0.0-alpha.7/CHANGELOG.md", b"## [2.0.0-alpha.7] - 14.12.2026\n- Test\n"),
                ("AI-Chara-Play-v2.0.0-alpha.7/data/ai_chara_play.db", b"MUST_NOT_EXTRACT"),
                ("AI-Chara-Play-v2.0.0-alpha.7/models/x.gguf", b"MUST_NOT_EXTRACT"),
                ("AI-Chara-Play-v2.0.0-alpha.7/runtime/llama.exe", b"MUST_NOT_EXTRACT"),
                ("AI-Chara-Play-v2.0.0-alpha.7/.env", b"SECRET=1"),
                ("AI-Chara-Play-v2.0.0-alpha.7/.git/HEAD", b"ref: refs/heads/main"),
            ],
        );

        let inspection = inspect_update_zip(&zip_path, "2.0.0-alpha.6").expect("valid zip");
        assert!(inspection.valid);
        assert_eq!(inspection.version, "2.0.0-alpha.7");
        assert_eq!(inspection.comparison, "newer");
        assert_eq!(inspection.warning, "");
        assert_eq!(
            inspection.will_update,
            vec![
                "AI-Chara-Play.exe",
                "CHANGELOG.md",
                "LEGGIMI_GUIDA.txt",
                "WebView2Loader.dll",
            ]
        );
        assert_eq!(inspection.file_count, 4);

        let stage_dir = tmp.root.join("stage");
        let (_, extracted_files, canonical_stage) =
            extract_allowlisted_update_zip(&zip_path, &stage_dir, "2.0.0-alpha.6")
                .expect("extract");
        assert_eq!(extracted_files, 4);
        assert!(canonical_stage.join("AI-Chara-Play.exe").is_file());
        assert!(canonical_stage.join("WebView2Loader.dll").is_file());
        assert!(canonical_stage.join("LEGGIMI_GUIDA.txt").is_file());
        assert!(canonical_stage.join("CHANGELOG.md").is_file());
        assert!(!canonical_stage.join("data").exists());
        assert!(!canonical_stage.join("models").exists());
        assert!(!canonical_stage.join("runtime").exists());
        assert!(!canonical_stage.join(".env").exists());
        assert!(!canonical_stage.join(".git").exists());
    }

    #[test]
    fn inspect_zip_version_fallback_order_and_rejects_security_violations() {
        let tmp = TempUpdaterDir::new("sec");

        // 1. Missing AI-Chara-Play.exe -> rejected
        let missing_exe = tmp.root.join("missing_exe.zip");
        create_zip(&missing_exe, &[("README.md", b"hello"), ("version.txt", b"2.0.0-alpha.7")]);
        assert!(inspect_update_zip(&missing_exe, "2.0.0-alpha.6").is_err());

        // 2. Protected dir only ("data/AI-Chara-Play.exe") must NOT strip "data" as wrapper
        let data_only = tmp.root.join("data_only.zip");
        create_zip(&data_only, &[("data/AI-Chara-Play.exe", b"MZ"), ("data/version.txt", b"2.0.0")]);
        assert!(inspect_update_zip(&data_only, "2.0.0-alpha.6").is_err());

        // 3. Path traversal `..` -> rejected
        let traversal = tmp.root.join("traversal.zip");
        create_zip(&traversal, &[("../AI-Chara-Play.exe", b"MZ")]);
        assert!(inspect_update_zip(&traversal, "2.0.0-alpha.6").is_err());

        // 4. Backslash `\` -> rejected
        let backslash = tmp.root.join("backslash.zip");
        create_zip(&backslash, &[(r"sub\AI-Chara-Play.exe", b"MZ")]);
        assert!(inspect_update_zip(&backslash, "2.0.0-alpha.6").is_err());

        // 5. Symlink POSIX mode 0o120000 -> rejected
        let symlink_zip = tmp.root.join("symlink.zip");
        {
            let f = File::create(&symlink_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default().unix_permissions(0o120777);
            zw.start_file("AI-Chara-Play.exe", opts).unwrap();
            zw.write_all(b"/etc/passwd").unwrap();
            zw.finish().unwrap();
        }
        assert!(inspect_update_zip(&symlink_zip, "2.0.0-alpha.6").is_err());

        // 6. Limite dimensione massima ZIP e limite decompressione
        let named_zip = tmp.root.join("AI-Chara-Play-v2.0.0-rc.2-win64-portable.zip");
        create_zip(&named_zip, &[("AI-Chara-Play.exe", b"MZ"), ("README.md", b"Test content 12345")]);
        assert_eq!(MAX_UPDATE_ZIP_BYTES, 250 * 1024 * 1024);
        assert_eq!(MAX_UPDATE_UNCOMPRESSED_BYTES, 600 * 1024 * 1024);
        assert!(inspect_update_zip_with_limits(&named_zip, "2.0.0-alpha.6", 10, 1024, 10).is_err());
        assert!(inspect_update_zip_with_limits(&named_zip, "2.0.0-alpha.6", 1024 * 1024, 5, 10).is_err());

        // Version fallback from filename when only AI-Chara-Play.exe is inside
        let only_exe_zip = tmp.root.join("AI-Chara-Play-v2.0.0-rc.3-win64-portable.zip");
        create_zip(&only_exe_zip, &[("AI-Chara-Play.exe", b"MZ")]);
        let insp_named = inspect_update_zip(&only_exe_zip, "2.0.0-alpha.6").expect("filename version");
        assert_eq!(insp_named.version, "2.0.0-rc.3");
        assert_eq!(insp_named.comparison, "newer");
    }

    #[test]
    fn github_payload_normalization_and_state_persistence() {
        use crate::portable::PortablePaths;
        let tmp = TempUpdaterDir::new("gh_state");
        let paths = PortablePaths::from_root(tmp.root.join("app"));
        paths.ensure_directories().unwrap();
        let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
        let mgr = UpdateManager::with_config(
            paths.root_dir.clone(),
            Arc::new(db),
            "2.0.0-alpha.6".to_string(),
            GITHUB_REPO.to_string(),
        );

        let initial = mgr.get_status();
        assert_eq!(initial.status, "never_checked");
        assert!(!initial.update_available);
        assert!(!initial.local_history.is_empty());

        let payload = vec![
            json!({
                "tag_name": "v2.0.0-rc.1",
                "name": "v2.0.0-rc.1",
                "prerelease": true,
                "draft": false,
                "published_at": "2026-12-15T10:00:00Z",
                "html_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/tag/v2.0.0-rc.1",
                "body": "- Nuova regia avanzata",
                "assets": [
                    {
                        "name": "AI-Chara-Play-v2.0.0-rc.1-win64-portable.zip",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.0.0-rc.1/AI-Chara-Play-v2.0.0-rc.1-win64-portable.zip",
                        "size": 10485760
                    },
                    {
                        "name": "AI-Chara-Play-v2.0.0-rc.1-win64-portable.zip.sha256",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.0.0-rc.1/AI-Chara-Play-v2.0.0-rc.1-win64-portable.zip.sha256",
                        "size": 128
                    }
                ]
            }),
            json!({
                "tag_name": "v9.9.9",
                "draft": true,
                "assets": []
            }),
        ];

        let status = mgr
            .apply_github_payload(&payload, "2026-12-15T10:05:00Z".to_string())
            .expect("apply payload");
        assert_eq!(status.status, "update_available");
        assert!(status.update_available);
        assert_eq!(status.latest_version, "2.0.0-rc.1");
        assert_eq!(status.remote_releases.len(), 1); // draft filtrato
        let latest = status.latest_release.unwrap();
        assert_eq!(
            latest.sha256_name,
            "AI-Chara-Play-v2.0.0-rc.1-win64-portable.zip.sha256"
        );
    }

    #[test]
    fn prepare_update_helper_creates_valid_manifest_and_static_script() {
        let tmp = TempUpdaterDir::new("helper");
        let app_root = tmp.root.join("app_root");
        let stage_dir = tmp.root.join("stage");
        let work_dir = tmp.root.join("work");
        fs::create_dir_all(&app_root).unwrap();
        fs::create_dir_all(&stage_dir).unwrap();
        fs::write(stage_dir.join("AI-Chara-Play.exe"), b"MZ-NEW").unwrap();
        fs::write(stage_dir.join("README.md"), b"# Readme").unwrap();
        // Anche se un file non autorizzato finisse nello staging, non entra nel manifest
        fs::write(stage_dir.join("evil.bat"), b"echo bad").unwrap();

        let prepared =
            prepare_update_helper(&app_root, &stage_dir, &work_dir, 4242, true).expect("prepare");
        assert!(prepared.manifest_path.is_file());
        assert!(prepared.script_path.is_file());
        assert_eq!(
            prepared.allow_files,
            vec!["AI-Chara-Play.exe".to_string(), "README.md".to_string()]
        );

        let manifest_val: Value =
            serde_json::from_str(&fs::read_to_string(&prepared.manifest_path).unwrap()).unwrap();
        assert_eq!(manifest_val["pid"], 4242);
        assert_eq!(manifest_val["relaunch"], true);
        assert_eq!(
            manifest_val["allow_files"],
            json!(["AI-Chara-Play.exe", "README.md"])
        );
        assert!(manifest_val["relaunch_exe"]
            .as_str()
            .unwrap()
            .ends_with("AI-Chara-Play.exe"));

        let script = fs::read_to_string(&prepared.script_path).unwrap();
        assert!(script.contains("ConvertFrom-Json"));
        assert!(script.contains("Start-Process -FilePath $relaunchExe -WorkingDirectory $appRoot"));
        assert!(!script.contains("evil.bat"));
    }

    #[test]
    fn parse_local_changelog_uses_disk_or_embedded_fallback() {
        let tmp = TempUpdaterDir::new("changelog");
        // Senza CHANGELOG.md su disco -> usa embedded CHANGELOG.md
        let embedded = parse_local_changelog(&tmp.root, 60);
        assert!(!embedded.is_empty());
        assert!(embedded.iter().any(|r| r.version == "2.0.0"));
        assert!(embedded.iter().any(|r| r.version == "2.1.0"));
        assert!(embedded.iter().any(|r| r.version == "2.2.0"));
        assert!(embedded.iter().any(|r| r.version == "2.2.0-alpha.3"));
        assert!(embedded.iter().any(|r| r.version == "2.3.0"));
        assert!(embedded.iter().any(|r| r.version == "2.4.0-alpha.1"));
        assert!(embedded.iter().any(|r| r.version == "2.4.0"));

        // Con CHANGELOG.md su disco -> legge quello su disco
        fs::write(
            tmp.root.join("CHANGELOG.md"),
            "## [2.0.0-alpha.99] - 20.12.2026\n- Novità test locale\n",
        )
        .unwrap();
        let from_disk = parse_local_changelog(&tmp.root, 15);
        assert_eq!(from_disk.len(), 1);
        assert_eq!(from_disk[0].version, "2.0.0-alpha.99");
        assert_eq!(from_disk[0].source, "local");
        assert_eq!(from_disk[0].highlights, vec!["Novità test locale"]);
    }

    #[test]
    fn powershell_system_path_is_absolute() {
        assert_eq!(
            powershell_path_from_system_root(None),
            PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        );
        assert_eq!(
            powershell_path_from_system_root(Some(OsString::from(r"D:\Win"))),
            PathBuf::from(r"D:\Win\System32\WindowsPowerShell\v1.0\powershell.exe")
        );
        #[cfg(windows)]
        {
            let resolved = resolve_system_powershell_path().expect("powershell presente");
            assert!(resolved.is_absolute());
            assert!(resolved.is_file());
        }
    }

    #[test]
    fn apply_github_payload_detects_prerelease_upgrade_when_on_prerelease() {
        use crate::portable::PortablePaths;
        let tmp = TempUpdaterDir::new("gh_pre");
        let paths = PortablePaths::from_root(tmp.root.join("app"));
        paths.ensure_directories().unwrap();
        let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
        let mgr = UpdateManager::with_config(
            paths.root_dir.clone(),
            Arc::new(db),
            "2.1.0-alpha.1".to_string(),
            GITHUB_REPO.to_string(),
        );

        let payload = vec![
            json!({
                "tag_name": "v2.0.0",
                "name": "v2.0.0",
                "prerelease": false,
                "draft": false,
                "assets": [
                    {
                        "name": "AI-Chara-Play-v2.0.0-win64-portable.zip",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.0.0/AI-Chara-Play-v2.0.0-win64-portable.zip",
                        "size": 3500000
                    },
                    {
                        "name": "AI-Chara-Play-v2.0.0-win64-portable.zip.sha256",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.0.0/AI-Chara-Play-v2.0.0-win64-portable.zip.sha256",
                        "size": 106
                    }
                ]
            }),
            json!({
                "tag_name": "v2.1.0-rc.1",
                "name": "v2.1.0-rc.1",
                "prerelease": true,
                "draft": false,
                "assets": [
                    {
                        "name": "AI-Chara-Play-v2.1.0-rc.1-win64-portable.zip",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.1.0-rc.1/AI-Chara-Play-v2.1.0-rc.1-win64-portable.zip",
                        "size": 3700000
                    },
                    {
                        "name": "AI-Chara-Play-v2.1.0-rc.1-win64-portable.zip.sha256",
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.1.0-rc.1/AI-Chara-Play-v2.1.0-rc.1-win64-portable.zip.sha256",
                        "size": 110
                    }
                ]
            }),
            json!({
                "tag_name": "v9.0.0",
                "name": "v9.0.0 senza asset",
                "prerelease": false,
                "draft": false,
                "assets": []
            }),
        ];

        let status = mgr
            .apply_github_payload(&payload, "2026-12-13T16:45:00Z".to_string())
            .expect("apply payload");
        assert_eq!(status.status, "update_available");
        assert!(status.update_available);
        assert_eq!(status.latest_version, "2.1.0-rc.1");
        assert_eq!(
            status.latest_release.as_ref().unwrap().tag,
            "v2.1.0-rc.1"
        );
    }

    #[test]
    fn async_runtime_spawn_works_outside_tokio_context() {
        // Verifica che spawn su thread sincrono (come i comandi Tauri non-async) non vada in panic.
        let handle = std::thread::spawn(|| {
            tauri::async_runtime::spawn(async { 42u32 })
        })
        .join()
        .expect("thread join");
        let val = tauri::async_runtime::block_on(handle).expect("task join");
        assert_eq!(val, 42);
    }

    #[test]
    fn stage_local_zip_and_dry_run_helper_succeeds_without_panic() {
        use crate::portable::PortablePaths;
        use zip::write::SimpleFileOptions;

        let tmp = TempUpdaterDir::new("local_stage_dry");
        let paths = PortablePaths::from_root(tmp.root.join("app"));
        paths.ensure_directories().unwrap();
        let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
        let mgr = UpdateManager::with_config(
            paths.root_dir.clone(),
            Arc::new(db),
            "2.0.0".to_string(),
            GITHUB_REPO.to_string(),
        );

        let zip_path = tmp.root.join("AI-Chara-Play-v2.1.0-rc.4-win64-portable.zip");
        {
            let file = File::create(&zip_path).expect("zip create");
            let mut zw = zip::ZipWriter::new(file);
            zw.start_file("AI-Chara-Play.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"MZ_TEST_EXE").unwrap();
            zw.start_file("version.txt", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"2.1.0-rc.4\n").unwrap();
            zw.finish().unwrap();
        }

        let (work_dir, stage_dir, inspection) = mgr
            .stage_local_zip(&zip_path.to_string_lossy())
            .expect("stage local zip");
        assert_eq!(inspection.version, "2.1.0-rc.4");
        assert_eq!(inspection.comparison, "newer");

        let helper = launch_staged_update(&paths.root_dir, &work_dir, &stage_dir, true, true)
            .expect("dry run helper");
        assert!(helper.script_path.is_file());
        assert!(helper.manifest_path.is_file());
        let _ = fs::remove_dir_all(&work_dir);
    }

    #[cfg(windows)]
    #[test]
    fn launch_staged_update_real_powershell_applies_update_and_creates_log() {
        use crate::portable::PortablePaths;
        use std::os::windows::process::CommandExt;

        let tmp = TempUpdaterDir::new("real_ps");
        let app_root = tmp.root.join("app");
        let work_dir = tmp.root.join("work");
        let stage_dir = work_dir.join("stage");
        let paths = PortablePaths::from_root(app_root.clone());
        paths.ensure_directories().unwrap();
        fs::create_dir_all(&stage_dir).unwrap();

        fs::write(app_root.join("AI-Chara-Play.exe"), b"OLD_EXE").unwrap();
        fs::write(app_root.join("version.txt"), b"2.1.0-rc.4\n").unwrap();
        fs::write(stage_dir.join("AI-Chara-Play.exe"), b"NEW_EXE").unwrap();
        fs::write(stage_dir.join("version.txt"), b"2.1.0-rc.5\n").unwrap();

        // Spawna un processo dummy breve in modo che prepare_update_helper attenda un PID reale
        // Nota: prepare_update_helper usa current_pid, quindi scriviamo manifest con il PID del dummy e lanciamo con i flag reali.
        let mut dummy = Command::new("cmd.exe")
            .args(["/c", "ping", "127.0.0.1", "-n", "2", ">nul"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .expect("spawn dummy");
        let dummy_pid = dummy.id();

        let prepared = prepare_update_helper(&app_root, &stage_dir, &work_dir, dummy_pid, false)
            .expect("prepare helper");

        let ps_exe = resolve_system_powershell_path().expect("ps exe");
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let mut child = Command::new(&ps_exe)
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &path_to_display_string(&prepared.script_path),
                "-ManifestPath",
                &path_to_display_string(&prepared.manifest_path),
            ])
            .current_dir(&work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .expect("spawn ps");

        let _ = dummy.wait();
        let status = child.wait().expect("wait ps");
        assert!(status.success(), "powershell applier must exit 0");

        assert_eq!(
            fs::read(app_root.join("AI-Chara-Play.exe")).unwrap(),
            b"NEW_EXE"
        );
        assert_eq!(
            fs::read_to_string(app_root.join("version.txt")).unwrap(),
            "2.1.0-rc.5\n"
        );
        let log_txt = fs::read_to_string(app_root.join("data/logs/update.log"))
            .expect("update.log must be created");
        assert!(log_txt.contains("Aggiornamento applicato con successo."));
        let _ = fs::remove_dir_all(&work_dir);
    }

    #[test]
    fn prerelease_toggle_filters_and_blocks_download() {
        use crate::portable::PortablePaths;

        let tmp = TempUpdaterDir::new("pre_toggle");
        let paths = PortablePaths::from_root(tmp.root.join("app"));
        paths.ensure_directories().unwrap();
        let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
        let mgr = UpdateManager::with_config(
            paths.root_dir.clone(),
            Arc::new(db),
            "2.3.0-alpha.6".to_string(),
            GITHUB_REPO.to_string(),
        );

        let payload = vec![
            json!({
                "tag_name": "v2.2.0",
                "name": "v2.2.0 stabile",
                "prerelease": false,
                "draft": false,
                "assets": [
                    {
                        "name": "AI-Chara-Play-v2.2.0-win64-portable.zip",
                        "size": 1000,
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.2.0/AI-Chara-Play-v2.2.0-win64-portable.zip"
                    },
                    {
                        "name": "AI-Chara-Play-v2.2.0-win64-portable.zip.sha256",
                        "size": 64,
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.2.0/AI-Chara-Play-v2.2.0-win64-portable.zip.sha256"
                    }
                ]
            }),
            json!({
                "tag_name": "v2.3.0-alpha.7",
                "name": "v2.3.0-alpha.7 preview",
                "prerelease": true,
                "draft": false,
                "assets": [
                    {
                        "name": "AI-Chara-Play-v2.3.0-alpha.7-win64-portable.zip",
                        "size": 1000,
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.3.0-alpha.7/AI-Chara-Play-v2.3.0-alpha.7-win64-portable.zip"
                    },
                    {
                        "name": "AI-Chara-Play-v2.3.0-alpha.7-win64-portable.zip.sha256",
                        "size": 64,
                        "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v2.3.0-alpha.7/AI-Chara-Play-v2.3.0-alpha.7-win64-portable.zip.sha256"
                    }
                ]
            }),
        ];

        assert!(mgr.get_include_prereleases());
        let st_pre = mgr
            .apply_github_payload(&payload, "2026-12-20T12:00:00Z".to_string())
            .expect("apply with pre");
        assert!(st_pre.update_available);
        assert_eq!(st_pre.latest_version, "2.3.0-alpha.7");

        // Disabilitando le pre-release deve ricalcolare subito escludendo alpha.7
        let st_stable = mgr.set_include_prereleases(false).expect("disable pre");
        assert!(!st_stable.include_prereleases);
        assert!(!st_stable.update_available);
        assert_eq!(st_stable.latest_version, "2.2.0");
    }
}
