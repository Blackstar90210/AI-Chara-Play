use crate::engine_log::EngineLog;
use crate::db::{DatabaseManager, LorebookEntry, LorebookInput, StoryMemory};
use crate::prompt_builder::{
    build_director_prompt_full, director_window, build_regenerate_director_memory_prompt, count_assistant_messages,
    detect_english_drift, parse_auto_lore_entry_from_value, parse_extracted_lore_entry,
    parse_pre_turn_analysis_with_lore, should_consider_auto_lore_archive,
    strip_hidden_director_notes, strip_private_thoughts, BuiltPrompt, ChatMessage, PreTurnAnalysis,
    DEFAULT_DIRECTOR_RECENT_TURNS, DEFAULT_REGENERATE_DIRECTOR_TURNS,
};
use crate::runtime_manager::find_llama_server_binary;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ACTOR_HOST: &str = "127.0.0.1";
pub const ACTOR_PORT: u16 = 8771;
pub const ACTOR_CONTEXT_TOKENS: usize = 8192;
pub const ACTOR_CACHE_RAM_MB: usize = 512;
pub const ACTOR_CTX_CHECKPOINTS: usize = 4;

pub const DIRECTOR_HOST: &str = "127.0.0.1";
pub const DIRECTOR_PORT: u16 = 8772;
pub const DIRECTOR_CONTEXT_TOKENS: usize = 4096;
pub const DIRECTOR_CACHE_RAM_MB: usize = 0;
pub const DIRECTOR_CTX_CHECKPOINTS: usize = 2;

pub const VISION_HOST: &str = "127.0.0.1";
pub const VISION_PORT: u16 = 8773;
pub const VISION_CONTEXT_TOKENS: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvidiaGpuInfo {
    pub gpu_name: String,
    pub vram_total_mb: u64,
    pub vram_used_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleInstanceSnapshot {
    pub role: String,
    pub status: String,
    pub status_message: String,
    pub model_id: Option<String>,
    pub model_name: String,
    pub mem_estimated_mb: u64,
    pub last_update_ms: u64,
}

#[derive(Debug, Clone)]
pub struct DualAiStatusSnapshot {
    pub actor: RoleInstanceSnapshot,
    pub director: RoleInstanceSnapshot,
    pub director_enabled: bool,
    pub director_updating: bool,
}

#[cfg(windows)]
mod win32_proc {
    use std::mem;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};

    pub struct WindowsJobObject {
        handle: HANDLE,
    }

    // HANDLE di un Job Object Windows può essere condiviso tra thread in sicurezza.
    unsafe impl Send for WindowsJobObject {}
    unsafe impl Sync for WindowsJobObject {}

    impl WindowsJobObject {
        pub fn new_kill_on_close() -> Option<Self> {
            unsafe {
                let handle = CreateJobObjectW(ptr::null(), ptr::null());
                if handle.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(handle);
                    return None;
                }
                Some(Self { handle })
            }
        }

        pub fn assign_child(&self, child: &Child) {
            if !self.handle.is_null() {
                unsafe {
                    let _ = AssignProcessToJobObject(self.handle, child.as_raw_handle() as HANDLE);
                }
            }
        }
    }

    impl Drop for WindowsJobObject {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = ptr::null_mut();
            }
        }
    }

    pub fn apply_no_window_flags(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }

    pub fn apply_no_window_single(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    pub fn query_ram_mb() -> (u64, u64) {
        let mut status: MEMORYSTATUSEX = unsafe { mem::zeroed() };
        status.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok != 0 {
            let total_mb = status.ullTotalPhys / (1024 * 1024);
            let avail_mb = status.ullAvailPhys / (1024 * 1024);
            (total_mb, total_mb.saturating_sub(avail_mb))
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
mod win32_proc {
    use std::process::{Child, Command};

    pub struct WindowsJobObject;

    impl WindowsJobObject {
        pub fn new_kill_on_close() -> Option<Self> {
            Some(Self)
        }
        pub fn assign_child(&self, _child: &Child) {}
    }

    pub fn apply_no_window_flags(_cmd: &mut Command) {}
    pub fn apply_no_window_single(_cmd: &mut Command) {}
    pub fn query_ram_mb() -> (u64, u64) {
        (0, 0)
    }
}

pub use win32_proc::{query_ram_mb, WindowsJobObject};

pub fn parse_nvidia_smi_csv(stdout: &str) -> Option<NvidiaGpuInfo> {
    let first_line = stdout.lines().find(|l| !l.trim().is_empty())?.trim();
    let parts: Vec<&str> = first_line.split(',').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let name = parts[0];
    if name.is_empty() {
        return None;
    }
    let total_f = parts[1].parse::<f64>().ok()?;
    let used_f = parts[2].parse::<f64>().ok()?;
    if !total_f.is_finite() || !used_f.is_finite() || total_f < 0.0 || used_f < 0.0 {
        return None;
    }
    let total = total_f.round() as u64;
    let used = used_f.round() as u64;
    Some(NvidiaGpuInfo {
        gpu_name: name.to_string(),
        vram_total_mb: total,
        vram_used_mb: used,
    })
}

pub fn trusted_nvidia_smi_candidates(
    system_root: Option<&std::ffi::OsStr>,
    program_files: Option<&std::ffi::OsStr>,
) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(sys_root) = system_root.filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(sys_root)
            .join("System32")
            .join("nvidia-smi.exe");
        if candidate.is_absolute() {
            list.push(candidate);
        }
    }
    if let Some(prog_files) = program_files.filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(prog_files)
            .join("NVIDIA Corporation")
            .join("NVSMI")
            .join("nvidia-smi.exe");
        if candidate.is_absolute() {
            list.push(candidate);
        }
    }
    list
}

pub fn query_nvidia_gpu() -> Option<NvidiaGpuInfo> {
    let candidates = trusted_nvidia_smi_candidates(
        std::env::var_os("SystemRoot").as_deref(),
        std::env::var_os("ProgramFiles").as_deref(),
    );

    for exe in candidates {
        if !exe.is_absolute() || !exe.is_file() {
            continue;
        }
        let mut cmd = Command::new(&exe);
        cmd.args([
            "--query-gpu=name,memory.total,memory.used",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        win32_proc::apply_no_window_single(&mut cmd);

        if let Ok(output) = cmd.output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                if let Some(info) = parse_nvidia_smi_csv(&text) {
                    return Some(info);
                }
            }
        }
    }
    None
}

pub fn compute_director_cpu_threads() -> usize {
    let total = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8);
    (total / 2).clamp(4, 8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LlamaServerCapabilities {
    pub supports_load_mode: bool,
    pub supports_no_mmap: bool,
    pub supports_parallel: bool,
    pub supports_cache_ram: bool,
    pub supports_ctx_checkpoints: bool,
    pub supports_jinja: bool,
    pub supports_reasoning: bool,
}

impl LlamaServerCapabilities {
    pub const fn full_default() -> Self {
        Self {
            supports_load_mode: true,
            supports_no_mmap: false,
            supports_parallel: true,
            supports_cache_ram: true,
            supports_ctx_checkpoints: true,
            supports_jinja: true,
            supports_reasoning: true,
        }
    }

    pub const fn minimal_fallback() -> Self {
        Self {
            supports_load_mode: false,
            supports_no_mmap: false,
            supports_parallel: false,
            supports_cache_ram: false,
            supports_ctx_checkpoints: false,
            supports_jinja: false,
            supports_reasoning: false,
        }
    }

    pub fn ready_status_message(&self) -> String {
        if self.supports_load_mode {
            "Pronto · RAM ottimizzata (load-mode none)".to_string()
        } else if self.supports_no_mmap {
            "Pronto · RAM ottimizzata (no-mmap)".to_string()
        } else {
            "Pronto · RAM standard (mmap)".to_string()
        }
    }
}

fn help_contains_flag(help_text: &str, flag: &str) -> bool {
    let mut search_from = 0;
    while let Some(rel) = help_text[search_from..].find(flag) {
        let start = search_from + rel;
        let end = start + flag.len();
        let prev_ok = help_text[..start]
            .chars()
            .next_back()
            .map(|c| c.is_whitespace() || c == ',' || c == '(' || c == '[' || c == '|')
            .unwrap_or(true);
        let next_ok = help_text[end..]
            .chars()
            .next()
            .map(|c| {
                c.is_whitespace() || c == ',' || c == ')' || c == ']' || c == '|' || c == '='
            })
            .unwrap_or(true);
        if prev_ok && next_ok {
            return true;
        }
        search_from = end;
    }
    false
}

/// Rileva i flag di risparmio RAM realmente supportati dal binario `llama-server` installato.
/// Supporta sia le build recenti (`--load-mode none`) sia quelle legacy (`--no-mmap`).
pub fn parse_llama_server_capabilities(help_text: &str) -> LlamaServerCapabilities {
    if help_text.trim().is_empty() {
        return LlamaServerCapabilities::minimal_fallback();
    }
    LlamaServerCapabilities {
        supports_load_mode: help_contains_flag(help_text, "--load-mode"),
        supports_no_mmap: help_contains_flag(help_text, "--no-mmap"),
        supports_parallel: help_contains_flag(help_text, "--parallel"),
        supports_cache_ram: help_contains_flag(help_text, "--cache-ram"),
        supports_ctx_checkpoints: help_contains_flag(help_text, "--ctx-checkpoints"),
        supports_jinja: help_contains_flag(help_text, "--jinja"),
        supports_reasoning: help_contains_flag(help_text, "--reasoning"),
    }
}

/// Interroga `llama-server --help` con timeout breve (15s) e output limitato (anti-deadlock)
/// per evitare `unknown argument` sia su build moderne (`--load-mode`) sia legacy (`--no-mmap`).
pub fn probe_llama_server_capabilities(binary: &Path) -> LlamaServerCapabilities {
    use std::io::Read;

    let mut cmd = Command::new(binary);
    cmd.arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    win32_proc::apply_no_window_single(&mut cmd);

    let Ok(mut child) = cmd.spawn() else {
        return LlamaServerCapabilities::minimal_fallback();
    };

    let stdout_handle = child.stdout.take().map(|pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.take(512 * 1024).read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.take(512 * 1024).read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                timed_out = true;
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }

    let mut combined = String::new();
    if let Some(h) = stdout_handle {
        if let Ok(bytes) = h.join() {
            combined.push_str(&String::from_utf8_lossy(&bytes));
            combined.push('\n');
        }
    }
    if let Some(h) = stderr_handle {
        if let Ok(bytes) = h.join() {
            combined.push_str(&String::from_utf8_lossy(&bytes));
        }
    }
    if timed_out {
        return LlamaServerCapabilities::minimal_fallback();
    }
    parse_llama_server_capabilities(&combined)
}

/// Costruisce gli argomenti CLI di `llama-server.exe` garantendo la separazione VRAM (Attore)
/// vs RAM (Regista) e limitando il consumo di RAM su Windows (`--load-mode none` o legacy
/// `--no-mmap`, `--parallel 1`, `--cache-ram`, `--ctx-checkpoints`) in base al binario installato.
pub fn build_llama_args_with_capabilities(
    model_path: &Path,
    role: &str,
    host: &str,
    port: u16,
    ctx_size: usize,
    cpu_threads: usize,
    caps: &LlamaServerCapabilities,
) -> Vec<String> {
    let mut args = vec![
        "--model".to_string(),
        model_path.to_string_lossy().into_owned(),
        "--host".to_string(),
        host.to_string(),
        "--port".to_string(),
        port.to_string(),
        "--ctx-size".to_string(),
        ctx_size.to_string(),
    ];
    if caps.supports_parallel {
        args.extend(["--parallel".to_string(), "1".to_string()]);
    }
    if caps.supports_load_mode {
        args.extend(["--load-mode".to_string(), "none".to_string()]);
    } else if caps.supports_no_mmap {
        args.push("--no-mmap".to_string());
    }
    if caps.supports_jinja {
        args.push("--jinja".to_string());
    }
    if caps.supports_reasoning {
        args.extend(["--reasoning".to_string(), "off".to_string()]);
    }
    if role == "actor" {
        args.extend([
            "--n-gpu-layers".to_string(),
            "999".to_string(),
            "--flash-attn".to_string(),
            "auto".to_string(),
        ]);
        if caps.supports_cache_ram {
            args.extend(["--cache-ram".to_string(), ACTOR_CACHE_RAM_MB.to_string()]);
        }
        if caps.supports_ctx_checkpoints {
            args.extend([
                "--ctx-checkpoints".to_string(),
                ACTOR_CTX_CHECKPOINTS.to_string(),
            ]);
        }
    } else {
        args.extend([
            "--n-gpu-layers".to_string(),
            "0".to_string(),
            "--threads".to_string(),
            cpu_threads.to_string(),
        ]);
        if caps.supports_cache_ram {
            args.extend([
                "--cache-ram".to_string(),
                DIRECTOR_CACHE_RAM_MB.to_string(),
            ]);
        }
        if caps.supports_ctx_checkpoints {
            args.extend([
                "--ctx-checkpoints".to_string(),
                DIRECTOR_CTX_CHECKPOINTS.to_string(),
            ]);
        }
    }
    args
}

/// Costruisce gli argomenti CLI completi di `llama-server.exe` con tutti i flag di ottimizzazione RAM.
pub fn build_llama_args(
    model_path: &Path,
    role: &str,
    host: &str,
    port: u16,
    ctx_size: usize,
    cpu_threads: usize,
) -> Vec<String> {
    build_llama_args_with_capabilities(
        model_path,
        role,
        host,
        port,
        ctx_size,
        cpu_threads,
        &LlamaServerCapabilities::full_default(),
    )
}

/// Costruisce gli argomenti CLI di `llama-server.exe` per il modello Vision su GPU VRAM con `--mmproj`.
pub fn build_vision_llama_args(
    model_path: &Path,
    mmproj_path: &Path,
    host: &str,
    port: u16,
    ctx_size: usize,
) -> Vec<String> {
    vec![
        "--model".to_string(),
        model_path.to_string_lossy().into_owned(),
        "--mmproj".to_string(),
        mmproj_path.to_string_lossy().into_owned(),
        "--host".to_string(),
        host.to_string(),
        "--port".to_string(),
        port.to_string(),
        "--ctx-size".to_string(),
        ctx_size.to_string(),
        "--n-gpu-layers".to_string(),
        "999".to_string(),
        "--flash-attn".to_string(),
        "auto".to_string(),
        "--jinja".to_string(),
    ]
}

struct ManagedLlamaInstance {
    role: String,
    host: String,
    port: u16,
    process: Option<Child>,
    model_id: Option<String>,
    model_name: Option<String>,
    model_path: Option<String>,
    mem_estimated_mb: u64,
    status: String,
    status_message: String,
    last_update_ms: u64,
}

impl ManagedLlamaInstance {
    fn new(role: &str, host: &str, port: u16) -> Self {
        Self {
            role: role.to_string(),
            host: host.to_string(),
            port,
            process: None,
            model_id: None,
            model_name: None,
            model_path: None,
            mem_estimated_mb: 0,
            status: "stopped".to_string(),
            status_message: String::new(),
            last_update_ms: 0,
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    fn is_process_alive(&mut self) -> bool {
        let Some(child) = self.process.as_mut() else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) | Err(_) => {
                self.process = None;
                false
            }
        }
    }

    fn snapshot(&self) -> RoleInstanceSnapshot {
        RoleInstanceSnapshot {
            role: self.role.clone(),
            status: self.status.clone(),
            status_message: self.status_message.clone(),
            model_id: self.model_id.clone(),
            model_name: self
                .model_name
                .clone()
                .unwrap_or_else(|| "Nessun modello attivo".to_string()),
            mem_estimated_mb: self.mem_estimated_mb,
            last_update_ms: self.last_update_ms,
        }
    }
}

struct InstancesPair {
    actor: ManagedLlamaInstance,
    director: ManagedLlamaInstance,
}

#[derive(Debug, Clone, Default)]
struct StoryLoreEventState {
    last_event_assistant_count: Option<usize>,
    last_auto_lore_assistant_count: Option<usize>,
    director_failures: u8,
    recent_lore_ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DirectorMemoryUpdateOutcome {
    pub memory_updated: bool,
    pub auto_saved_lore: Option<LorebookEntry>,
}

pub struct DualAIOrchestrator {
    runtime_dir: PathBuf,
    db: Arc<DatabaseManager>,
    instances: Mutex<InstancesPair>,
    actor_op_lock: tokio::sync::Mutex<()>,
    director_op_lock: tokio::sync::Mutex<()>,
    vision_op_lock: tokio::sync::Mutex<()>,
    vision_process: Mutex<Option<Child>>,
    vision_cancel_flag: Mutex<Option<Arc<AtomicBool>>>,
    cancel_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    lore_event_states: Mutex<HashMap<String, StoryLoreEventState>>,
    director_updating: AtomicBool,
    http_client: reqwest::Client,
    job_object: Option<WindowsJobObject>,
    actor_log: Arc<EngineLog>,
    director_log: Arc<EngineLog>,
}

impl Drop for DualAIOrchestrator {
    fn drop(&mut self) {
        self.shutdown_sync();
    }
}

pub struct GenerationGuard {
    orch: Arc<DualAIOrchestrator>,
    story_id: String,
    cancel_flag: Arc<AtomicBool>,
}

impl GenerationGuard {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }
}

impl Drop for GenerationGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = self.orch.cancel_flags.lock() {
            map.remove(&self.story_id);
        }
    }
}

