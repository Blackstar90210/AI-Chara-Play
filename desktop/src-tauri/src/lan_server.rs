use crate::chat_service::{continue_story_shared, rewind_story_shared, undo_rewind_shared};
use crate::chat_service::{
    extract_lorebook_event_from_message_shared, regenerate_chat_variant_shared,
    regenerate_director_memory_shared, send_chat_message_shared, start_story_with_ai_shared,
    trigger_lore_event_shared,
};
use crate::commands::{build_dual_ai_info, build_dual_ai_info_with_starting, DualAiInfo};
use crate::db::{
    Character, DatabaseManager, DeleteResult, LorebookEntry, LorebookInput, MemoryUpdateInput,
    Message, Persona, Scenario, SendMessageInput, Story, StoryCreateInput, StoryMemory,
    StorySettingsPatch,
};
use crate::events_hub::{HubEvent, SharedEventHub};
use crate::lan_auth::{
    build_qr_payload, build_qr_svg, detect_private_interfaces, is_private_lan_ip, normalize_ip,
    AuthorizedSession, LanAuthError, LanAuthManager, LanInterfaceInfo, PairedDeviceView,
    DEFAULT_LAN_PORT, MIN_ANDROID_SDK, MIN_MANUAL_PORT,
};
use crate::lan_tls::LanIdentity;
use crate::llama_orchestrator::DualAIOrchestrator;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub(crate) const LAN_CONFIG_PREF_KEY: &str = "lan_config";
const LAN_PROTOCOL: &str = "aicp-lan-v3";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLanConfig {
    #[serde(default = "default_port_mode")]
    pub port_mode: String,
    #[serde(default = "default_manual_port")]
    pub manual_port: u16,
    #[serde(default)]
    pub preferred_ip: Option<String>,
    #[serde(default)]
    pub auto_start: bool,
}

fn default_port_mode() -> String {
    "auto".to_string()
}

fn default_manual_port() -> u16 {
    DEFAULT_LAN_PORT
}