struct DirectorUpdatingGuard<'a>(&'a AtomicBool);

impl Drop for DirectorUpdatingGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl DualAIOrchestrator {
    pub fn begin_generation(
        self: &Arc<Self>,
        story_id: &str,
    ) -> Result<GenerationGuard, String> {
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let mut flags = self
            .cancel_flags
            .lock()
            .map_err(|_| "Errore interno lock generazione.".to_string())?;
        if flags.contains_key(story_id) {
            return Err("È già in corso una risposta per questa storia.".to_string());
        }
        flags.insert(story_id.to_string(), Arc::clone(&cancel_flag));
        Ok(GenerationGuard {
            orch: Arc::clone(self),
            story_id: story_id.to_string(),
            cancel_flag,
        })
    }

    pub fn new(runtime_dir: PathBuf, db: Arc<DatabaseManager>) -> Self {
        let http_client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let orch = Self {
            runtime_dir,
            db,
            instances: Mutex::new(InstancesPair {
                actor: ManagedLlamaInstance::new("actor", ACTOR_HOST, ACTOR_PORT),
                director: ManagedLlamaInstance::new("director", DIRECTOR_HOST, DIRECTOR_PORT),
            }),
            actor_op_lock: tokio::sync::Mutex::new(()),
            director_op_lock: tokio::sync::Mutex::new(()),
            vision_op_lock: tokio::sync::Mutex::new(()),
            vision_process: Mutex::new(None),
            vision_cancel_flag: Mutex::new(None),
            cancel_flags: Mutex::new(HashMap::new()),
            lore_event_states: Mutex::new(HashMap::new()),
            director_updating: AtomicBool::new(false),
            http_client,
            job_object: WindowsJobObject::new_kill_on_close(),
            actor_log: Arc::new(EngineLog::default()),
            director_log: Arc::new(EngineLog::default()),
        };
        orch.sync_metadata();
        orch
    }

    fn logs_dir(&self) -> PathBuf {
        self.runtime_dir
            .parent()
            .unwrap_or(&self.runtime_dir)
            .join("data")
            .join("logs")
    }

    /// Riserva la storia per una modifica: rifiuta se l'AI ci sta scrivendo proprio adesso.
    pub fn reserve_story(self: &Arc<Self>, story_id: &str) -> Result<GenerationGuard, String> {
        self.begin_generation(story_id).map_err(|_| {
            "STORY_BUSY: La scena si sta ancora scrivendo: interrompi la risposta o aspetta che finisca."
                .to_string()
        })
    }

    pub fn is_any_story_generating(&self) -> bool {
        self.cancel_flags.lock().map(|m| !m.is_empty()).unwrap_or(false)
    }

    pub fn sync_metadata(&self) {
        let dir_enabled = self.db.get_director_enabled().unwrap_or(true);
        let active_actor = self.db.get_active_model("actor").ok().flatten();
        let active_director = self.db.get_active_model("director").ok().flatten();

        let Ok(mut pair) = self.instances.lock() else {
            return;
        };

        sync_single_instance(
            &mut pair.actor,
            active_actor.as_ref(),
            &self.runtime_dir,
            true,
        );
        sync_single_instance(
            &mut pair.director,
            active_director.as_ref(),
            &self.runtime_dir,
            dir_enabled,
        );
    }

    pub fn status_snapshot(&self) -> DualAiStatusSnapshot {
        self.sync_metadata();
        let dir_enabled = self.db.get_director_enabled().unwrap_or(true);
        let updating = self.director_updating.load(Ordering::SeqCst);

        let Ok(pair) = self.instances.lock() else {
            return DualAiStatusSnapshot {
                actor: RoleInstanceSnapshot {
                    role: "actor".to_string(),
                    status: "error".to_string(),
                    status_message: "Errore interno lettura stato Attore.".to_string(),
                    model_id: None,
                    model_name: "Nessun modello attivo".to_string(),
                    mem_estimated_mb: 0,
                    last_update_ms: 0,
                },
                director: RoleInstanceSnapshot {
                    role: "director".to_string(),
                    status: "error".to_string(),
                    status_message: "Errore interno lettura stato Regista.".to_string(),
                    model_id: None,
                    model_name: "Nessun modello attivo".to_string(),
                    mem_estimated_mb: 0,
                    last_update_ms: 0,
                },
                director_enabled: dir_enabled,
                director_updating: updating,
            };
        };

        let actor = pair.actor.snapshot();
        let mut director = pair.director.snapshot();
        if !dir_enabled {
            director.status = "disabled".to_string();
            director.mem_estimated_mb = 0;
        } else if updating && director.status == "ready" {
            director.status = "updating".to_string();
        }

        DualAiStatusSnapshot {
            actor,
            director,
            director_enabled: dir_enabled,
            director_updating: updating,
        }
    }

    pub fn is_actor_ready(&self) -> bool {
        let Ok(mut pair) = self.instances.lock() else {
            return false;
        };
        pair.actor.is_process_alive() && pair.actor.status == "ready"
    }

    pub fn is_director_ready(&self) -> bool {
        let Ok(mut pair) = self.instances.lock() else {
            return false;
        };
        pair.director.is_process_alive() && pair.director.status == "ready"
    }

    pub fn has_live_processes(&self) -> bool {
        let vision_alive = self
            .vision_process
            .lock()
            .ok()
            .and_then(|mut g| g.as_mut().map(|c| matches!(c.try_wait(), Ok(None))))
            .unwrap_or(false);
        if vision_alive {
            return true;
        }
        let Ok(mut pair) = self.instances.lock() else {
            return false;
        };
        pair.actor.is_process_alive() || pair.director.is_process_alive()
    }

    pub fn stop_vision(&self) {
        let child_to_kill = self
            .vision_process
            .lock()
            .ok()
            .and_then(|mut g| g.take());
        if let Some(mut child) = child_to_kill {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn cancel_vision_extraction(&self) -> bool {
        let flagged = if let Ok(guard) = self.vision_cancel_flag.lock() {
            if let Some(ref flag) = *guard {
                flag.store(true, Ordering::SeqCst);
                true
            } else {
                false
            }
        } else {
            false
        };
        if flagged {
            self.stop_vision();
        }
        flagged
    }

    pub fn stop_role(&self, role: &str) -> RoleInstanceSnapshot {
        let child_to_kill: Option<Child>;
        let snap: RoleInstanceSnapshot;

        {
            let Ok(mut pair) = self.instances.lock() else {
                return RoleInstanceSnapshot {
                    role: role.to_string(),
                    status: "stopped".to_string(),
                    status_message: String::new(),
                    model_id: None,
                    model_name: "Nessun modello attivo".to_string(),
                    mem_estimated_mb: 0,
                    last_update_ms: 0,
                };
            };
            let inst = if role == "actor" {
                &mut pair.actor
            } else {
                &mut pair.director
            };
            child_to_kill = inst.process.take();
            if inst.status != "disabled"
                && inst.status != "missing_runtime"
                && inst.status != "missing_model"
            {
                inst.status = "stopped".to_string();
                inst.status_message = "Motore arrestato.".to_string();
            }
            snap = inst.snapshot();
        }

        if let Some(mut child) = child_to_kill {
            let _ = child.kill();
            let _ = child.wait();
        }
        snap
    }

    pub fn shutdown_sync(&self) {
        let _ = self.cancel_vision_extraction();
        self.stop_vision();
        self.stop_role("actor");
        self.stop_role("director");
    }

    pub async fn start_role(&self, role: &str) -> Result<RoleInstanceSnapshot, String> {
        if role != "actor" && role != "director" {
            return Err("Ruolo AI non valido (usa 'actor' oppure 'director').".to_string());
        }

        let _op_guard = if role == "actor" {
            self.actor_op_lock.lock().await
        } else {
            self.director_op_lock.lock().await
        };

        if role == "director" && !self.db.get_director_enabled()? {
            self.stop_role("director");
            if let Ok(mut pair) = self.instances.lock() {
                pair.director.status = "disabled".to_string();
                pair.director.status_message = "Il Regista è spento.".to_string();
                return Ok(pair.director.snapshot());
            }
        }

        let active = self.db.get_active_model(role)?;
        let Some(active) = active.filter(|m| Path::new(&m.file_path).is_file()) else {
            self.stop_role(role);
            if let Ok(mut pair) = self.instances.lock() {
                let inst = if role == "actor" {
                    &mut pair.actor
                } else {
                    &mut pair.director
                };
                inst.model_id = None;
                inst.model_name = None;
                inst.model_path = None;
                inst.mem_estimated_mb = 0;
                inst.status = "missing_model".to_string();
                inst.status_message = "Nessun modello .gguf attivo per questo ruolo.".to_string();
                return Ok(inst.snapshot());
            }
            return Err("Nessun modello .gguf attivo per questo ruolo.".to_string());
        };

        let Some(binary) = find_llama_server_binary(&self.runtime_dir, role) else {
            self.stop_role(role);
            if let Ok(mut pair) = self.instances.lock() {
                let inst = if role == "actor" {
                    &mut pair.actor
                } else {
                    &mut pair.director
                };
                inst.model_id = Some(active.id);
                inst.model_name = Some(active.name);
                inst.model_path = Some(active.file_path);
                inst.mem_estimated_mb = active.mem_estimated_mb;
                inst.status = "missing_runtime".to_string();
                inst.status_message =
                    "Binario llama-server non trovato nella cartella runtime/.".to_string();
                return Ok(inst.snapshot());
            }
            return Err("Binario llama-server non trovato nella cartella runtime/.".to_string());
        };

        // Se è già attivo con lo stesso modello, evita ricaricamento
        {
            if let Ok(mut pair) = self.instances.lock() {
                let inst = if role == "actor" {
                    &mut pair.actor
                } else {
                    &mut pair.director
                };
                if inst.is_process_alive()
                    && inst.model_path.as_deref() == Some(active.file_path.as_str())
                    && inst.status == "ready"
                {
                    return Ok(inst.snapshot());
                }
            }
        }

        self.stop_role(role);

        let (host, port, ctx_size, health_timeout) = if role == "actor" {
            (
                ACTOR_HOST,
                ACTOR_PORT,
                ACTOR_CONTEXT_TOKENS,
                Duration::from_secs(90),
            )
        } else {
            (
                DIRECTOR_HOST,
                DIRECTOR_PORT,
                DIRECTOR_CONTEXT_TOKENS,
                Duration::from_secs(45),
            )
        };
        let cpu_threads = compute_director_cpu_threads();
        let probe_bin = binary.clone();
        let caps = tokio::task::spawn_blocking(move || probe_llama_server_capabilities(&probe_bin))
            .await
            .unwrap_or_else(|_| LlamaServerCapabilities::minimal_fallback());
        let args = build_llama_args_with_capabilities(
            Path::new(&active.file_path),
            role,
            host,
            port,
            ctx_size,
            cpu_threads,
            &caps,
        );

        let mut cmd = Command::new(&binary);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        win32_proc::apply_no_window_flags(&mut cmd);

        let (log, log_role) = if role == "actor" {
            (&self.actor_log, "attore")
        } else {
            (&self.director_log, "regista")
        };
        let child = match cmd.spawn() {
            Ok(mut c) => {
                if let Some(stderr) = c.stderr.take() {
                    log.follow(log_role, stderr, self.logs_dir());
                }
                if let Some(ref job) = self.job_object {
                    job.assign_child(&c);
                }
                c
            }
            Err(err) => {
                if let Ok(mut pair) = self.instances.lock() {
                    let inst = if role == "actor" {
                        &mut pair.actor
                    } else {
                        &mut pair.director
                    };
                    inst.status = "error".to_string();
                    inst.status_message = format!("Impossibile avviare llama-server: {err}");
                    inst.process = None;
                    return Ok(inst.snapshot());
                }
                return Err(format!("Impossibile avviare llama-server: {err}"));
            }
        };

        let base_url = {
            let mut pair = self
                .instances
                .lock()
                .map_err(|_| "Errore interno lock istanza AI.".to_string())?;
            let inst = if role == "actor" {
                &mut pair.actor
            } else {
                &mut pair.director
            };
            inst.status = "starting".to_string();
            inst.status_message = "Caricamento modello in corso...".to_string();
            inst.model_id = Some(active.id);
            inst.model_name = Some(active.name);
            inst.model_path = Some(active.file_path);
            inst.mem_estimated_mb = active.mem_estimated_mb;
            inst.process = Some(child);
            inst.base_url()
        };

        let ready = self
            .wait_until_healthy(role, &base_url, health_timeout)
            .await;

        if ready {
            let mut pair = self
                .instances
                .lock()
                .map_err(|_| "Errore interno lock istanza AI.".to_string())?;
            let inst = if role == "actor" {
                &mut pair.actor
            } else {
                &mut pair.director
            };
            inst.status = "ready".to_string();
            inst.status_message = caps.ready_status_message();
            Ok(inst.snapshot())
        } else {
            // Lascia al diario il tempo di raccogliere le ultime righe prima di spiegare il guasto.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let reason = log.explain(role);
            self.stop_role(role);
            let mut pair = self
                .instances
                .lock()
                .map_err(|_| "Errore interno lock istanza AI.".to_string())?;
            let inst = if role == "actor" {
                &mut pair.actor
            } else {
                &mut pair.director
            };
            inst.status = "error".to_string();
            inst.status_message = reason.unwrap_or_else(|| {
                "Il modello non è partito: riprova o scegline un altro dalla pagina dei modelli."
                    .to_string()
            });
            Ok(inst.snapshot())
        }
    }

    async fn wait_until_healthy(&self, role: &str, base_url: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let health_url = format!("{base_url}/health");

        while Instant::now() < deadline {
            let alive = {
                let Ok(mut pair) = self.instances.lock() else {
                    return false;
                };
                let inst = if role == "actor" {
                    &mut pair.actor
                } else {
                    &mut pair.director
                };
                inst.is_process_alive()
            };
            if !alive {
                return false;
            }

            if let Ok(resp) = self
                .http_client
                .get(&health_url)
                .timeout(Duration::from_secs(2))
                .send()
                .await
            {
                if resp.status().is_success() {
                    return true;
                }
            }

            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        false
    }

    pub fn is_generating(&self, story_id: &str) -> bool {
        self.cancel_flags
            .lock()
            .map(|m| m.contains_key(story_id))
            .unwrap_or(false)
    }

    pub fn request_stop_generation(&self, story_id: &str) -> bool {
        if let Ok(guard) = self.cancel_flags.lock() {
            if let Some(flag) = guard.get(story_id) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub async fn stream_actor_completion_with_flag<F>(
        &self,
        built: &BuiltPrompt,
        cancel_flag: &AtomicBool,
        on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        if cancel_flag.load(Ordering::SeqCst) {
            return Ok(String::new());
        }
        let actor_url = {
            let mut pair = self
                .instances
                .lock()
                .map_err(|_| "Errore interno lock AI Attore.".to_string())?;
            if !pair.actor.is_process_alive() || pair.actor.status != "ready" {
                return Err("Il modello AI Attore non è ancora pronto.".to_string());
            }
            format!("{}/v1/chat/completions", pair.actor.base_url())
        };

        stream_chat_completion_from_url(&self.http_client, &actor_url, built, cancel_flag, on_delta)
            .await
    }

    pub async fn stream_actor_completion<F>(
        &self,
        story_id: &str,
        built: &BuiltPrompt,
        on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut flags = self
                .cancel_flags
                .lock()
                .map_err(|_| "Errore interno lock generazione.".to_string())?;
            if flags.contains_key(story_id) {
                return Err("È già in corso una risposta per questa storia.".to_string());
            }
            flags.insert(story_id.to_string(), Arc::clone(&cancel_flag));
        }

        struct CancelGuard<'a> {
            flags: &'a Mutex<HashMap<String, Arc<AtomicBool>>>,
            story_id: String,
        }
        impl Drop for CancelGuard<'_> {
            fn drop(&mut self) {
                if let Ok(mut map) = self.flags.lock() {
                    map.remove(&self.story_id);
                }
            }
        }
        let _guard = CancelGuard {
            flags: &self.cancel_flags,
            story_id: story_id.to_string(),
        };

        self.stream_actor_completion_with_flag(built, &cancel_flag, on_delta)
            .await
    }

    pub fn lore_event_state_for_story(&self, story_id: &str) -> (Option<usize>, Vec<String>) {
        self.lore_event_states
            .lock()
            .ok()
            .and_then(|map| {
                map.get(story_id)
                    .map(|s| (s.last_event_assistant_count, s.recent_lore_ids.clone()))
            })
            .unwrap_or((None, Vec::new()))
    }

    pub fn record_lore_event(&self, story_id: &str, assistant_count: usize, lore_id: &str) {
        if let Ok(mut map) = self.lore_event_states.lock() {
            let entry = map.entry(story_id.to_string()).or_default();
            entry.last_event_assistant_count = Some(assistant_count);
            if !lore_id.trim().is_empty() {
                entry.recent_lore_ids.retain(|id| id != lore_id);
                entry.recent_lore_ids.push(lore_id.to_string());
                if entry.recent_lore_ids.len() > 8 {
                    let excess = entry.recent_lore_ids.len() - 8;
                    entry.recent_lore_ids.drain(0..excess);
                }
            }
        }
    }

    pub fn reset_lore_event_after_rewind(&self, story_id: &str, current_assistant_count: usize) {
        if let Ok(mut map) = self.lore_event_states.lock() {
            if let Some(entry) = map.get_mut(story_id) {
                if let Some(prev) = entry.last_event_assistant_count {
                    if current_assistant_count < prev {
                        entry.last_event_assistant_count = None;
                    }
                }
                if let Some(prev_arch) = entry.last_auto_lore_assistant_count {
                    if current_assistant_count < prev_arch {
                        entry.last_auto_lore_assistant_count = None;
                    }
                }
            }
        }
    }

    fn last_auto_lore_count_for_story(&self, story_id: &str) -> Option<usize> {
        self.lore_event_states
            .lock()
            .ok()
            .and_then(|map| map.get(story_id).and_then(|s| s.last_auto_lore_assistant_count))
    }

    /// Conta i tentativi falliti di fila del Regista; un risultato buono azzera il conto.
    fn record_director_attempt(&self, story_id: &str, ok: bool) {
        if let Ok(mut map) = self.lore_event_states.lock() {
            let entry = map.entry(story_id.to_string()).or_default();
            entry.director_failures = if ok { 0 } else { entry.director_failures.saturating_add(1) };
        }
    }

    /// I messaggi da leggere adesso. Se un gruppo di arretrati fallisce sempre, il Regista
    /// passa agli ultimi: meglio saltarne qualcuno che lasciare fermi gli appunti.
    fn director_reading(&self, story: &crate::db::Story) -> std::ops::Range<usize> {
        let stuck = self
            .lore_event_states
            .lock()
            .is_ok_and(|map| map.get(&story.id).is_some_and(|s| s.director_failures >= 3));
        if stuck || story.memory.locked_by_user {
            story.messages.len().saturating_sub(DEFAULT_DIRECTOR_RECENT_TURNS)..story.messages.len()
        } else {
            director_window(story)
        }
    }

    fn record_auto_lore_archive(&self, story_id: &str, assistant_count: usize) {
        if let Ok(mut map) = self.lore_event_states.lock() {
            let entry = map.entry(story_id.to_string()).or_default();
            entry.last_auto_lore_assistant_count = Some(assistant_count);
        }
    }

    /// Esegue l'analisi semantica e il Filtro Sensoriale pre-turno sull'AI Regista (CPU/RAM)
    /// con timeout adeguato (25s) per modelli 7B/8B, attesa breve (fino a 4s) se il post-turno
    /// precedente sta terminando, e fallback trasparente su errore, timeout o interruzione utente.
    pub async fn run_pre_turn_director_brief(
        &self,
        messages: &[ChatMessage],
        last_user_visible_text: Option<&str>,
        cancel_flag: &AtomicBool,
    ) -> Option<PreTurnAnalysis> {
        self.run_pre_turn_director_brief_with_lore(
            messages,
            last_user_visible_text,
            &[],
            false,
            cancel_flag,
        )
        .await
    }

    /// Variante completa con supporto Eventi Lorebook (valida le voci solo contro `lorebook` abilitato
    /// e calibra `max_tokens`/`temperature` quando la Regista deve valutare o ideare un evento).
    pub async fn run_pre_turn_director_brief_with_lore(
        &self,
        messages: &[ChatMessage],
        last_user_visible_text: Option<&str>,
        lorebook: &[LorebookEntry],
        with_lore_event: bool,
        cancel_flag: &AtomicBool,
    ) -> Option<PreTurnAnalysis> {
        if cancel_flag.load(Ordering::SeqCst) || !self.db.get_director_enabled().unwrap_or(true) {
            return None;
        }
        let director_url = {
            let Ok(mut pair) = self.instances.lock() else {
                return None;
            };
            if !pair.director.is_process_alive() || pair.director.status != "ready" {
                return None;
            }
            format!("{}/v1/chat/completions", pair.director.base_url())
        };

        // Se il Regista CPU sta finendo il post-turno precedente, attende fino a 4s (interrompibile subito)
        // invece di saltare a 0 ms, evitando che la verifica semantica vada persa nei turni rapidi.
        let acquire_deadline = Instant::now() + Duration::from_secs(4);
        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                return None;
            }
            if self
                .director_updating
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                break;
            }
            if Instant::now() >= acquire_deadline {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _guard = DirectorUpdatingGuard(&self.director_updating);

        let started = Instant::now();
        let req_fut = request_pre_turn_director_with_options_from_url(
            &self.http_client,
            &director_url,
            messages,
            with_lore_event,
        );
        let cancel_fut = async {
            while !cancel_flag.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
        };

        let raw = tokio::select! {
            res = req_fut => res.ok()?,
            _ = cancel_fut => return None,
        };

        let analysis = parse_pre_turn_analysis_with_lore(&raw, last_user_visible_text, lorebook)?;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(mut pair) = self.instances.lock() {
            pair.director.last_update_ms = elapsed_ms;
        }
        Some(analysis)
    }

    /// Aggiorna riassunto e appunti dopo un turno. Un turno perso si recupera al passaggio dopo.
    pub async fn run_director_memory_update(&self, story_id: &str) -> DirectorMemoryUpdateOutcome {
        let mut outcome = DirectorMemoryUpdateOutcome::default();
        if !self.db.get_director_enabled().unwrap_or(true) {
            return outcome;
        }
        let Ok(story) = self.db.get_story(story_id) else {
            return outcome;
        };
        if !story.settings.director_enabled {
            return outcome;
        }

        let prev_has_hidden_barrier = {
            let trimmed = story.memory.director_notes.trim();
            !trimmed.is_empty() && strip_hidden_director_notes(trimmed) != trimmed
        };
        let last_auto_lore_count = self.last_auto_lore_count_for_story(story_id);
        let allow_auto_lore = !prev_has_hidden_barrier
            && should_consider_auto_lore_archive(&story, last_auto_lore_count);
        if story.memory.locked_by_user && !allow_auto_lore {
            return outcome;
        }

        let director_url = {
            let Ok(mut pair) = self.instances.lock() else {
                return outcome;
            };
            if !pair.director.is_process_alive() || pair.director.status != "ready" {
                return outcome;
            }
            format!("{}/v1/chat/completions", pair.director.base_url())
        };

        if self
            .director_updating
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            // Un altro aggiornamento Regista è già in corso su porta 8772.
            return outcome;
        }
        let _guard = DirectorUpdatingGuard(&self.director_updating);

        let started = Instant::now();
        let scenario = story.scenario_id.as_deref().and_then(|sid| {
            self.db
                .list_scenarios()
                .ok()
                .and_then(|list| list.into_iter().find(|s| s.id == sid))
        });
        // Di norma basta un passaggio; se il Regista era rimasto indietro recupera a tappe,
        // dal turno più vecchio, e gli eventuali altri arretrati al turno successivo.
        for _ in 0..MAX_DIRECTOR_PASSES {
            let Ok(mut story) = self.db.get_story(story_id) else {
                return outcome;
            };
            if story.memory.locked_by_user && !allow_auto_lore {
                break;
            }
            let window = self.director_reading(&story);
            let mut caught_up = window.end == story.messages.len();
            story.messages.truncate(window.end);
            let allow_auto_lore = allow_auto_lore && caught_up;
            let base = crate::story_history::DirectorBase::from_story(&story);

            let messages = build_director_prompt_full(
                &story,
                scenario.as_ref(),
                window.len(),
                allow_auto_lore,
            );

            let max_tokens = if allow_auto_lore { 720 } else { 520 };
            let Ok(raw_content) = post_director_json_with_fallback(
                &self.http_client,
                &director_url,
                &messages,
                max_tokens,
                0.16,
                Duration::from_secs(55),
                "Regista",
            )
            .await
            else {
                self.record_director_attempt(story_id, false);
                return outcome;
            };

            let fallback_speaker = story
                .messages
                .iter()
                .rev()
                .find(|m| !m.speaker_name.trim().is_empty())
                .map(|m| m.speaker_name.as_str())
                .unwrap_or("Scena");

            let Some((new_summary, new_notes, maybe_lore_input)) =
                extract_director_memory_and_lore_json(
                    &raw_content,
                    &story.memory.summary,
                    &story.memory.director_notes,
                    &story.lorebook,
                    fallback_speaker,
                )
            else {
                self.record_director_attempt(story_id, false);
                return outcome;
            };
            self.record_director_attempt(story_id, true);

            let new_has_hidden_barrier = {
                let trimmed = new_notes.trim();
                !trimmed.is_empty() && strip_hidden_director_notes(trimmed) != trimmed
            };
            let lore = maybe_lore_input.filter(|_| allow_auto_lore && !new_has_hidden_barrier);
            // Il Regista può aver ragionato a lungo: il risultato vale solo se la storia non è cambiata.
            if let Ok(applied) =
                self.db
                    .apply_director_result(story_id, &base, &new_summary, &new_notes, lore)
            {
                outcome.memory_updated |= applied.memory.is_some();
                if applied.memory.is_none() {
                    caught_up = true;
                }
                if applied.lore.is_some() {
                    self.record_auto_lore_archive(story_id, count_assistant_messages(&story));
                }
                outcome.auto_saved_lore = applied.lore;
            } else {
                break;
            }

            if caught_up {
                break;
            }
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(mut pair) = self.instances.lock() {
            pair.director.last_update_ms = elapsed_ms;
        }
        outcome
    }

    /// Rigenera da zero la Memoria e lo Stato Fisico di Scena della storia sull'AI Regista (CPU/RAM)
    /// su richiesta esplicita dell'utente («Rigenera Memoria»), ignorando i vecchi appunti
    /// potenzialmente sporcati e applicando lo scudo lingua italiana con eventuale retry automatico.
    pub async fn regenerate_director_memory_fresh(&self, story_id: &str) -> Result<StoryMemory, String> {
        if !self.db.get_director_enabled().unwrap_or(false) {
            return Err(
                "DIRECTOR_NOT_READY: Il Regista è spento. Alza il sipario, oppure usa «Prova senza AI»."
                    .to_string(),
            );
        }
        let director_url = {
            let Ok(mut pair) = self.instances.lock() else {
                return Err("Errore interno lock AI Regista.".to_string());
            };
            if !pair.director.is_process_alive() || pair.director.status != "ready" {
                return Err(
                    "DIRECTOR_NOT_READY: Il Regista non è ancora pronto. Alza il sipario, oppure usa «Prova senza AI»."
                        .to_string(),
                );
            }
            format!("{}/v1/chat/completions", pair.director.base_url())
        };

        let story = self.db.get_story(story_id)?;
        let acquire_deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if self
                .director_updating
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                break;
            }
            if Instant::now() >= acquire_deadline {
                return Err(
                    "Il Regista sta ancora prendendo appunti: riprova tra un attimo."
                        .to_string(),
                );
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _guard = DirectorUpdatingGuard(&self.director_updating);

        let started = Instant::now();
        let scenario = story.scenario_id.as_deref().and_then(|sid| {
            self.db
                .list_scenarios()
                .ok()
                .and_then(|list| list.into_iter().find(|s| s.id == sid))
        });

        let mut messages = build_regenerate_director_memory_prompt(
            &story,
            scenario.as_ref(),
            DEFAULT_REGENERATE_DIRECTOR_TURNS,
        );

        let mut best_summary = String::new();
        let mut best_notes = String::new();
        for attempt in 0..2 {
            let temp = if attempt == 0 { 0.14 } else { 0.08 };
            let raw = post_director_json_with_fallback(
                &self.http_client,
                &director_url,
                &messages,
                560,
                temp,
                Duration::from_secs(55),
                "Regista Rigenerazione Memoria",
            )
            .await?;

            if let Some((sum, notes)) = extract_director_memory_json(&raw, "", "") {
                if !sum.trim().is_empty() {
                    best_summary = sum;
                }
                if !notes.trim().is_empty() {
                    best_notes = notes;
                }
                // Esce subito al tentativo 0 solo se ENTRAMBI i campi sono stati rigenerati puliti in italiano
                if !best_summary.trim().is_empty() && !best_notes.trim().is_empty() {
                    break;
                }
            }
            if attempt == 0 {
                if let Some(last) = messages.last_mut() {
                    last.content.push_str(
                        "\n\nATTENZIONE: il tentativo precedente era incompleto o conteneva inglese. Restituisci ORA un JSON valido con ENTRAMBI i campi (summary e director_notes) RIGOROSAMENTE IN LINGUA ITALIANA.",
                    );
                }
            }
        }

        if best_summary.trim().is_empty() && best_notes.trim().is_empty() {
            return Err(
                "Il Regista non è riuscito a riscrivere gli appunti in italiano. Riprova tra un attimo."
                    .to_string(),
            );
        }

        // Mai ripiegare su vecchia memoria sporca in inglese: se un solo campo è rimasto vuoto,
        // conserva il vecchio valore SOLO se è già pulito in italiano.
        let final_summary = if !best_summary.trim().is_empty() {
            best_summary
        } else if !detect_english_drift(&story.memory.summary) {
            story.memory.summary.clone()
        } else {
            String::new()
        };
        let final_notes = if !best_notes.trim().is_empty() {
            best_notes
        } else if !detect_english_drift(&story.memory.director_notes) {
            story.memory.director_notes.clone()
        } else {
            String::new()
        };

        let updated = self
            .db
            .force_apply_director_memory_update(story_id, &final_summary, &final_notes)?;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(mut pair) = self.instances.lock() {
            pair.director.last_update_ms = elapsed_ms;
        }
        Ok(updated)
    }

    /// Chiede all'AI Regista (CPU/RAM) di estrarre una nuova voce Lorebook strutturata
    /// (titolo, parole chiave, descrizione) a partire da un fumetto della storia.
    pub async fn run_director_extract_lore_from_message(
        &self,
        messages: &[ChatMessage],
        speaker_name: &str,
        fallback_visible_text: &str,
    ) -> Result<LorebookInput, String> {
        if !self.db.get_director_enabled().unwrap_or(false) {
            return Err(
                "DIRECTOR_NOT_READY: Il Regista è spento. Alza il sipario, oppure usa «Prova senza AI»."
                    .to_string(),
            );
        }
        let director_url = {
            let Ok(mut pair) = self.instances.lock() else {
                return Err("Errore interno lock AI Regista.".to_string());
            };
            if !pair.director.is_process_alive() || pair.director.status != "ready" {
                return Err(
                    "DIRECTOR_NOT_READY: Il Regista non è ancora pronto. Alza il sipario, oppure usa «Prova senza AI»."
                        .to_string(),
                );
            }
            format!("{}/v1/chat/completions", pair.director.base_url())
        };

        let acquire_deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if self
                .director_updating
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                break;
            }
            if Instant::now() >= acquire_deadline {
                return Err(
                    "Il Regista sta ancora prendendo appunti: riprova tra un attimo."
                        .to_string(),
                );
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _guard = DirectorUpdatingGuard(&self.director_updating);

        let started = Instant::now();
        let raw = post_director_json_with_fallback(
            &self.http_client,
            &director_url,
            messages,
            340,
            0.22,
            Duration::from_secs(30),
            "Regista Lorebook",
        )
        .await?;

        let elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(mut pair) = self.instances.lock() {
            pair.director.last_update_ms = elapsed_ms;
        }

        parse_extracted_lore_entry(&raw, speaker_name, fallback_visible_text)
    }

    /// Analizza 1..=4 immagini con il modello Vision in GPU VRAM (`--mmproj`),
    /// mettendo temporaneamente in pausa l'eventuale AI Attore attiva per evitare collisioni VRAM
    /// e riavviandola automaticamente al termine.
    pub async fn analyze_images_for_appearance<F>(
        &self,
        target_kind: &str,
        target_name: &str,
        image_data_uris: &[String],
        mut on_progress: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str, &str),
    {
        if image_data_uris.is_empty() {
            return Err("Carica almeno un'immagine da analizzare.".to_string());
        }
        {
            let flags = self
                .cancel_flags
                .lock()
                .map_err(|_| "Errore interno lock generazione.".to_string())?;
            if !flags.is_empty() {
                return Err(
                    "Attendi il termine della risposta in chat prima di analizzare immagini sulla scheda video."
                        .to_string(),
                );
            }
        }

        let _vision_lock = self.vision_op_lock.lock().await;

        let vision_model = if let Some(active) = self.db.get_active_model("vision")? {
            active
        } else {
            let candidates = self.db.list_installed_models()?;
            let found = candidates
                .into_iter()
                .find(|m| {
                    m.role == "vision"
                        && Path::new(&m.file_path).is_file()
                        && !m.mmproj_path.trim().is_empty()
                        && Path::new(m.mmproj_path.trim()).is_file()
                })
                .ok_or_else(|| {
                    "Per leggere le immagini serve un modello visivo: scaricalo in Quinte."
                        .to_string()
                })?;
            let _ = self.db.set_active_model(&found.id, "vision");
            found
        };

        let model_path = PathBuf::from(&vision_model.file_path);
        if !model_path.is_file() {
            return Err("Il file .gguf del modello Vision non è più presente sul disco.".to_string());
        }
        let mmproj_trimmed = vision_model.mmproj_path.trim();
        if mmproj_trimmed.is_empty() || !Path::new(mmproj_trimmed).is_file() {
            return Err(
                "Al modello visivo manca un pezzo (mmproj): in Quinte scaricalo di nuovo."
                    .to_string(),
            );
        }
        let mmproj_path = PathBuf::from(mmproj_trimmed);

        let binary = find_llama_server_binary(&self.runtime_dir, "vision").ok_or_else(|| {
            "Manca il motore per la scheda video: installalo in Quinte."
                .to_string()
        })?;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self
                .vision_cancel_flag
                .lock()
                .map_err(|_| "Errore interno lock cancellazione Vision.".to_string())?;
            *guard = Some(Arc::clone(&cancel_flag));
        }
        struct VisionCancelReset<'a>(&'a Mutex<Option<Arc<AtomicBool>>>);
        impl Drop for VisionCancelReset<'_> {
            fn drop(&mut self) {
                if let Ok(mut guard) = self.0.lock() {
                    *guard = None;
                }
            }
        }
        let _cancel_reset = VisionCancelReset(&self.vision_cancel_flag);

        let (actor_was_alive, analysis_res): (bool, Result<String, String>) = {
            let _actor_guard = self.actor_op_lock.lock().await;

            let actor_was_alive = {
                let Ok(mut pair) = self.instances.lock() else {
                    return Err("Errore interno lock istanza Attore.".to_string());
                };
                pair.actor.is_process_alive()
            };

            if actor_was_alive {
                on_progress(
                    "pausing_actor",
                    "Metto in pausa un attimo l'AI Attore per liberare la scheda video (VRAM)…",
                );
                self.stop_role("actor");
                tokio::time::sleep(Duration::from_millis(350)).await;
            }

            let res: Result<String, String> = async {
                if cancel_flag.load(Ordering::SeqCst) {
                    return Err("Analisi immagini annullata dall'utente.".to_string());
                }
                on_progress(
                    "starting_vision",
                    "Caricamento modello visivo in VRAM (pochi secondi)…",
                );
                let args = build_vision_llama_args(
                    &model_path,
                    &mmproj_path,
                    VISION_HOST,
                    VISION_PORT,
                    VISION_CONTEXT_TOKENS,
                );
                let mut cmd = Command::new(&binary);
                cmd.args(&args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                win32_proc::apply_no_window_flags(&mut cmd);

                let child = cmd
                    .spawn()
                    .map_err(|e| format!("Impossibile avviare llama-server Vision: {e}"))?;
                if let Some(ref job) = self.job_object {
                    job.assign_child(&child);
                }
                {
                    let mut vp = self
                        .vision_process
                        .lock()
                        .map_err(|_| "Errore interno lock processo Vision.".to_string())?;
                    *vp = Some(child);
                }

                struct VisionProcessGuard<'a>(&'a DualAIOrchestrator);
                impl Drop for VisionProcessGuard<'_> {
                    fn drop(&mut self) {
                        self.0.stop_vision();
                    }
                }
                let _proc_guard = VisionProcessGuard(self);

                let base_url = format!("http://{VISION_HOST}:{VISION_PORT}");
                let health_url = format!("{base_url}/health");
                let deadline = Instant::now() + Duration::from_secs(45);
                let mut vision_ready = false;

                while Instant::now() < deadline {
                    if cancel_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    let alive = self
                        .vision_process
                        .lock()
                        .ok()
                        .and_then(|mut g| g.as_mut().map(|c| matches!(c.try_wait(), Ok(None))))
                        .unwrap_or(false);
                    if !alive {
                        break;
                    }
                    if let Ok(resp) = self
                        .http_client
                        .get(&health_url)
                        .timeout(Duration::from_secs(2))
                        .send()
                        .await
                    {
                        if resp.status().is_success() {
                            vision_ready = true;
                            break;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(350)).await;
                }

                if cancel_flag.load(Ordering::SeqCst) {
                    return Err("Analisi immagini annullata dall'utente.".to_string());
                }
                if !vision_ready {
                    return Err("Il modello Vision non si è avviato in tempo in VRAM (verifica che runtime/cuda e il file mmproj siano integri).".to_string());
                }

                on_progress(
                    "analyzing",
                    &format!(
                        "Analisi {} in corso…",
                        if image_data_uris.len() == 1 {
                            "dell'immagine"
                        } else {
                            "delle immagini"
                        }
                    ),
                );
                let chat_url = format!("{base_url}/v1/chat/completions");
                let messages = build_vision_appearance_messages(
                    target_kind,
                    target_name,
                    image_data_uris,
                );
                let req_fut =
                    request_vision_completion_from_url(&self.http_client, &chat_url, messages);
                let cancel_fut = async {
                    while !cancel_flag.load(Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                    }
                };
                tokio::select! {
                    res = req_fut => res,
                    _ = cancel_fut => Err("Analisi immagini annullata dall'utente.".to_string()),
                }
            }
            .await;
            (actor_was_alive, res)
        };

        // Il processo Vision è stato arrestato dal guard prima dell'uscita dal blocco;
        // se l'Attore era attivo prima dell'analisi, lo riavviamo subito.
        if actor_was_alive {
            tokio::time::sleep(Duration::from_millis(250)).await;
            on_progress(
                "restoring_actor",
                "Riavvio automatico dell'AI Attore in VRAM…",
            );
            let _ = self.start_role("actor").await;
        }

        analysis_res
    }
}