impl Default for StoredLanConfig {
    fn default() -> Self {
        Self {
            port_mode: default_port_mode(),
            manual_port: default_manual_port(),
            preferred_ip: None,
            auto_start: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanStatus {
    pub enabled: bool,
    pub running: bool,
    pub auto_start: bool,
    pub port_mode: String,
    pub manual_port: u16,
    pub active_port: u16,
    pub selected_interface_ip: String,
    pub interfaces: Vec<LanInterfaceInfo>,
    pub lan_url: String,
    pub qr_payload: String,
    pub qr_svg: String,
    /// Codice da confrontare sul telefono quando ci si collega senza QR.
    #[serde(default)]
    pub security_code: String,
    pub pin_display: String,
    pub pin_mode: String,
    /// Troppi PIN sbagliati: nessun nuovo telefono finché non si cambia PIN.
    #[serde(default)]
    pub pin_locked: bool,
    pub active_devices: Vec<PairedDeviceView>,
    pub active_sessions: usize,
    pub last_error: Option<String>,
}

struct RunningServerHandle {
    bound_port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

struct LanRuntimeState {
    config: StoredLanConfig,
    running: Option<RunningServerHandle>,
    last_error: Option<String>,
}

pub struct LanServerManager {
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    auth: Arc<LanAuthManager>,
    runtime: Mutex<LanRuntimeState>,
    lifecycle_lock: tokio::sync::Mutex<()>,
    identity: OnceLock<LanIdentity>,
}

#[derive(Clone)]
struct HttpContext {
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    auth: Arc<LanAuthManager>,
    server: Arc<LanServerManager>,
}

impl LanServerManager {
    pub fn new(
        db: Arc<DatabaseManager>,
        orchestrator: Arc<DualAIOrchestrator>,
        events: Arc<SharedEventHub>,
    ) -> Arc<Self> {
        let config = load_stored_lan_config(&db);
        let auth = Arc::new(LanAuthManager::with_db(Arc::clone(&db)));
        Arc::new(Self {
            db,
            orchestrator,
            events,
            auth,
            runtime: Mutex::new(LanRuntimeState {
                config,
                running: None,
                last_error: None,
            }),
            lifecycle_lock: tokio::sync::Mutex::new(()),
            identity: OnceLock::new(),
        })
    }

    fn identity(&self) -> Result<&LanIdentity, String> {
        if let Some(identity) = self.identity.get() {
            return Ok(identity);
        }
        let created = LanIdentity::load_or_create(&self.db)?;
        Ok(self.identity.get_or_init(|| created))
    }

    fn fingerprint(&self) -> String {
        self.identity().map(LanIdentity::fingerprint).unwrap_or_default()
    }

    pub fn status(&self) -> LanStatus {
        let interfaces = detect_private_interfaces();
        let (config, running_port, last_error) = {
            let g = self.runtime.lock().expect("lan runtime lock");
            (
                g.config.clone(),
                g.running.as_ref().map(|r| r.bound_port),
                g.last_error.clone(),
            )
        };

        let selected_ip = choose_interface_ip(&interfaces, config.preferred_ip.as_deref());
        let effective_port = running_port.unwrap_or_else(|| {
            if config.port_mode == "manual" {
                config.manual_port
            } else {
                DEFAULT_LAN_PORT
            }
        });
        let lan_url = format!("https://{selected_ip}:{effective_port}");
        let fingerprint = self.fingerprint();
        // Senza impronta niente QR: un collegamento non verificabile non va mai proposto.
        let (qr_payload, qr_svg, security_code) = if fingerprint.is_empty() {
            Default::default()
        } else {
            let payload = build_qr_payload(&selected_ip, effective_port, &fingerprint);
            let svg = build_qr_svg(&payload).unwrap_or_default();
            (payload, svg, crate::lan_tls::security_code(&fingerprint))
        };
        let (pin_display, pin_mode, active_devices, active_sessions) =
            self.auth.snapshot_for_desktop();

        LanStatus {
            enabled: self.auth.is_enabled(),
            running: running_port.is_some(),
            auto_start: config.auto_start,
            port_mode: config.port_mode,
            manual_port: config.manual_port,
            active_port: effective_port,
            selected_interface_ip: selected_ip,
            interfaces,
            lan_url,
            qr_payload,
            qr_svg,
            security_code,
            pin_display,
            pin_locked: self.auth.pin_locked(),
            pin_mode,
            active_devices,
            active_sessions,
            last_error,
        }
    }

    pub fn notify_desktop_status(&self) {
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
    }

    pub async fn set_enabled(self: &Arc<Self>, enabled: bool) -> Result<LanStatus, String> {
        let _guard = self.lifecycle_lock.lock().await;
        if enabled {
            self.start_internal().await?;
        } else {
            self.stop_sync();
        }
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        Ok(snap)
    }

    pub fn set_auto_start(&self, auto_start: bool) -> Result<LanStatus, String> {
        {
            let mut g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
            g.config.auto_start = auto_start;
            save_stored_lan_config(&self.db, &g.config)?;
        }
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        Ok(snap)
    }

    pub async fn maybe_auto_start(self: &Arc<Self>) {
        let _guard = self.lifecycle_lock.lock().await;
        let should_start = self
            .runtime
            .lock()
            .map(|g| g.config.auto_start)
            .unwrap_or(false);
        if !should_start {
            return;
        }
        if let Err(err) = self.start_internal().await {
            if let Ok(mut g) = self.runtime.lock() {
                g.last_error = Some(err);
            }
        }
        self.notify_desktop_status();
    }

    pub async fn set_port_config(
        self: &Arc<Self>,
        port_mode: &str,
        manual_port: Option<u16>,
    ) -> Result<LanStatus, String> {
        let _guard = self.lifecycle_lock.lock().await;
        let mode = port_mode.trim().to_ascii_lowercase();
        if mode != "auto" && mode != "manual" {
            return Err("Modalità porta non valida (usa 'auto' o 'manual').".to_string());
        }

        let validated_port = match manual_port {
            Some(p) => {
                if p < MIN_MANUAL_PORT {
                    return Err(format!(
                        "La porta manuale deve essere compresa tra {MIN_MANUAL_PORT} e 65535."
                    ));
                }
                p
            }
            None => {
                let g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
                g.config.manual_port
            }
        };

        let was_running = {
            let mut g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
            g.config.port_mode = mode;
            g.config.manual_port = validated_port;
            g.last_error = None;
            save_stored_lan_config(&self.db, &g.config)?;
            g.running.is_some()
        };

        if was_running {
            self.auth.set_enabled(false);
            self.events
                .emit_server_paused("Riavvio collegamento Wi-Fi su nuova porta in corso.");
            self.stop_listener_only();
            if let Err(err) = self.start_internal().await {
                self.auth.set_enabled(false);
                if let Ok(mut g) = self.runtime.lock() {
                    g.last_error = Some(err.clone());
                }
                self.notify_desktop_status();
                return Err(err);
            }
        }

        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        Ok(snap)
    }

    pub fn set_interface(&self, ip: &str) -> Result<LanStatus, String> {
        let trimmed = ip.trim();
        let parsed: std::net::IpAddr = trimmed
            .parse()
            .map_err(|_| "Indirizzo IP interfaccia non valido.".to_string())?;
        if !is_private_lan_ip(parsed) || parsed.is_loopback() {
            return Err(
                "È possibile selezionare solo un indirizzo privato della rete Wi-Fi/LAN."
                    .to_string(),
            );
        }

        {
            let mut g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
            g.config.preferred_ip = Some(trimmed.to_string());
            save_stored_lan_config(&self.db, &g.config)?;
        }
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        Ok(snap)
    }

    pub fn regenerate_pin(&self, custom_pin: Option<&str>) -> Result<LanStatus, String> {
        self.auth.regenerate_pin(custom_pin)?;
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        Ok(snap)
    }

    pub fn disconnect_device(&self, device_id: &str) -> LanStatus {
        if self.auth.disconnect_device(device_id) {
            self.events.emit_session_revoked(
                Some(device_id.to_string()),
                "Dispositivo scollegato dal PC.",
            );
        }
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        snap
    }

    pub fn disconnect_all_devices(&self) -> LanStatus {
        if self.auth.disconnect_all() > 0 {
            self.events
                .emit_session_revoked(None, "Tutti i dispositivi sono stati scollegati dal PC.");
        }
        let snap = self.status();
        self.events.emit_lan_state_to_desktop(&snap);
        snap
    }

    pub fn stop_sync(&self) {
        self.auth.set_enabled(false);
        self.events
            .emit_server_paused("Collegamento Smartphone messo in pausa sul PC.");
        self.stop_listener_only();
        if let Ok(mut g) = self.runtime.lock() {
            g.last_error = None;
        }
    }

    fn stop_listener_only(&self) {
        if let Ok(mut g) = self.runtime.lock() {
            if let Some(mut handle) = g.running.take() {
                if let Some(tx) = handle.shutdown_tx.take() {
                    let _ = tx.send(());
                }
            }
        }
    }

    async fn start_internal(self: &Arc<Self>) -> Result<(), String> {
        let (already_running, config) = {
            let g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
            (g.running.is_some(), g.config.clone())
        };
        if already_running {
            self.auth.set_enabled(true);
            return Ok(());
        }

        let spawn_handle = tokio::runtime::Handle::try_current()
            .map_err(|_| "Runtime asincrono non disponibile per avviare il server LAN.".to_string())?;

        let listener = bind_lan_listener(&config).await.map_err(|err| {
            if let Ok(mut g) = self.runtime.lock() {
                g.last_error = Some(err.clone());
            }
            err
        })?;
        let bound_port = listener
            .local_addr()
            .map_err(|e| format!("Impossibile leggere la porta del server LAN: {e}"))?
            .port();

        self.identity()?;
        self.auth.set_enabled(true);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        let ctx = HttpContext {
            db: Arc::clone(&self.db),
            orchestrator: Arc::clone(&self.orchestrator),
            events: Arc::clone(&self.events),
            auth: Arc::clone(&self.auth),
            server: Arc::clone(self),
        };
        let router = build_lan_router(ctx);

        {
            let mut g = self.runtime.lock().map_err(|_| "Errore stato LAN.".to_string())?;
            g.running = Some(RunningServerHandle {
                bound_port,
                shutdown_tx: Some(shutdown_tx),
            });
            g.last_error = None;
        }

        let server = Arc::clone(self);
        spawn_handle.spawn(async move {
            if let Ok(identity) = server.identity() {
                let _ = crate::lan_tls::serve(listener, router, identity, shutdown_rx).await;
            }
        });

        Ok(())
    }

    #[cfg(test)]
    pub fn auth_for_test(&self) -> &Arc<LanAuthManager> {
        &self.auth
    }
}

async fn bind_lan_listener(config: &StoredLanConfig) -> Result<TcpListener, String> {
    if config.port_mode == "manual" {
        let port = config.manual_port.max(MIN_MANUAL_PORT);
        return TcpListener::bind(("0.0.0.0", port)).await.map_err(|e| {
            format!(
                "La porta manuale {port} non è disponibile ({e}). Scegli un'altra porta oppure passa a «Porta Automatica»."
            )
        });
    }

    // Modalità Porta Automatica: prova 8780, poi 8781..=8799, poi porta libera assegnata da Windows.
    for port in DEFAULT_LAN_PORT..=(DEFAULT_LAN_PORT + 19) {
        if let Ok(listener) = TcpListener::bind(("0.0.0.0", port)).await {
            return Ok(listener);
        }
    }
    TcpListener::bind(("0.0.0.0", 0))
        .await
        .map_err(|e| format!("Impossibile aprire una porta Wi-Fi locale automatica: {e}"))
}

fn load_stored_lan_config(db: &DatabaseManager) -> StoredLanConfig {
    let Ok(Some(val)) = db.get_json_preference(LAN_CONFIG_PREF_KEY) else {
        return StoredLanConfig::default();
    };
    let mut cfg: StoredLanConfig = serde_json::from_value(val).unwrap_or_default();
    if cfg.port_mode != "auto" && cfg.port_mode != "manual" {
        cfg.port_mode = "auto".to_string();
    }
    if cfg.manual_port < MIN_MANUAL_PORT {
        cfg.manual_port = DEFAULT_LAN_PORT;
    }
    cfg
}

fn save_stored_lan_config(db: &DatabaseManager, cfg: &StoredLanConfig) -> Result<(), String> {
    let val = serde_json::to_value(cfg)
        .map_err(|e| format!("Errore serializzazione configurazione LAN: {e}"))?;
    db.set_json_preference(LAN_CONFIG_PREF_KEY, &val)
}

fn choose_interface_ip(interfaces: &[LanInterfaceInfo], preferred: Option<&str>) -> String {
    if let Some(pref) = preferred {
        if interfaces.iter().any(|i| i.ip == pref) {
            return pref.to_string();
        }
    }
    interfaces
        .first()
        .map(|i| i.ip.clone())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

// ======================================================================
// Router HTTP/SSE axum (solo API JSON + SSE per Android 15+)
// ======================================================================

pub fn build_lan_router_for_tests(
    db: Arc<DatabaseManager>,
    orchestrator: Arc<DualAIOrchestrator>,
    events: Arc<SharedEventHub>,
    server: Arc<LanServerManager>,
) -> Router {
    let ctx = HttpContext {
        db,
        orchestrator,
        events,
        auth: Arc::clone(&server.auth),
        server,
    };
    build_lan_router(ctx)
}

fn build_lan_router(ctx: HttpContext) -> Router {
    Router::new()
        .route("/", get(handle_root_android_only))
        .route("/api/v2/lan/ping", get(handle_ping))
        .route("/api/v2/lan/pair", post(handle_pair))
        .route("/api/v2/lan/logout", post(handle_logout))
        .route("/api/v2/lan/bootstrap", get(handle_bootstrap))
        .route("/api/v2/lan/ai/status", get(handle_ai_status))
        .route("/api/v2/lan/ai/director", post(handle_set_director))
        .route("/api/v2/lan/ai/start", post(handle_start_ai))
        .route("/api/v2/lan/stories", get(handle_list_stories).post(handle_create_story))
        .route(
            "/api/v2/lan/stories/:id",
            get(handle_get_story).delete(handle_delete_story),
        )
        .route("/api/v2/lan/stories/:id/settings", patch(handle_patch_story_settings))
        .route("/api/v2/lan/stories/:id/start", post(handle_start_story))
        .route("/api/v2/lan/stories/:id/lore-event", post(handle_trigger_lore_event))
        .route("/api/v2/lan/stories/:id/messages", post(handle_send_message))
        .route(
            "/api/v2/lan/stories/:id/messages/:msg_id/regenerate",
            post(handle_regenerate_message),
        )
        .route(
            "/api/v2/lan/stories/:id/messages/:msg_id/lorebook",
            post(handle_extract_lorebook_from_message),
        )
        .route(
            "/api/v2/lan/stories/:id/messages/:msg_id",
            patch(handle_edit_message),
        )
        .route(
            "/api/v2/lan/stories/:id/messages/:msg_id/variant",
            post(handle_set_message_variant),
        )
        .route("/api/v2/lan/stories/:id/rewind", post(handle_rewind_story))
        .route("/api/v2/lan/stories/:id/rewind/undo", post(handle_undo_rewind))
        .route("/api/v2/lan/stories/:id/continue", post(handle_continue_story))
        .route("/api/v2/lan/stories/:id/stop", post(handle_stop_story))
        .route("/api/v2/lan/stories/:id/memory", put(handle_update_memory))
        .route(
            "/api/v2/lan/stories/:id/memory/regenerate",
            post(handle_regenerate_memory),
        )
        .route(
            "/api/v2/lan/stories/:id/lorebook",
            get(handle_list_lorebook).post(handle_create_lorebook),
        )
        .route(
            "/api/v2/lan/stories/:id/lorebook/:entry_id",
            patch(handle_update_lorebook).delete(handle_delete_lorebook),
        )
        .route("/api/v2/lan/events", get(handle_sse_events))
        .with_state(ctx)
}

fn api_error(status: StatusCode, code: &str, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({
            "error": code,
            "message": message.into(),
        })),
    )
        .into_response()
}

fn auth_error_response(err: LanAuthError) -> Response {
    let status = StatusCode::from_u16(err.http_status).unwrap_or(StatusCode::FORBIDDEN);
    api_error(status, err.code, err.message)
}

fn domain_error_response(err: String) -> Response {
    let (status, code) = if err.contains("non trovat") {
        (StatusCode::NOT_FOUND, "REQUEST_ERROR")
    } else if err.starts_with("DUAL_AI_NOT_READY:") {
        (StatusCode::CONFLICT, "DUAL_AI_NOT_READY")
    } else if err.starts_with("ACTOR_NOT_READY:") {
        (StatusCode::CONFLICT, "ACTOR_NOT_READY")
    } else if err.starts_with("DIRECTOR_NOT_READY:") {
        (StatusCode::CONFLICT, "DIRECTOR_NOT_READY")
    } else if err.starts_with("STORY_BUSY:") {
        (StatusCode::CONFLICT, "STORY_BUSY")
    } else {
        (StatusCode::BAD_REQUEST, "REQUEST_ERROR")
    };
    api_error(status, code, err)
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("Bearer ") {
        Some(rest.trim())
    } else {
        trimmed.strip_prefix("bearer ").map(str::trim)
    }
}

fn require_private_and_enabled(ctx: &HttpContext, addr: SocketAddr) -> Result<(), Response> {
    let ip = normalize_ip(addr.ip());
    if !is_private_lan_ip(ip) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "LAN_FORBIDDEN_ORIGIN",
            "Connessione rifiutata: consentita solo sulla rete Wi-Fi privata locale.",
        ));
    }
    if !ctx.auth.is_enabled() {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "LAN_DISABLED",
            "Collegamento Smartphone spento sul PC.",
        ));
    }
    Ok(())
}