/// Rimuove eventuali blocchi `<think>...</think>` prodotti da modelli multimodali in modo lineare O(N).
pub use crate::prompt_builder::strip_think_tags;

pub fn build_vision_appearance_messages(
    target_kind: &str,
    target_name: &str,
    image_data_uris: &[String],
) -> Value {
    let subject_label = if target_kind == "persona" {
        "personaggio interpretato dall'utente"
    } else {
        "personaggio AI per roleplay narrativo"
    };
    let trimmed_name = target_name.trim();
    let name_hint = if trimmed_name.is_empty() {
        String::new()
    } else {
        format!(" chiamato «{trimmed_name}»")
    };
    let count_hint = if image_data_uris.len() > 1 {
        format!(
            "Ti sono state fornite {} immagini dello stesso soggetto: fondi tutti i dettagli visivi coerenti in una sola descrizione fluida e senza ripetizioni.",
            image_data_uris.len()
        )
    } else {
        "Descrivi in modo fedele i dettagli visivi presenti nell'immagine.".to_string()
    };

    let system_prompt = "Sei un descrittore visivo preciso per schede personaggio di narrativa e roleplay in italiano. \
Il tuo unico compito è osservare le immagini ricevute e scrivere la sezione 'Aspetto fisico' in italiano naturale, elegante e concreto.\n\
Regole rigorose:\n\
1. Scrivi esclusivamente in italiano.\n\
2. Descrivi solo ciò che è visibile: età apparente, corporatura, postura, carnagione, lineamenti del viso, colore/taglio degli occhi, capelli (colore, lunghezza, acconciatura), abbigliamento, accessori e segni particolari (tatuaggi, cicatrici, lentiggini, gioielli).\n\
3. Non inventare nome, carattere, psicologia, biografia o azioni narrative.\n\
4. Restituisci direttamente il testo pronto da inserire nel campo 'Aspetto' (1 o 2 paragrafi compatti o elenco fluido di frasi ben scritte, massimo ~120-160 parole), senza titoli, virgolette o premesse tipo 'Ecco la descrizione'.";

    let user_text = format!(
        "Osserva con attenzione per compilare l'aspetto di questo {subject_label}{name_hint}. {count_hint}"
    );

    let mut content_parts: Vec<Value> = image_data_uris
        .iter()
        .map(|uri| {
            json!({
                "type": "image_url",
                "image_url": { "url": uri }
            })
        })
        .collect();
    content_parts.push(json!({
        "type": "text",
        "text": user_text
    }));

    json!([
        {
            "role": "system",
            "content": system_prompt
        },
        {
            "role": "user",
            "content": content_parts
        }
    ])
}

pub async fn request_vision_completion_from_url(
    http_client: &reqwest::Client,
    url: &str,
    messages: Value,
) -> Result<String, String> {
    let payload = json!({
        "messages": messages,
        "max_tokens": 520,
        "temperature": 0.25,
        "top_p": 0.9,
        "stream": false,
    });

    let resp = http_client
        .post(url)
        .timeout(Duration::from_secs(90))
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Errore connessione a llama-server Vision: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Il modello Vision ha risposto con errore HTTP {}.",
            resp.status()
        ));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Risposta JSON del modello Vision non valida: {e}"))?;

    let raw_content = body
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|s| s.as_str())
        .unwrap_or("");

    let cleaned = strip_think_tags(raw_content);
    if cleaned.is_empty() {
        return Err("Il modello Vision non ha restituito alcuna descrizione.".to_string());
    }
    Ok(cleaned)
}

fn sync_single_instance(
    inst: &mut ManagedLlamaInstance,
    active_model: Option<&crate::db::InstalledModel>,
    runtime_dir: &Path,
    enabled: bool,
) {
    if !enabled {
        if !inst.is_process_alive() {
            inst.status = "disabled".to_string();
            inst.status_message = "Il Regista è spento.".to_string();
        }
        return;
    }

    let binary = find_llama_server_binary(runtime_dir, &inst.role);
    let active_valid = active_model.filter(|m| Path::new(&m.file_path).is_file());

    if let Some(active) = active_valid {
        inst.model_id = Some(active.id.clone());
        inst.model_name = Some(active.name.clone());
        inst.model_path = Some(active.file_path.clone());
        inst.mem_estimated_mb = active.mem_estimated_mb;

        if binary.is_none() {
            if !inst.is_process_alive() {
                inst.status = "missing_runtime".to_string();
                inst.status_message = "Motore llama-server non ancora presente in runtime/. Scarica il motore o inserisci i binari llama.cpp.".to_string();
            }
        } else if !inst.is_process_alive() && inst.status != "starting" && inst.status != "error"
        {
            inst.status = "stopped".to_string();
            inst.status_message = "Modello pronto per l'avvio.".to_string();
        }
    } else {
        inst.model_id = None;
        inst.model_name = None;
        inst.model_path = None;
        inst.mem_estimated_mb = 0;
        if !inst.is_process_alive() {
            if binary.is_some() {
                inst.status = "missing_model".to_string();
                inst.status_message =
                    "Nessun modello scelto: scaricane uno in Quinte o aggiungi il tuo file .gguf."
                        .to_string();
            } else {
                inst.status = "missing_runtime".to_string();
                inst.status_message =
                    "Nessun modello installato e motore llama-server non ancora presente in runtime/."
                        .to_string();
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SseLineResult {
    Ignore,
    Done,
    Delta(String),
}

pub fn parse_sse_line(raw_line: &str) -> SseLineResult {
    let line = raw_line.trim();
    if line.is_empty() || !line.starts_with("data:") {
        return SseLineResult::Ignore;
    }
    let data_str = line[5..].trim();
    if data_str == "[DONE]" {
        return SseLineResult::Done;
    }
    let Ok(val) = serde_json::from_str::<Value>(data_str) else {
        return SseLineResult::Ignore;
    };
    let delta = val
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|s| s.as_str())
        .unwrap_or("");
    if delta.is_empty() {
        SseLineResult::Ignore
    } else {
        SseLineResult::Delta(delta.to_string())
    }
}

/// Attesa massima per l'inizio di una risposta (lettura di storie lunghe compresa).
const FIRST_ANSWER_TIMEOUT: Duration = Duration::from_secs(240);
/// Tappe massime di recupero per ogni aggiornamento del Regista.
const MAX_DIRECTOR_PASSES: usize = 3;
/// Silenzio massimo tra una parola e l'altra prima di considerare il motore bloccato.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(60);

/// Attende `work`, ma si ferma subito se l'utente interrompe (`Ok(None)`) o se scade il tempo (`Err`).
async fn until_cancelled<F: std::future::Future>(
    work: F,
    cancel_flag: &AtomicBool,
    timeout: Duration,
) -> Result<Option<F::Output>, String> {
    let cancelled = async {
        while !cancel_flag.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        biased;
        _ = cancelled => Ok(None),
        out = work => Ok(Some(out)),
        _ = tokio::time::sleep(timeout) => Err(
            "Il motore dell'Attore è rimasto in silenzio troppo a lungo: prova a riavviarlo.".to_string(),
        ),
    }
}

pub async fn stream_chat_completion_from_url<F>(
    http_client: &reqwest::Client,
    url: &str,
    built: &BuiltPrompt,
    cancel_flag: &AtomicBool,
    mut on_delta: F,
) -> Result<String, String>
where
    F: FnMut(&str),
{
    let mut payload = json!({
        "messages": built.messages,
        "max_tokens": built.max_tokens,
        "temperature": built.temperature,
        "top_p": built.top_p,
        "min_p": built.min_p,
        "repeat_penalty": built.repeat_penalty,
        "repeat_last_n": built.repeat_last_n,
        "presence_penalty": built.presence_penalty,
        "frequency_penalty": built.frequency_penalty,
        "chat_template_kwargs": { "enable_thinking": false },
        "stream": true,
    });
    if !built.stop_sequences.is_empty() {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("stop".to_string(), json!(built.stop_sequences));
        }
    }

    let first = http_client.post(url).json(&payload).send();
    let Some(sent) = until_cancelled(first, cancel_flag, FIRST_ANSWER_TIMEOUT).await? else {
        return Ok(String::new());
    };
    let mut resp =
        sent.map_err(|_| "Il motore dell'Attore non risponde: prova a riavviarlo.".to_string())?;

    // Fallback per build legacy di llama-server che rifiutano `chat_template_kwargs` con 400/422.
    if resp.status().as_u16() == 400 || resp.status().as_u16() == 422 {
        if let Some(obj) = payload.as_object_mut() {
            obj.remove("chat_template_kwargs");
        }
        let second = http_client.post(url).json(&payload).send();
        let Some(sent) = until_cancelled(second, cancel_flag, FIRST_ANSWER_TIMEOUT).await? else {
            return Ok(String::new());
        };
        resp = sent
            .map_err(|_| "Il motore dell'Attore non risponde: prova a riavviarlo.".to_string())?;
    }

    if !resp.status().is_success() {
        return Err(format!(
            "llama-server Attore ha risposto con errore HTTP {}.",
            resp.status()
        ));
    }

    let mut stream = resp.bytes_stream();
    let mut line_buf: Vec<u8> = Vec::new();
    let mut full_text = String::new();
    let mut finished = false;

    while !finished {
        if cancel_flag.load(Ordering::SeqCst) {
            break;
        }
        // Il primo pezzo può richiedere la lettura di una storia lunga, i successivi arrivano in fretta.
        let patience = if full_text.is_empty() {
            FIRST_ANSWER_TIMEOUT
        } else {
            SILENCE_TIMEOUT
        };
        let Some(next_chunk) = until_cancelled(stream.next(), cancel_flag, patience).await? else {
            break;
        };
        let Some(chunk_res) = next_chunk else {
            break;
        };
        let chunk = chunk_res
            .map_err(|_| "Il motore dell'Attore si è fermato mentre scriveva.".to_string())?;
        line_buf.extend_from_slice(&chunk);

        while let Some(pos) = line_buf.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = line_buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            match parse_sse_line(&line) {
                SseLineResult::Done => {
                    finished = true;
                    break;
                }
                SseLineResult::Delta(delta) => {
                    full_text.push_str(&delta);
                    on_delta(&delta);
                }
                SseLineResult::Ignore => {}
            }
            if cancel_flag.load(Ordering::SeqCst) {
                finished = true;
                break;
            }
        }
    }

    if !finished && !cancel_flag.load(Ordering::SeqCst) && !line_buf.is_empty() {
        let trailing = String::from_utf8_lossy(&line_buf);
        if let SseLineResult::Delta(delta) = parse_sse_line(&trailing) {
            full_text.push_str(&delta);
            on_delta(&delta);
        }
    }

    Ok(full_text)
}

async fn post_director_json_with_fallback(
    http_client: &reqwest::Client,
    url: &str,
    messages: &[ChatMessage],
    max_tokens: u32,
    temperature: f32,
    timeout: Duration,
    label: &str,
) -> Result<String, String> {
    // `chat_template_kwargs.enable_thinking = false` spegne il ragionamento interno dei modelli
    // «thinking» (es. Qwen 3.5): i token del Regista servono tutti al JSON, non ai pensieri.
    // I modelli senza questo parametro nel template lo ignorano.
    let structured_payload = json!({
        "messages": messages,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "response_format": { "type": "json_object" },
        "chat_template_kwargs": { "enable_thinking": false },
        "stream": false,
    });

    let mut resp = http_client
        .post(url)
        .timeout(timeout)
        .json(&structured_payload)
        .send()
        .await
        .map_err(|e| format!("Errore chiamata {label}: {e}"))?;

    // Fallback automatico per build legacy di llama-server che rifiutano `response_format` con 400/422.
    if resp.status().as_u16() == 400 || resp.status().as_u16() == 422 {
        let plain_payload = json!({
            "messages": messages,
            "max_tokens": max_tokens,
            "temperature": temperature,
            "chat_template_kwargs": { "enable_thinking": false },
            "stream": false,
        });
        resp = http_client
            .post(url)
            .timeout(timeout)
            .json(&plain_payload)
            .send()
            .await
            .map_err(|e| format!("Errore chiamata {label} (fallback): {e}"))?;
    }

    if !resp.status().is_success() {
        return Err(format!("{label} HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON {label} non valido: {e}"))?;

    let raw_content = body
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|s| s.as_str())
        .unwrap_or("");

    // Rete di sicurezza: se un modello «thinking» lascia comunque dei blocchi `<think>`,
    // vengono tolti prima di cercare il JSON del Regista.
    Ok(strip_think_tags(raw_content))
}

pub async fn request_pre_turn_director_from_url(
    http_client: &reqwest::Client,
    url: &str,
    messages: &[ChatMessage],
) -> Result<String, String> {
    request_pre_turn_director_with_options_from_url(http_client, url, messages, false).await
}

pub async fn request_pre_turn_director_with_options_from_url(
    http_client: &reqwest::Client,
    url: &str,
    messages: &[ChatMessage],
    with_lore_event: bool,
) -> Result<String, String> {
    let (max_tokens, temperature, timeout_secs) = if with_lore_event {
        (640, 0.28, 32)
    } else {
        (460, 0.10, 25)
    };
    post_director_json_with_fallback(
        http_client,
        url,
        messages,
        max_tokens,
        temperature,
        Duration::from_secs(timeout_secs),
        "Regista Pre-Turno",
    )
    .await
}

pub async fn request_director_completion_from_url(
    http_client: &reqwest::Client,
    url: &str,
    messages: &[ChatMessage],
) -> Result<String, String> {
    post_director_json_with_fallback(
        http_client,
        url,
        messages,
        520,
        0.16,
        Duration::from_secs(55),
        "Regista",
    )
    .await
}

pub fn extract_director_memory_json(
    raw_content: &str,
    fallback_summary: &str,
    fallback_notes: &str,
) -> Option<(String, String)> {
    let (sum, notes, _) = extract_director_memory_and_lore_json(
        raw_content,
        fallback_summary,
        fallback_notes,
        &[],
        "Scena",
    )?;
    Some((sum, notes))
}

/// Estrae `summary`, `director_notes` e l'eventuale voce Lorebook automatica (`lore_entry`)
/// dal JSON del Regista applicando lo **Scudo Lingua Italiana**: qualsiasi campo scivolato
/// in inglese viene scartato preservando la memoria italiana precedente.
pub fn extract_director_memory_and_lore_json(
    raw_content: &str,
    fallback_summary: &str,
    fallback_notes: &str,
    existing_lorebook: &[LorebookEntry],
    fallback_speaker: &str,
) -> Option<(String, String, Option<LorebookInput>)> {
    let start_idx = raw_content.find('{')?;
    let end_idx = raw_content.rfind('}')?;
    if end_idx <= start_idx {
        return None;
    }
    let slice = &raw_content[start_idx..=end_idx];
    let parsed: Value = serde_json::from_str(slice).ok()?;
    let obj = parsed.as_object()?;

    let raw_summary = obj
        .get("summary")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let new_summary = match raw_summary {
        Some(s) if !detect_english_drift(s) => {
            let no_thoughts = strip_private_thoughts(s);
            let safe_summary = strip_hidden_director_notes(&no_thoughts);
            if safe_summary.trim().is_empty() {
                fallback_summary.trim().to_string()
            } else {
                safe_summary
            }
        }
        _ => fallback_summary.trim().to_string(),
    };

    let raw_notes = obj
        .get("director_notes")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let new_notes = match raw_notes {
        Some(n) if !detect_english_drift(n) => n.to_string(),
        _ => fallback_notes.trim().to_string(),
    };

    let auto_lore = obj
        .get("lore_entry")
        .filter(|v| !v.is_null())
        .and_then(|v| parse_auto_lore_entry_from_value(v, existing_lorebook, fallback_speaker));

    Some((new_summary, new_notes, auto_lore))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{configure_connection, init_schema_conn, seed_if_empty_conn};
    use crate::prompt_builder::{
        build_director_prompt_with_scenario, parse_pre_turn_analysis, sanitize_pre_turn_brief,
    };
    use rusqlite::Connection;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn seeded_db_arc() -> Arc<DatabaseManager> {
        let mut conn = Connection::open_in_memory().unwrap();
        configure_connection(&conn).unwrap();
        init_schema_conn(&conn).unwrap();
        seed_if_empty_conn(&mut conn).unwrap();
        Arc::new(DatabaseManager::from_connection(conn))
    }

    #[test]
    fn build_llama_args_enforces_vram_actor_vs_ram_director_separation() {
        let actor_args = build_llama_args(
            Path::new(r"C:\models\actor.gguf"),
            "actor",
            ACTOR_HOST,
            ACTOR_PORT,
            ACTOR_CONTEXT_TOKENS,
            6,
        );
        assert!(actor_args.windows(2).any(|w| w == ["--port", "8771"]));
        assert!(actor_args.windows(2).any(|w| w == ["--ctx-size", "8192"]));
        assert!(actor_args.windows(2).any(|w| w == ["--parallel", "1"]));
        assert!(actor_args.windows(2).any(|w| w == ["--load-mode", "none"]));
        assert!(!actor_args.iter().any(|a| a == "--no-mmap"));
        assert!(actor_args
            .windows(2)
            .any(|w| w == ["--n-gpu-layers", "999"]));
        assert!(actor_args
            .windows(2)
            .any(|w| w == ["--flash-attn", "auto"]));
        assert!(actor_args.windows(2).any(|w| w == ["--cache-ram", "512"]));
        assert!(actor_args
            .windows(2)
            .any(|w| w == ["--ctx-checkpoints", "4"]));
        assert!(actor_args.iter().any(|a| a == "--jinja"));
        assert!(actor_args.windows(2).any(|w| w == ["--reasoning", "off"]));

        let dir_args = build_llama_args(
            Path::new(r"C:\models\dir.gguf"),
            "director",
            DIRECTOR_HOST,
            DIRECTOR_PORT,
            DIRECTOR_CONTEXT_TOKENS,
            6,
        );
        assert!(dir_args.windows(2).any(|w| w == ["--port", "8772"]));
        assert!(dir_args.windows(2).any(|w| w == ["--ctx-size", "4096"]));
        assert!(dir_args.windows(2).any(|w| w == ["--parallel", "1"]));
        assert!(dir_args.windows(2).any(|w| w == ["--load-mode", "none"]));
        assert!(!dir_args.iter().any(|a| a == "--no-mmap"));
        assert!(dir_args.iter().any(|a| a == "--jinja"));
        assert!(dir_args.windows(2).any(|w| w == ["--reasoning", "off"]));
        assert!(dir_args.windows(2).any(|w| w == ["--n-gpu-layers", "0"]));
        assert!(dir_args.windows(2).any(|w| w == ["--threads", "6"]));
        assert!(dir_args.windows(2).any(|w| w == ["--cache-ram", "0"]));
        assert!(dir_args
            .windows(2)
            .any(|w| w == ["--ctx-checkpoints", "2"]));
    }

    #[test]
    fn parse_llama_server_capabilities_detects_supported_flags_only() {
        let modern_help = "\
            usage: llama-server [options]\n\
            -np, --parallel N            number of slots\n\
            -lm, --load-mode MODE        model loading mode (default: auto)\n\
            -cram, --cache-ram N         cache size in MiB\n\
            -ctxcp, --ctx-checkpoints N  max checkpoints per slot\n\
            --jinja                      use jinja template for chat\n\
            -rea, --reasoning MODE       enable/disable reasoning (on/off/auto)\n";
        let modern_caps = parse_llama_server_capabilities(modern_help);
        assert_eq!(
            modern_caps,
            LlamaServerCapabilities {
                supports_load_mode: true,
                supports_no_mmap: false,
                supports_parallel: true,
                supports_cache_ram: true,
                supports_ctx_checkpoints: true,
                supports_jinja: true,
                supports_reasoning: true,
            }
        );
        assert_eq!(
            modern_caps.ready_status_message(),
            "Pronto · RAM ottimizzata (load-mode none)"
        );

        let legacy_help = "\
            --parallel-disabled          unrelated flag\n\
            --no-mmap                    do not memory-map model\n\
            --reasoning-format FORMAT    only format flag\n";
        let legacy_caps = parse_llama_server_capabilities(legacy_help);
        assert_eq!(
            legacy_caps,
            LlamaServerCapabilities {
                supports_load_mode: false,
                supports_no_mmap: true,
                supports_parallel: false,
                supports_cache_ram: false,
                supports_ctx_checkpoints: false,
                supports_jinja: false,
                supports_reasoning: false,
            }
        );
        assert_eq!(
            legacy_caps.ready_status_message(),
            "Pronto · RAM ottimizzata (no-mmap)"
        );

        assert_eq!(
            parse_llama_server_capabilities(""),
            LlamaServerCapabilities::minimal_fallback()
        );
        assert_eq!(
            LlamaServerCapabilities::minimal_fallback().ready_status_message(),
            "Pronto · RAM standard (mmap)"
        );
    }

    #[test]
    fn build_llama_args_with_capabilities_omits_unsupported_flags() {
        let legacy_caps = LlamaServerCapabilities {
            supports_load_mode: false,
            supports_no_mmap: true,
            supports_parallel: true,
            supports_cache_ram: false,
            supports_ctx_checkpoints: false,
            supports_jinja: false,
            supports_reasoning: false,
        };
        let legacy_args = build_llama_args_with_capabilities(
            Path::new(r"C:\models\dir.gguf"),
            "director",
            DIRECTOR_HOST,
            DIRECTOR_PORT,
            DIRECTOR_CONTEXT_TOKENS,
            6,
            &legacy_caps,
        );
        assert!(legacy_args.windows(2).any(|w| w == ["--parallel", "1"]));
        assert!(legacy_args.iter().any(|a| a == "--no-mmap"));
        assert!(!legacy_args.iter().any(|a| a == "--load-mode"));
        assert!(!legacy_args.iter().any(|a| a == "--cache-ram"));
        assert!(!legacy_args.iter().any(|a| a == "--ctx-checkpoints"));
        assert!(!legacy_args.iter().any(|a| a == "--jinja"));
        assert!(!legacy_args.iter().any(|a| a == "--reasoning"));

        let fallback_args = build_llama_args_with_capabilities(
            Path::new(r"C:\models\dir.gguf"),
            "director",
            DIRECTOR_HOST,
            DIRECTOR_PORT,
            DIRECTOR_CONTEXT_TOKENS,
            6,
            &LlamaServerCapabilities::minimal_fallback(),
        );
        assert!(!fallback_args.iter().any(|a| a == "--load-mode"));
        assert!(!fallback_args.iter().any(|a| a == "--no-mmap"));
        assert!(!fallback_args.iter().any(|a| a == "--parallel"));
        assert!(!fallback_args.iter().any(|a| a == "--cache-ram"));
        assert!(!fallback_args.iter().any(|a| a == "--ctx-checkpoints"));
        assert!(!fallback_args.iter().any(|a| a == "--jinja"));
        assert!(!fallback_args.iter().any(|a| a == "--reasoning"));
    }

    #[test]
    fn parses_nvidia_smi_csv_and_handles_invalid_gracefully() {
        let parsed = parse_nvidia_smi_csv("NVIDIA GeForce RTX 5070 Ti, 16303, 1240\n")
            .expect("valid nvidia-smi line");
        assert_eq!(parsed.gpu_name, "NVIDIA GeForce RTX 5070 Ti");
        assert_eq!(parsed.vram_total_mb, 16303);
        assert_eq!(parsed.vram_used_mb, 1240);

        assert!(parse_nvidia_smi_csv("").is_none());
        assert!(parse_nvidia_smi_csv("broken,line").is_none());
        assert!(parse_nvidia_smi_csv("GPU,NaN,0").is_none());
    }

    #[test]
    fn nvidia_smi_candidates_are_strictly_absolute_without_relative_fallback() {
        use std::ffi::OsStr;

        let empty = trusted_nvidia_smi_candidates(None, None);
        assert!(empty.is_empty());

        let rel = trusted_nvidia_smi_candidates(
            Some(OsStr::new("Windows")),
            Some(OsStr::new("Program Files")),
        );
        assert!(rel.is_empty(), "relative roots must be ignored");

        let valid = trusted_nvidia_smi_candidates(
            Some(OsStr::new(r"C:\Windows")),
            Some(OsStr::new(r"C:\Program Files")),
        );
        assert_eq!(
            valid,
            vec![
                PathBuf::from(r"C:\Windows\System32\nvidia-smi.exe"),
                PathBuf::from(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe"),
            ]
        );
        assert!(valid.iter().all(|p| p.is_absolute()));
    }

    #[test]
    fn parses_sse_lines_and_director_json_with_noise() {
        assert_eq!(parse_sse_line(""), SseLineResult::Ignore);
        assert_eq!(parse_sse_line(": keepalive"), SseLineResult::Ignore);
        assert_eq!(parse_sse_line("data: [DONE]"), SseLineResult::Done);
        assert_eq!(
            parse_sse_line(r#"data: {"choices":[{"delta":{"content":"Buonasera"}}]}"#),
            SseLineResult::Delta("Buonasera".to_string())
        );

        let raw = "Ecco il risultato:\n```json\n{\"summary\": \"Matteo entra nel salone.\", \"director_notes\": \"Tensione crescente.\"}\n```";
        let (sum, notes) =
            extract_director_memory_json(raw, "vecchio", "note").expect("json extracted");
        assert_eq!(sum, "Matteo entra nel salone.");
        assert_eq!(notes, "Tensione crescente.");

        assert!(extract_director_memory_json("senza graffe", "a", "b").is_none());
    }

    #[tokio::test]
    async fn streams_sse_tokens_from_local_mock_server_and_supports_cancel() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx_req, rx_req) = tokio::sync::oneshot::channel::<String>();

        let server_task = tokio::spawn(async move {
            let mut tx_req = Some(tx_req);
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut req_bytes = Vec::new();
                let mut tmp = [0u8; 2048];
                let mut expected_total: Option<usize> = None;
                loop {
                    let n = sock.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    req_bytes.extend_from_slice(&tmp[..n]);
                    if expected_total.is_none() {
                        if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                            let hdrs = String::from_utf8_lossy(&req_bytes[..pos]);
                            let content_len = hdrs
                                .lines()
                                .find_map(|l| {
                                    let (k, v) = l.split_once(':')?;
                                    if k.trim().eq_ignore_ascii_case("content-length") {
                                        v.trim().parse::<usize>().ok()
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            expected_total = Some(pos + 4 + content_len);
                        }
                    }
                    if let Some(total) = expected_total {
                        if req_bytes.len() >= total {
                            break;
                        }
                    }
                }
                if let Some(tx) = tx_req.take() {
                    let _ = tx.send(String::from_utf8_lossy(&req_bytes).into_owned());
                }
                let resp = concat!(
                    "HTTP/1.1 200 OK\r\n",
                    "Content-Type: text/event-stream\r\n",
                    "Connection: close\r\n\r\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Ciao \"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Matteo.\"}}]}\n\n",
                    "data: [DONE]\n\n"
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
                sock.shutdown().await.unwrap();
            }
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let built = BuiltPrompt {
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: "Saluta".to_string(),
            }],
            max_tokens: 120,
            temperature: 0.74,
            top_p: 0.92,
            min_p: 0.06,
            repeat_penalty: 1.06,
            repeat_last_n: 512,
            presence_penalty: 0.22,
            frequency_penalty: 0.12,
            activated_lore_ids: vec![],
            estimated_input_tokens: 10,
            stop_sequences: vec![
                "\n[Utente]:".to_string(),
                "\n[Matteo Ferri]:".to_string(),
            ],
        };

        let cancel = AtomicBool::new(false);
        let mut collected = Vec::new();
        let full = stream_chat_completion_from_url(&client, &url, &built, &cancel, |d| {
            collected.push(d.to_string());
        })
        .await
        .expect("stream succeeds");
        assert_eq!(full, "Ciao Matteo.");
        assert_eq!(collected, vec!["Ciao ", "Matteo."]);

        let raw_req = rx_req.await.expect("mock server captured HTTP request");
        let (_, body_str) = raw_req.split_once("\r\n\r\n").expect("HTTP headers/body separator");
        let req_json: Value = serde_json::from_str(body_str).expect("valid JSON request body");
        assert_eq!(
            req_json.get("stop"),
            Some(&json!(["\n[Utente]:", "\n[Matteo Ferri]:"]))
        );
        let min_p_sent = req_json
            .get("min_p")
            .and_then(|v| v.as_f64())
            .expect("min_p sent in actor payload");
        let repeat_penalty_sent = req_json
            .get("repeat_penalty")
            .and_then(|v| v.as_f64())
            .expect("repeat_penalty sent in actor payload");
        assert!((min_p_sent - 0.06).abs() < 0.001);
        assert!((repeat_penalty_sent - 1.06).abs() < 0.001);
        assert_eq!(req_json.get("repeat_last_n").and_then(|v| v.as_u64()), Some(512));
        let pres_sent = req_json
            .get("presence_penalty")
            .and_then(|v| v.as_f64())
            .expect("presence_penalty sent");
        let freq_sent = req_json
            .get("frequency_penalty")
            .and_then(|v| v.as_f64())
            .expect("frequency_penalty sent");
        assert!((pres_sent - 0.22).abs() < 0.001);
        assert!((freq_sent - 0.12).abs() < 0.001);
        assert_eq!(
            req_json
                .get("chat_template_kwargs")
                .and_then(|v| v.get("enable_thinking"))
                .and_then(|v| v.as_bool()),
            Some(false)
        );

        // Pre-set cancel flag -> stops immediately without yielding tokens
        let cancel_now = AtomicBool::new(true);
        let mut collected_cancelled = Vec::new();
        let full_cancelled =
            stream_chat_completion_from_url(&client, &url, &built, &cancel_now, |d| {
                collected_cancelled.push(d.to_string());
            })
            .await
            .expect("cancelled stream returns ok");
        assert!(full_cancelled.is_empty());
        assert!(collected_cancelled.is_empty());

        server_task.abort();
    }

    #[tokio::test]
    async fn director_completion_updates_unlocked_memory_and_respects_lock() {
        let db = seeded_db_arc();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let body = serde_json::json!({
                "choices": [{
                    "message": {
                        "content": "{\"summary\":\"Riassunto aggiornato dalla Regista.\",\"director_notes\":\"Nota regia nuova.\"}"
                    }
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let story = db.get_story("story_venezia_01").unwrap();
        let msgs = build_director_prompt_with_scenario(&story, None, 8);
        let raw = request_director_completion_from_url(&client, &url, &msgs)
            .await
            .expect("director http");
        let (s, n) =
            extract_director_memory_json(&raw, &story.memory.summary, &story.memory.director_notes)
                .unwrap();

        let base = crate::story_history::DirectorBase::from_story(&story);
        let updated = db
            .apply_director_result("story_venezia_01", &base, &s, &n, None)
            .unwrap()
            .memory
            .expect("updated when unlocked");
        assert_eq!(updated.summary, "Riassunto aggiornato dalla Regista.");
        assert_eq!(updated.director_notes, "Nota regia nuova.");

        // Con la memoria bloccata dall'utente il Regista non deve mai sovrascrivere.
        db.update_memory(
            "story_venezia_01",
            crate::db::MemoryUpdateInput {
                summary: "Bloccato".to_string(),
                director_notes: "Manuale".to_string(),
                locked_by_user: Some(true),
            },
        )
        .unwrap();
        let base =
            crate::story_history::DirectorBase::from_story(&db.get_story("story_venezia_01").unwrap());
        let skipped = db
            .apply_director_result("story_venezia_01", &base, "Altro", "Altro", None)
            .unwrap();
        assert!(skipped.memory.is_none());

        server.await.unwrap();
    }

    #[test]
    fn unreadable_backlog_does_not_freeze_the_notes() {
        let db = seeded_db_arc();
        let orch = DualAIOrchestrator::new(std::env::temp_dir().join("aicp_backlog_rt"), Arc::clone(&db));
        let mut story = db.get_story("story_venezia_01").unwrap();
        let model = story.messages[0].clone();
        story.messages = (0..40)
            .map(|i| {
                let mut m = model.clone();
                m.id = format!("m{i}");
                m
            })
            .collect();
        story.memory.seen_until = Some("m1".into());
        assert_eq!(orch.director_reading(&story).start, 2);
        for _ in 0..3 {
            orch.record_director_attempt(&story.id, false);
        }
        assert_eq!(orch.director_reading(&story), 32..40);
        orch.record_director_attempt(&story.id, true);
        assert_eq!(orch.director_reading(&story).start, 2);
    }

    #[test]
    fn windows_job_object_and_ram_query_work() {
        let _job = WindowsJobObject::new_kill_on_close();
        #[cfg(windows)]
        {
            assert!(_job.is_some());
            let (total, used) = query_ram_mb();
            assert!(total > 0);
            assert!(used <= total);
        }
    }

    #[tokio::test]
    async fn pre_turn_director_http_and_generation_guard_work() {
        let db = seeded_db_arc();
        let orch = Arc::new(DualAIOrchestrator::new(
            std::env::temp_dir().join("aicp_pre_turn_test_rt"),
            Arc::clone(&db),
        ));

        let guard = orch.begin_generation("story_venezia_01").expect("first guard");
        assert!(orch.is_generating("story_venezia_01"));
        assert!(orch.begin_generation("story_venezia_01").is_err());
        assert!(orch.request_stop_generation("story_venezia_01"));
        assert!(guard.cancel_flag().load(Ordering::SeqCst));
        drop(guard);
        assert!(!orch.is_generating("story_venezia_01"));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let body = json!({
                "choices": [{
                    "message": {
                        "content": "POSIZIONI: Clara vicino alla finestra.\nSTATO FISICO: Porta chiusa.\nGENERE GRAMMATICALE: Femminile.\nVINCOLI TURNO: Non ripetere il meteo."
                    }
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let msgs = vec![ChatMessage {
            role: "user".to_string(),
            content: "Controlla la scena".to_string(),
        }];
        let raw = request_pre_turn_director_from_url(&client, &url, &msgs)
            .await
            .expect("pre-turn http ok");
        let sanitized = sanitize_pre_turn_brief(&raw).expect("sanitized brief");
        assert!(sanitized.contains("POSIZIONI: Clara vicino alla finestra."));
        assert!(sanitized.contains("GENERE GRAMMATICALE: Femminile."));

        server.await.unwrap();
    }

    #[tokio::test]
    async fn director_json_request_falls_back_cleanly_on_http_400_and_parses_barrier() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            // 1a richiesta (con response_format): risponde 400 per simulare llama-server legacy
            let (mut sock1, _) = listener.accept().await.unwrap();
            let mut buf1 = [0u8; 4096];
            let n1 = sock1.read(&mut buf1).await.unwrap_or(0);
            let req1 = String::from_utf8_lossy(&buf1[..n1]);
            assert!(req1.contains("response_format"));
            assert!(req1.contains("enable_thinking"));
            let resp1 = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            sock1.write_all(resp1.as_bytes()).await.unwrap();
            sock1.shutdown().await.unwrap();

            // 2a richiesta (fallback senza response_format): risponde 200 OK con JSON semantico
            let (mut sock2, _) = listener.accept().await.unwrap();
            let mut buf2 = [0u8; 4096];
            let n2 = sock2.read(&mut buf2).await.unwrap_or(0);
            let req2 = String::from_utf8_lossy(&buf2[..n2]);
            assert!(!req2.contains("response_format"));
            assert!(req2.contains("enable_thinking"));
            let inner = json!({
                "posizioni": "Clara in doccia; Jeanne fuori tenda",
                "barriera_attiva": true,
                "descrizione_barriera": "tenda doccia chiusa",
                "stato_fisico": "Doccia attiva",
                "genere_grammaticale": "Femminile",
                "percepibile_da_ai": "«E cosa ne pensi?»",
                "nascosto_da_barriera": "Azione privata",
                "vincoli_turno": "Non aprire la tenda"
            })
            .to_string();
            let body = json!({
                "choices": [{ "message": { "content": inner } }]
            })
            .to_string();
            let resp2 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock2.write_all(resp2.as_bytes()).await.unwrap();
            sock2.shutdown().await.unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let msgs = vec![ChatMessage {
            role: "user".to_string(),
            content: "Analizza".to_string(),
        }];
        let raw = request_pre_turn_director_from_url(&client, &url, &msgs)
            .await
            .expect("fallback 200 ok");
        let parsed = parse_pre_turn_analysis(&raw, Some("«E cosa ne pensi?»")).expect("parsed");
        assert!(parsed.barrier_active);
        assert_eq!(
            parsed.filtered_last_user_turn.as_deref(),
            Some("«E cosa ne pensi?»")
        );

        server.await.unwrap();
    }

    #[tokio::test]
    async fn director_completion_strips_leftover_think_blocks_from_thinking_models() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.contains("\"enable_thinking\":false"));
            let content = "<think>ragiono con {parentesi} che non sono il JSON</think>{\"summary\":\"Riassunto pulito\",\"director_notes\":\"Nota pulita\"}";
            let body = json!({ "choices": [{ "message": { "content": content } }] }).to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let msgs = vec![ChatMessage {
            role: "user".to_string(),
            content: "Aggiorna la memoria".to_string(),
        }];
        let raw = request_director_completion_from_url(&client, &url, &msgs)
            .await
            .expect("risposta 200 ok");
        assert!(!raw.contains("<think>"));
        let (summary, notes) =
            extract_director_memory_json(&raw, "vecchio", "vecchie").expect("json estratto");
        assert_eq!(summary, "Riassunto pulito");
        assert_eq!(notes, "Nota pulita");

        server.await.unwrap();
    }

    #[test]
    fn build_vision_llama_args_includes_mmproj_cuda_and_jinja() {
        let args = build_vision_llama_args(
            Path::new(r"C:\models\qwen3-vl.gguf"),
            Path::new(r"C:\models\qwen3-vl.mmproj.gguf"),
            VISION_HOST,
            VISION_PORT,
            VISION_CONTEXT_TOKENS,
        );
        assert!(args.windows(2).any(|w| w == ["--port", "8773"]));
        assert!(args
            .windows(2)
            .any(|w| w == ["--mmproj", r"C:\models\qwen3-vl.mmproj.gguf"]));
        assert!(args.windows(2).any(|w| w == ["--n-gpu-layers", "999"]));
        assert!(args.contains(&"--jinja".to_string()));
    }

    #[test]
    fn strip_think_tags_and_build_vision_messages_format() {
        let cleaned = strip_think_tags("<think>ragionamento interno</think>\nOcchi verdi, capelli corvini.");
        assert_eq!(cleaned, "Occhi verdi, capelli corvini.");

        let imgs = vec![
            "data:image/jpeg;base64,AAA=".to_string(),
            "data:image/png;base64,BBB=".to_string(),
        ];
        let msgs = build_vision_appearance_messages("character", "Elena", &imgs);
        let arr = msgs.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["role"], "system");
        let parts = arr[1]["content"].as_array().unwrap();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0]["type"], "image_url");
        assert_eq!(parts[1]["type"], "image_url");
        assert_eq!(parts[2]["type"], "text");
        assert!(parts[2]["text"].as_str().unwrap().contains("Elena"));
    }

    #[tokio::test]
    async fn request_vision_completion_from_url_sends_images_and_parses_text() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.contains("image_url"));
            assert!(req.contains("data:image/jpeg;base64,/9j/"));

            let body = json!({
                "choices": [{
                    "message": {
                        "content": "<think>analisi</think>Donna sulla trentina, occhi verdi e cappotto scuro."
                    }
                }]
            })
            .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.shutdown().await.unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("http://{addr}/v1/chat/completions");
        let msgs = build_vision_appearance_messages(
            "character",
            "Beatrice",
            &["data:image/jpeg;base64,/9j/".to_string()],
        );
        let out = request_vision_completion_from_url(&client, &url, msgs)
            .await
            .expect("vision response ok");
        assert_eq!(out, "Donna sulla trentina, occhi verdi e cappotto scuro.");
        server.await.unwrap();
    }

    #[test]
    fn director_memory_json_rejects_english_drift_and_extracts_valid_auto_lore() {
        let english_raw = r#"{
            "summary": "She stepped into the hallway while he waited near the closed door and looked at her softly.",
            "director_notes": "Luoghi: Clara in corridoio | Barriere: porta chiusa",
            "lore_entry": {
                "title": "Medaglione d'argento di famiglia",
                "keywords": ["medaglione", "argento", "famiglia"],
                "content": "Elena rivela che il medaglione d'argento apparteneva alla nonna e nasconde una data incisa sul retro."
            }
        }"#;
        let (sum, notes, lore) = extract_director_memory_and_lore_json(
            english_raw,
            "Riassunto italiano precedente sicuro.",
            "Note precedenti.",
            &[],
            "Elena",
        )
        .expect("parsed");
        // Il summary in inglese viene respinto preservando quello italiano precedente
        assert_eq!(sum, "Riassunto italiano precedente sicuro.");
        // Le note in italiano vengono accettate
        assert!(notes.contains("Clara in corridoio"));
        // La voce Lorebook in italiano viene estratta correttamente
        let entry = lore.expect("auto lore extracted");
        assert_eq!(entry.title, "Medaglione d'argento di famiglia");
        assert!(!entry.always_active);
    }
}