fn require_auth(
    ctx: &HttpContext,
    addr: SocketAddr,
    headers: &HeaderMap,
) -> Result<AuthorizedSession, Response> {
    let token = extract_bearer_token(headers);
    ctx.auth
        .authorize_bearer(addr.ip(), token)
        .map_err(auth_error_response)
}

async fn handle_root_android_only(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
) -> Response {
    if let Err(resp) = require_private_and_enabled(&ctx, addr) {
        return resp;
    }
    api_error(
        StatusCode::NOT_FOUND,
        "ANDROID_COMPANION_ONLY",
        "Questo indirizzo è riservato all'app companion Android AI Chara-Play (Android 15+).",
    )
}

async fn handle_ping(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
) -> Response {
    if let Err(resp) = require_private_and_enabled(&ctx, addr) {
        return resp;
    }
    Json(json!({
        "app_name": crate::commands::APP_NAME,
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": LAN_PROTOCOL,
        "min_android_sdk": MIN_ANDROID_SDK,
        "requires_pin": true,
        "pin_mode": ctx.auth.pin_mode(),
        "android_only": true,
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct PairRequest {
    pin: String,
    #[serde(default)]
    device_name: Option<String>,
    #[serde(default)]
    android_sdk: Option<u32>,
}

async fn handle_pair(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    Json(body): Json<PairRequest>,
) -> Response {
    let was_locked = ctx.auth.pin_locked();
    match ctx.auth.verify_pin_and_pair(
        addr.ip(),
        &body.pin,
        body.device_name.as_deref(),
        body.android_sdk,
    ) {
        Ok(paired) => {
            for evicted_id in paired.evicted_device_ids {
                ctx.events.emit_session_revoked(
                    Some(evicted_id),
                    "Limite massimo di dispositivi abbinati raggiunto: dispositivo più vecchio rimosso.",
                );
            }
            ctx.server.notify_desktop_status();
            Json(json!({
                "session_token": paired.session_token,
                "device_id": paired.device_id,
                "expires_in_seconds": paired.expires_in_seconds,
                "server_version": env!("CARGO_PKG_VERSION"),
                "app_name": crate::commands::APP_NAME,
                "protocol": LAN_PROTOCOL,
            }))
            .into_response()
        }
        Err(err) => {
            // Le Quinte avvisano una volta sola, quando gli abbinamenti si fermano per troppi errori.
            if !was_locked && ctx.auth.pin_locked() {
                ctx.server.notify_desktop_status();
            }
            auth_error_response(err)
        }
    }
}

async fn handle_logout(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    if let Some(tok) = extract_bearer_token(&headers) {
        if let Some(device_id) = ctx.auth.revoke_token(tok) {
            ctx.events
                .emit_session_revoked(Some(device_id), "Disconnessione richiesta dallo smartphone.");
            ctx.server.notify_desktop_status();
        }
    }
    Json(json!({ "logged_out": true })).into_response()
}

#[derive(Debug, Serialize)]
struct BootstrapPayload {
    server_version: String,
    dual_ai: DualAiInfo,
    director_enabled: bool,
    personas: Vec<Persona>,
    characters: Vec<Character>,
    scenarios: Vec<Scenario>,
    stories: Vec<Story>,
    active_story_id: Option<String>,
}

async fn handle_bootstrap(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    ctx.server.notify_desktop_status();

    let director_enabled = ctx.db.get_director_enabled().unwrap_or(true);
    let snap = ctx.orchestrator.status_snapshot();
    let dual_ai = build_dual_ai_info(director_enabled, Some(&snap));
    let prefs = ctx.db.get_preferences().unwrap_or_default();

    let personas = match ctx.db.list_personas() {
        Ok(v) => v,
        Err(e) => return domain_error_response(e),
    };
    let characters = match ctx.db.list_characters() {
        Ok(v) => v,
        Err(e) => return domain_error_response(e),
    };
    let scenarios = match ctx.db.list_scenarios() {
        Ok(v) => v,
        Err(e) => return domain_error_response(e),
    };
    let stories = match ctx.db.list_story_cards() {
        Ok(v) => v,
        Err(e) => return domain_error_response(e),
    };

    Json(BootstrapPayload {
        server_version: env!("CARGO_PKG_VERSION").to_string(),
        dual_ai,
        director_enabled,
        personas,
        characters,
        scenarios,
        stories,
        active_story_id: prefs.active_story_id,
    })
    .into_response()
}

async fn handle_ai_status(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let director_enabled = ctx.db.get_director_enabled().unwrap_or(true);
    let snap = ctx.orchestrator.status_snapshot();
    let dual_ai = build_dual_ai_info(director_enabled, Some(&snap));
    Json(json!({
        "director_enabled": director_enabled,
        "dual_ai": dual_ai,
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct SetDirectorBody {
    enabled: bool,
}

async fn handle_set_director(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Json(body): Json<SetDirectorBody>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    if let Err(e) = ctx.db.set_director_enabled(body.enabled) {
        return domain_error_response(e);
    }
    ctx.orchestrator.sync_metadata();
    let snap = ctx.orchestrator.status_snapshot();
    let dual_ai = build_dual_ai_info(body.enabled, Some(&snap));
    ctx.events.emit_ai_status(dual_ai.clone());
    ctx.events.emit_stories_changed("director_toggled");
    Json(json!({
        "director_enabled": body.enabled,
        "dual_ai": dual_ai,
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct StartAiBody {
    role: String,
}

async fn handle_start_ai(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Json(body): Json<StartAiBody>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let role = body.role.trim().to_ascii_lowercase();
    if role != "actor" && role != "director" && role != "both" {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_AI_ROLE",
            "Ruolo AI non valido (usa 'actor', 'director' oppure 'both').",
        );
    }

    let start_actor = role == "actor" || role == "both";
    let start_director = role == "director" || role == "both";

    if start_director {
        if let Err(e) = ctx.db.set_director_enabled(true) {
            return domain_error_response(e);
        }
        ctx.orchestrator.sync_metadata();
        ctx.events.emit_stories_changed("director_toggled");
    }

    let director_enabled = ctx.db.get_director_enabled().unwrap_or(true);
    let snap = ctx.orchestrator.status_snapshot();
    let actor_needs_start = start_actor && snap.actor.status != "ready";
    let director_needs_start = start_director && snap.director.status != "ready";

    let dual_ai = build_dual_ai_info_with_starting(
        director_enabled,
        Some(&snap),
        actor_needs_start,
        director_needs_start,
    );
    ctx.events.emit_ai_status(dual_ai.clone());

    if actor_needs_start {
        let orch = Arc::clone(&ctx.orchestrator);
        let db = Arc::clone(&ctx.db);
        let events = Arc::clone(&ctx.events);
        tokio::spawn(async move {
            let failed = orch.start_role("actor").await.err();
            let dir_en = db.get_director_enabled().unwrap_or(true);
            let mut info = build_dual_ai_info(dir_en, Some(&orch.status_snapshot()));
            // Senza un modello attivo il motore resta a riposo: il telefono deve sapere perché.
            if let Some(reason) = failed {
                info.actor_status = "error".to_string();
                info.actor_status_message = reason;
            }
            events.emit_ai_status(info);
        });
    }

    if director_needs_start {
        let orch = Arc::clone(&ctx.orchestrator);
        let db = Arc::clone(&ctx.db);
        let events = Arc::clone(&ctx.events);
        tokio::spawn(async move {
            let failed = orch.start_role("director").await.err();
            let dir_en = db.get_director_enabled().unwrap_or(true);
            let mut info = build_dual_ai_info(dir_en, Some(&orch.status_snapshot()));
            // Senza un modello attivo il motore resta a riposo: il telefono deve sapere perché.
            if let Some(reason) = failed {
                info.director_status = "error".to_string();
                info.director_status_message = reason;
            }
            events.emit_ai_status(info);
        });
    }

    let message = match (actor_needs_start, director_needs_start) {
        (true, true) => "Attore e Regista si stanno preparando sul PC.",
        (true, false) => "L'Attore si sta preparando sul PC.",
        (false, true) => "Il Regista si sta preparando sul PC.",
        (false, false) => "I motori AI richiesti sono già attivi e pronti sul PC.",
    };

    (
        StatusCode::OK,
        Json(json!({
            "started": actor_needs_start || director_needs_start,
            "role": role,
            "message": message,
            "director_enabled": director_enabled,
            "dual_ai": dual_ai,
        })),
    )
        .into_response()
}

async fn handle_list_stories(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.list_story_cards() {
        Ok(list) => Json(list).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_create_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Json(input): Json<StoryCreateInput>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.create_story(input) {
        Ok(story) => {
            ctx.events.emit_story_updated(&story.id, "story_created");
            Json(story).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

async fn handle_get_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.get_story(&id) {
        Ok(story) => Json(story).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_delete_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let res: Result<DeleteResult, String> = ctx
        .orchestrator
        .reserve_story(&id)
        .and_then(|_reserved| ctx.db.delete_story(&id));
    match res {
        Ok(del) => {
            ctx.events.emit_stories_changed("story_deleted");
            Json(del).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

async fn handle_patch_story_settings(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(patch): Json<StorySettingsPatch>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.update_story_settings(&id, patch) {
        Ok(story) => {
            ctx.events.emit_story_updated(&id, "settings_updated");
            Json(story).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

#[derive(Debug, Deserialize, Default)]
struct StartStoryLanBody {
    #[serde(default)]
    target_character_id: Option<String>,
    #[serde(default)]
    use_simulation: Option<bool>,
}

async fn handle_start_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<StartStoryLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match start_story_with_ai_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        req.target_character_id.as_deref(),
        req.use_simulation,
    ) {
        Ok(res) => Json(res).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_trigger_lore_event(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<StartStoryLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match trigger_lore_event_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        req.target_character_id.as_deref(),
        req.use_simulation,
    ) {
        Ok(res) => Json(res).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_send_message(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SendMessageInput>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match send_chat_message_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        input,
    ) {
        Ok(res) => Json(res).into_response(),
        Err(e) => domain_error_response(e),
    }
}

#[derive(Debug, Deserialize, Default)]
struct RegenerateLanBody {
    #[serde(default)]
    use_simulation: Option<bool>,
}

async fn handle_regenerate_message(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, msg_id)): Path<(String, String)>,
    body: Option<Json<RegenerateLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match regenerate_chat_variant_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        &msg_id,
        req.use_simulation,
    ) {
        Ok(res) => Json(res).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_extract_lorebook_from_message(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, msg_id)): Path<(String, String)>,
    body: Option<Json<RegenerateLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match extract_lorebook_event_from_message_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        &msg_id,
        req.use_simulation,
    )
    .await
    {
        Ok(entry) => Json(entry).into_response(),
        Err(e) => domain_error_response(e),
    }
}

#[derive(Debug, Deserialize)]
struct EditMessageBody {
    content: String,
}

async fn handle_edit_message(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, msg_id)): Path<(String, String)>,
    Json(body): Json<EditMessageBody>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let res: Result<Message, String> = ctx
        .orchestrator
        .reserve_story(&id)
        .and_then(|_reserved| ctx.db.edit_message(&id, &msg_id, &body.content));
    match res {
        Ok(msg) => {
            ctx.events.emit_story_updated(&id, "message_edited");
            Json(msg).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

#[derive(Debug, Deserialize)]
struct SetVariantBody {
    variant_index: usize,
}

async fn handle_set_message_variant(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, msg_id)): Path<(String, String)>,
    Json(body): Json<SetVariantBody>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let res = ctx
        .orchestrator
        .reserve_story(&id)
        .and_then(|_reserved| ctx.db.set_message_variant(&id, &msg_id, body.variant_index));
    match res {
        Ok(msg) => {
            ctx.events.emit_story_updated(&id, "variant_switched");
            Json(msg).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

#[derive(Debug, Deserialize)]
struct RewindBody {
    message_id: String,
}

async fn handle_rewind_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<RewindBody>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match rewind_story_shared(&ctx.db, &ctx.orchestrator, &ctx.events, &id, &body.message_id) {
        Ok(result) => Json(result).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_undo_rewind(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match undo_rewind_shared(&ctx.db, &ctx.orchestrator, &ctx.events, &id) {
        Ok(story) => Json(story).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_continue_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<StartStoryLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match continue_story_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        req.target_character_id.as_deref(),
        req.use_simulation,
    ) {
        Ok(res) => Json(res).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_stop_story(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let stopped = ctx.orchestrator.request_stop_generation(&id);
    Json(json!({ "stopped": stopped })).into_response()
}

async fn handle_update_memory(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<MemoryUpdateInput>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let res: Result<StoryMemory, String> = ctx.db.update_memory(&id, input);
    match res {
        Ok(mem) => {
            ctx.events.emit_story_updated(&id, "memory_updated");
            Json(mem).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

async fn handle_regenerate_memory(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<RegenerateLanBody>>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let req = body.map(|b| b.0).unwrap_or_default();
    match regenerate_director_memory_shared(
        Arc::clone(&ctx.db),
        Arc::clone(&ctx.orchestrator),
        Arc::clone(&ctx.events),
        &id,
        req.use_simulation,
    )
    .await
    {
        Ok(mem) => Json(mem).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_list_lorebook(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    let res: Result<Vec<LorebookEntry>, String> = ctx.db.list_lorebook(&id);
    match res {
        Ok(list) => Json(list).into_response(),
        Err(e) => domain_error_response(e),
    }
}

async fn handle_create_lorebook(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<LorebookInput>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.create_lorebook_entry(&id, input) {
        Ok(entry) => {
            ctx.events.emit_story_updated(&id, "lorebook_updated");
            Json(entry).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

async fn handle_update_lorebook(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, entry_id)): Path<(String, String)>,
    Json(input): Json<LorebookInput>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.update_lorebook_entry(&id, &entry_id, input) {
        Ok(entry) => {
            ctx.events.emit_story_updated(&id, "lorebook_updated");
            Json(entry).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

async fn handle_delete_lorebook(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
    Path((id, entry_id)): Path<(String, String)>,
) -> Response {
    if let Err(resp) = require_auth(&ctx, addr, &headers) {
        return resp;
    }
    match ctx.db.delete_lorebook_entry(&id, &entry_id) {
        Ok(del) => {
            ctx.events.emit_story_updated(&id, "lorebook_updated");
            Json(del).into_response()
        }
        Err(e) => domain_error_response(e),
    }
}

fn hub_event_to_sse(ev: HubEvent, my_device_id: &str) -> Option<(Event, bool)> {
    match ev {
        HubEvent::ChatStream(chat) => {
            let data = serde_json::to_string(&chat).unwrap_or_else(|_| "{}".to_string());
            Some((Event::default().event("chat_stream").data(data), false))
        }
        HubEvent::StoryUpdated { story_id, reason } => {
            let data = json!({ "story_id": story_id, "reason": reason }).to_string();
            Some((Event::default().event("story_updated").data(data), false))
        }
        HubEvent::StoriesChanged { reason } => {
            let data = json!({ "reason": reason }).to_string();
            Some((Event::default().event("stories_changed").data(data), false))
        }
        HubEvent::AiStatus(info) => {
            let data = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
            Some((Event::default().event("ai_status").data(data), false))
        }
        HubEvent::SessionRevoked { device_id, reason } => {
            let applies = device_id.as_deref().map(|d| d == my_device_id).unwrap_or(true);
            if !applies {
                return None;
            }
            let data = json!({ "reason": reason }).to_string();
            Some((Event::default().event("session_revoked").data(data), true))
        }
        HubEvent::ServerPaused { reason } => {
            let data = json!({ "reason": reason }).to_string();
            Some((Event::default().event("server_paused").data(data), true))
        }
    }
}

async fn handle_sse_events(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(ctx): State<HttpContext>,
    headers: HeaderMap,
) -> Response {
    let session = match require_auth(&ctx, addr, &headers) {
        Ok(s) => s,
        Err(resp) => return resp,
    };

    let rx = ctx.events.subscribe();
    let device_id = session.device_id.clone();
    let auth = Arc::clone(&ctx.auth);

    let stream = stream::unfold(
        (rx, device_id, auth, false),
        |(mut rx, dev_id, auth, closed)| async move {
            if closed {
                return None;
            }
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        if matches!(ev, HubEvent::ChatStream(_)) {
                            if !auth.is_enabled() {
                                let paused = Event::default().event("server_paused").data(
                                    json!({ "reason": "Collegamento Smartphone messo in pausa sul PC." })
                                        .to_string(),
                                );
                                return Some((Ok::<Event, Infallible>(paused), (rx, dev_id, auth, true)));
                            }
                            if !auth.is_device_paired(&dev_id) {
                                let revoked = Event::default().event("session_revoked").data(
                                    json!({ "reason": "Dispositivo scollegato dal PC." }).to_string(),
                                );
                                return Some((Ok::<Event, Infallible>(revoked), (rx, dev_id, auth, true)));
                            }
                        }
                        if let Some((sse_ev, should_close)) = hub_event_to_sse(ev, &dev_id) {
                            return Some((
                                Ok::<Event, Infallible>(sse_ev),
                                (rx, dev_id, auth, should_close),
                            ));
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        if !auth.is_enabled() {
                            let paused = Event::default().event("server_paused").data(
                                json!({ "reason": "Collegamento Smartphone messo in pausa sul PC." })
                                    .to_string(),
                            );
                            return Some((Ok::<Event, Infallible>(paused), (rx, dev_id, auth, true)));
                        }
                        if !auth.is_device_paired(&dev_id) {
                            let revoked = Event::default().event("session_revoked").data(
                                json!({ "reason": "Dispositivo scollegato dal PC." }).to_string(),
                            );
                            return Some((Ok::<Event, Infallible>(revoked), (rx, dev_id, auth, true)));
                        }
                        let resync = Event::default()
                            .event("stories_changed")
                            .data(json!({ "reason": "resync" }).to_string());
                        return Some((Ok::<Event, Infallible>(resync), (rx, dev_id, auth, false)));
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                }
            }
        },
    );

    Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("ping"),
        )
        .into_response()
}

pub fn json_value_or_empty(v: Value) -> Value {
    v
}
