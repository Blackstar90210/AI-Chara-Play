use crate::db::{DatabaseManager, StoredLanPairedDevice};
use chrono::Utc;
use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex};
use subtle::ConstantTimeEq;

pub const DEFAULT_LAN_PORT: u16 = 8780;
pub const MIN_MANUAL_PORT: u16 = 1024;
/// `0` indica abbinamento persistente (senza scadenza automatica finché l'utente non scollega il dispositivo).
pub const SESSION_TTL_SECONDS: i64 = 0;
pub const MAX_PAIRED_DEVICES: usize = 32;
pub const MAX_BEARER_TOKEN_LEN: usize = 256;
pub const MAX_PIN_ATTEMPTS: u32 = 5;
/// Dopo tanti errori, da qualunque indirizzo, gli abbinamenti si fermano finché sul PC non si cambia PIN.
const MAX_PIN_FAILURES_TOTAL: u32 = 20;
pub const LOCKOUT_SECONDS: i64 = 60;
pub const MIN_ANDROID_SDK: u32 = 35;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LanInterfaceInfo {
    pub name: String,
    pub ip: String,
    pub kind: String,
    pub is_preferred: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairedDeviceView {
    pub id: String,
    pub device_name: String,
    pub client_ip: String,
    pub paired_at: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone)]
pub struct PairSuccess {
    pub session_token: String,
    pub device_id: String,
    pub expires_in_seconds: i64,
    pub evicted_device_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AuthorizedSession {
    pub device_id: String,
    pub device_name: String,
    pub client_ip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanAuthError {
    pub http_status: u16,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone)]
struct SessionRecord {
    device_id: String,
    device_name: String,
    client_ip: String,
    token_salt: [u8; 16],
    token_hash: [u8; 32],
    paired_at: String,
    last_seen_at: String,
    last_db_touch_epoch: i64,
}

#[derive(Debug, Clone, Default)]
struct AttemptRecord {
    failures: u32,
    locked_until_epoch: i64,
}

struct LanAuthInner {
    enabled: bool,
    pin_mode: String,
    pin_salt: [u8; 16],
    pin_hash: [u8; 32],
    pin_current: String,
    sessions: Vec<SessionRecord>,
    attempts: HashMap<String, AttemptRecord>,
    /// Errori totali su questo PIN, da qualunque indirizzo arrivino.
    pin_failures: u32,
    seq: u64,
}

fn pin_suspended() -> LanAuthError {
    LanAuthError {
        http_status: 429,
        code: "PIN_SUSPENDED",
        message: "Troppi PIN sbagliati. Sul PC apri Quinte, poi Telefono, e premi «Cambia PIN».".to_string(),
    }
}

pub struct LanAuthManager {
    db: Option<Arc<DatabaseManager>>,
    inner: Mutex<LanAuthInner>,
}

/// Converte un indirizzo IPv6 IPv4-mapped (`::ffff:a.b.c.d`) in IPv4 puro.
pub fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        other => other,
    }
}

pub fn is_loopback_ip(ip: IpAddr) -> bool {
    normalize_ip(ip).is_loopback()
}

/// Consente solo reti private domestiche RFC 1918, IPv6 ULA (`fc00::/7`) e loopback locale.
/// Rifiuta link-local APIPA/fe80, CGNAT 100.64/10 e qualsiasi IP pubblico Internet.
pub fn is_private_lan_ip(ip: IpAddr) -> bool {
    match normalize_ip(ip) {
        IpAddr::V4(v4) => {
            if v4.is_loopback() {
                return true;
            }
            if v4.is_link_local() || v4.is_unspecified() || v4.is_multicast() || v4.is_broadcast() {
                return false;
            }
            let o = v4.octets();
            o[0] == 10
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() {
                return true;
            }
            let octets = v6.octets();
            // IPv6 ULA: fc00::/7
            (octets[0] & 0xfe) == 0xfc
        }
    }
}

/// Verifica se un IPv4 privato è instradabile in LAN domestica (RFC 1918, escluso loopback e APIPA).
fn is_lan_advertisable_ipv4(v4: Ipv4Addr) -> bool {
    if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_multicast() {
        return false;
    }
    let o = v4.octets();
    o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168)
}

fn classify_interface_kind(name: &str, desc: &str) -> String {
    let hay = format!("{} {}", name.to_ascii_lowercase(), desc.to_ascii_lowercase());
    let virtual_markers = [
        "vethernet",
        "wsl",
        "hyper-v",
        "virtual",
        "vmware",
        "vbox",
        "virtualbox",
        "docker",
        "tailscale",
        "zerotier",
        "wireguard",
        "openvpn",
        "nordlynx",
        "tap-",
        "tun",
        "loopback",
        "vpn",
    ];
    if virtual_markers.iter().any(|m| hay.contains(m)) {
        return "virtual".to_string();
    }
    if hay.contains("wi-fi")
        || hay.contains("wifi")
        || hay.contains("wlan")
        || hay.contains("wireless")
        || hay.contains("802.11")
    {
        return "wifi".to_string();
    }
    if hay.contains("ethernet")
        || hay.contains("gigabit")
        || hay.contains("realtek")
        || hay.contains("intel")
        || hay.contains("lan")
    {
        return "ethernet".to_string();
    }
    "other".to_string()
}

fn interface_sort_key(info: &LanInterfaceInfo) -> (u8, u8, String) {
    let kind_rank = match info.kind.as_str() {
        "wifi" => 0,
        "ethernet" => 1,
        "other" => 2,
        _ => 3,
    };
    let subnet_rank = if info.ip.starts_with("192.168.") {
        0
    } else if info.ip.starts_with("10.") {
        1
    } else {
        2
    };
    (kind_rank, subnet_rank, info.ip.clone())
}

#[cfg(windows)]
fn query_windows_private_interfaces() -> Vec<LanInterfaceInfo> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    unsafe fn pwstr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 512 {
                break;
            }
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        String::from_utf16_lossy(slice).trim().to_string()
    }

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut buf_len: u32 = 16 * 1024;
    let mut buf = vec![0u8; buf_len as usize];

    let mut ret = unsafe {
        GetAdaptersAddresses(
            AF_INET as u32,
            flags,
            ptr::null(),
            buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
            &mut buf_len,
        )
    };
    if ret == ERROR_BUFFER_OVERFLOW && buf_len > 0 && buf_len <= 4 * 1024 * 1024 {
        buf.resize(buf_len as usize, 0);
        ret = unsafe {
            GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                ptr::null(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut buf_len,
            )
        };
    }
    if ret != 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    let mut guard = 0usize;

    while !cur.is_null() && guard < 256 {
        guard += 1;
        let adapter = unsafe { &*cur };
        // OperStatus == 1 -> IfOperStatusUp, IfType != 24 -> non loopback
        if adapter.OperStatus == 1 && adapter.IfType != 24 {
            let friendly = unsafe { pwstr_to_string(adapter.FriendlyName) };
            let desc = unsafe { pwstr_to_string(adapter.Description) };
            let kind = classify_interface_kind(&friendly, &desc);
            let mut unicast = adapter.FirstUnicastAddress;
            let mut uguard = 0usize;
            while !unicast.is_null() && uguard < 32 {
                uguard += 1;
                let ua = unsafe { &*unicast };
                let sa = ua.Address.lpSockaddr;
                if !sa.is_null() && ua.Address.iSockaddrLength >= std::mem::size_of::<SOCKADDR_IN>() as i32 {
                    let family = unsafe { (*sa).sa_family };
                    if family == AF_INET {
                        let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                        let raw = u32::from_be(unsafe { sin.sin_addr.S_un.S_addr });
                        let v4 = Ipv4Addr::from(raw);
                        if is_lan_advertisable_ipv4(v4) {
                            let label = if friendly.is_empty() {
                                if desc.is_empty() {
                                    "Rete locale".to_string()
                                } else {
                                    desc.clone()
                                }
                            } else {
                                friendly.clone()
                            };
                            out.push(LanInterfaceInfo {
                                name: label,
                                ip: v4.to_string(),
                                kind: kind.clone(),
                                is_preferred: false,
                            });
                        }
                    }
                }
                unicast = ua.Next;
            }
        }
        cur = adapter.Next;
    }

    out
}

#[cfg(not(windows))]
fn query_windows_private_interfaces() -> Vec<LanInterfaceInfo> {
    Vec::new()
}

/// Rileva le interfacce di rete private disponibili sul PC, privilegiando Wi-Fi ed Ethernet reali.
pub fn detect_private_interfaces() -> Vec<LanInterfaceInfo> {
    let mut found = query_windows_private_interfaces();

    // Fallback universale tramite socket UDP locale verso rete privata (non invia pacchetti reali).
    if found.is_empty() {
        for probe in ["192.168.1.254:80", "10.0.0.1:80", "172.16.0.1:80"] {
            if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
                if sock.connect(probe).is_ok() {
                    if let Ok(local_addr) = sock.local_addr() {
                        if let IpAddr::V4(v4) = local_addr.ip() {
                            if is_lan_advertisable_ipv4(v4) {
                                found.push(LanInterfaceInfo {
                                    name: "Rete locale principale".to_string(),
                                    ip: v4.to_string(),
                                    kind: "other".to_string(),
                                    is_preferred: false,
                                });
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    // Dedup per IP mantenendo il primo ordine
    let mut deduped: Vec<LanInterfaceInfo> = Vec::new();
    for item in found {
        if !deduped.iter().any(|d| d.ip == item.ip) {
            deduped.push(item);
        }
    }

    deduped.sort_by_key(interface_sort_key);
    if let Some(first) = deduped.first_mut() {
        first.is_preferred = true;
    }
    deduped
}

fn fill_random_bytes(buf: &mut [u8]) {
    if getrandom::getrandom(buf).is_err() {
        // Fallback di sicurezza estremo (solo se RNG OS non disponibile)
        let now = Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64;
        let mut state = now ^ 0x9E37_79B9_7F4A_7C15;
        for b in buf.iter_mut() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *b = (state & 0xff) as u8;
        }
    }
}

fn generate_random_6_digit_pin() -> String {
    // Rejection sampling per evitare modulo bias su 1_000_000.
    let limit = (u32::MAX / 1_000_000) * 1_000_000;
    loop {
        let mut bytes = [0u8; 4];
        fill_random_bytes(&mut bytes);
        let val = u32::from_le_bytes(bytes);
        if val < limit {
            return format!("{:06}", val % 1_000_000);
        }
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    hex
}

fn hex_to_fixed<const N: usize>(raw: &str) -> Option<[u8; N]> {
    let trimmed = raw.trim();
    if trimmed.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    let bytes = trimmed.as_bytes();
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    fill_random_bytes(&mut bytes);
    bytes_to_hex(&bytes)
}

fn hash_pin(salt: &[u8; 16], pin_digits: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(b":aicp_lan_pin:");
    hasher.update(pin_digits.as_bytes());
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn hash_session_token(salt: &[u8; 16], token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(b":aicp_lan_session_v2:");
    hasher.update(token.as_bytes());
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// `k` è l'impronta della chiave del PC: il telefono accetterà soltanto quella.
pub fn build_qr_payload(lan_ip: &str, port: u16, fingerprint: &str) -> String {
    format!("aicp://pair?host={lan_ip}&port={port}&v=3&k={fingerprint}")
}

/// Genera un QR Code SVG 100% offline con indirizzo LAN e impronta della chiave (mai il PIN).
pub fn build_qr_svg(payload: &str) -> Result<String, String> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::M)
        .map_err(|e| format!("Errore generazione QR Code: {e}"))?;
    Ok(code
        .render::<svg::Color<'_>>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#121114"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

pub fn format_pin_display(pin: &str) -> String {
    if pin.len() == 6 {
        format!("{}-{}", &pin[..3], &pin[3..])
    } else {
        pin.to_string()
    }
}

fn sanitize_device_name(raw: Option<&str>) -> String {
    let cleaned: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Smartphone Android".to_string()
    } else {
        trimmed.to_string()
    }
}

impl LanAuthManager {
    pub fn new() -> Self {
        Self::create_internal(None)
    }

    pub fn with_db(db: Arc<DatabaseManager>) -> Self {
        Self::create_internal(Some(db))
    }

    fn create_internal(db: Option<Arc<DatabaseManager>>) -> Self {
        let mut salt = [0u8; 16];
        fill_random_bytes(&mut salt);
        let pin = generate_random_6_digit_pin();
        let hash = hash_pin(&salt, &pin);

        let mut loaded_sessions = Vec::new();
        if let Some(ref db_mgr) = db {
            if let Ok(rows) = db_mgr.list_lan_paired_devices() {
                for row in rows.into_iter().take(MAX_PAIRED_DEVICES) {
                    if let (Some(ts), Some(th)) = (
                        hex_to_fixed::<16>(&row.token_salt_hex),
                        hex_to_fixed::<32>(&row.token_hash_hex),
                    ) {
                        loaded_sessions.push(SessionRecord {
                            device_id: row.device_id,
                            device_name: sanitize_device_name(Some(&row.device_name)),
                            client_ip: row.client_ip,
                            token_salt: ts,
                            token_hash: th,
                            paired_at: row.paired_at,
                            last_seen_at: row.last_seen_at,
                            last_db_touch_epoch: 0,
                        });
                    }
                }
            }
        }

        Self {
            db,
            inner: Mutex::new(LanAuthInner {
                enabled: false,
                pin_mode: "temporary".to_string(),
                pin_salt: salt,
                pin_hash: hash,
                pin_current: pin,
                sessions: loaded_sessions,
                attempts: HashMap::new(),
                pin_failures: 0,
                seq: 1,
            }),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.lock().map(|g| g.enabled).unwrap_or(false)
    }

    pub fn is_device_paired(&self, device_id: &str) -> bool {
        self.inner
            .lock()
            .map(|g| g.sessions.iter().any(|rec| rec.device_id == device_id))
            .unwrap_or(false)
    }

    /// Abilita o mette in pausa il collegamento Wi-Fi senza cancellare gli smartphone già abbinati.
    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.enabled = enabled;
        }
    }

    /// Rigenera il PIN (o imposta un PIN personalizzato) per nuovi abbinamenti mantenendo i dispositivi già salvati.
    pub fn regenerate_pin(&self, custom_pin: Option<&str>) -> Result<(), String> {
        let (pin, mode) = match custom_pin.map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() != 6 {
                    return Err("Il PIN personalizzato deve contenere esattamente 6 cifre.".to_string());
                }
                (digits, "custom".to_string())
            }
            None => (generate_random_6_digit_pin(), "temporary".to_string()),
        };

        let mut salt = [0u8; 16];
        fill_random_bytes(&mut salt);
        let hash = hash_pin(&salt, &pin);

        if let Ok(mut g) = self.inner.lock() {
            g.pin_salt = salt;
            g.pin_hash = hash;
            g.pin_current = pin;
            g.pin_mode = mode;
            g.attempts.clear();
            g.pin_failures = 0;
        }
        Ok(())
    }

    pub fn snapshot_for_desktop(&self) -> (String, String, Vec<PairedDeviceView>, usize) {
        let Ok(g) = self.inner.lock() else {
            return ("000-000".to_string(), "temporary".to_string(), Vec::new(), 0);
        };

        let mut devices: Vec<PairedDeviceView> = g
            .sessions
            .iter()
            .map(|rec| PairedDeviceView {
                id: rec.device_id.clone(),
                device_name: rec.device_name.clone(),
                client_ip: rec.client_ip.clone(),
                paired_at: rec.paired_at.clone(),
                last_seen_at: rec.last_seen_at.clone(),
            })
            .collect();
        devices.sort_by(|a, b| a.paired_at.cmp(&b.paired_at));
        let count = devices.len();
        (
            format_pin_display(&g.pin_current),
            g.pin_mode.clone(),
            devices,
            count,
        )
    }

    pub fn pin_locked(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.pin_failures >= MAX_PIN_FAILURES_TOTAL)
            .unwrap_or(false)
    }

    pub fn pin_mode(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.pin_mode.clone())
            .unwrap_or_else(|_| "temporary".to_string())
    }

    pub fn verify_pin_and_pair(
        &self,
        client_ip: IpAddr,
        pin_input: &str,
        device_name: Option<&str>,
        android_sdk: Option<u32>,
    ) -> Result<PairSuccess, LanAuthError> {
        let normalized_ip = normalize_ip(client_ip);
        if !is_private_lan_ip(normalized_ip) {
            return Err(LanAuthError {
                http_status: 403,
                code: "LAN_FORBIDDEN_ORIGIN",
                message: "Connessione rifiutata: consentita solo dalla rete Wi-Fi privata locale."
                    .to_string(),
            });
        }

        if let Some(sdk) = android_sdk {
            if sdk < MIN_ANDROID_SDK {
                return Err(LanAuthError {
                    http_status: 400,
                    code: "UNSUPPORTED_ANDROID_VERSION",
                    message: format!(
                        "Questa versione di AI Chara-Play Companion richiede Android 15 (API {MIN_ANDROID_SDK}) o superiore."
                    ),
                });
            }
        }

        let now_epoch = Utc::now().timestamp();
        let now_iso = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let ip_key = normalized_ip.to_string();

        let mut g = self.inner.lock().map_err(|_| LanAuthError {
            http_status: 500,
            code: "INTERNAL_ERROR",
            message: "Errore interno di autenticazione.".to_string(),
        })?;

        if !g.enabled {
            return Err(LanAuthError {
                http_status: 403,
                code: "LAN_DISABLED",
                message: "Il collegamento Smartphone sulla rete Wi-Fi locale è attualmente spento."
                    .to_string(),
            });
        }

        if g.pin_failures >= MAX_PIN_FAILURES_TOTAL {
            return Err(pin_suspended());
        }

        if let Some(att) = g.attempts.get(&ip_key) {
            if att.locked_until_epoch > now_epoch {
                let wait = (att.locked_until_epoch - now_epoch).max(1);
                return Err(LanAuthError {
                    http_status: 429,
                    code: "PIN_RATE_LIMITED",
                    message: format!(
                        "Troppi tentativi PIN errati. Riprova tra {wait} secondi."
                    ),
                });
            }
        }

        let digits: String = if pin_input.len() <= 64 {
            pin_input.chars().filter(|c| c.is_ascii_digit()).collect()
        } else {
            String::new()
        };
        let candidate_hash = hash_pin(&g.pin_salt, &digits);
        let matches = digits.len() == 6 && bool::from(candidate_hash.ct_eq(&g.pin_hash));

        if !matches {
            g.pin_failures += 1;
            if g.pin_failures >= MAX_PIN_FAILURES_TOTAL {
                return Err(pin_suspended());
            }
            let rec = g.attempts.entry(ip_key).or_default();
            rec.failures += 1;
            if rec.failures >= MAX_PIN_ATTEMPTS {
                rec.failures = 0;
                rec.locked_until_epoch = now_epoch + LOCKOUT_SECONDS;
                return Err(LanAuthError {
                    http_status: 429,
                    code: "PIN_RATE_LIMITED",
                    message: format!(
                        "Troppi tentativi PIN errati. Accesso bloccato per {LOCKOUT_SECONDS} secondi."
                    ),
                });
            }
            let remaining = MAX_PIN_ATTEMPTS - rec.failures;
            return Err(LanAuthError {
                http_status: 401,
                code: "PIN_REQUIRED",
                message: format!("PIN non valido. Tentativi rimasti: {remaining}."),
            });
        }

        g.attempts.remove(&ip_key);
        g.pin_failures = 0;
        let seq = g.seq;
        g.seq += 1;
        let device_id = format!("dev_{}_{}", Utc::now().timestamp_millis(), seq);
        let token = generate_session_token();
        let mut token_salt = [0u8; 16];
        fill_random_bytes(&mut token_salt);
        let token_hash = hash_session_token(&token_salt, &token);
        let clean_name = sanitize_device_name(device_name);

        let stored = StoredLanPairedDevice {
            device_id: device_id.clone(),
            device_name: clean_name.clone(),
            client_ip: ip_key.clone(),
            token_salt_hex: bytes_to_hex(&token_salt),
            token_hash_hex: bytes_to_hex(&token_hash),
            paired_at: now_iso.clone(),
            last_seen_at: now_iso.clone(),
        };

        if let Some(ref db_mgr) = self.db {
            db_mgr.upsert_lan_paired_device(&stored).map_err(|_| LanAuthError {
                http_status: 500,
                code: "INTERNAL_ERROR",
                message: "Impossibile salvare il dispositivo abbinato nel database locale."
                    .to_string(),
            })?;
        }

        let mut evicted_device_ids = Vec::new();
        while g.sessions.len() >= MAX_PAIRED_DEVICES {
            if let Some((oldest_idx, _)) = g
                .sessions
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.last_seen_at
                        .cmp(&b.last_seen_at)
                        .then_with(|| a.paired_at.cmp(&b.paired_at))
                })
            {
                let evicted = g.sessions.remove(oldest_idx);
                if let Some(ref db_mgr) = self.db {
                    let _ = db_mgr.delete_lan_paired_device(&evicted.device_id);
                }
                evicted_device_ids.push(evicted.device_id);
            } else {
                break;
            }
        }

        g.sessions.push(SessionRecord {
            device_id: device_id.clone(),
            device_name: clean_name,
            client_ip: ip_key,
            token_salt,
            token_hash,
            paired_at: now_iso.clone(),
            last_seen_at: now_iso,
            last_db_touch_epoch: now_epoch,
        });

        Ok(PairSuccess {
            session_token: token,
            device_id,
            expires_in_seconds: SESSION_TTL_SECONDS,
            evicted_device_ids,
        })
    }

    pub fn authorize_bearer(
        &self,
        client_ip: IpAddr,
        bearer_token: Option<&str>,
    ) -> Result<AuthorizedSession, LanAuthError> {
        let normalized_ip = normalize_ip(client_ip);
        if !is_private_lan_ip(normalized_ip) {
            return Err(LanAuthError {
                http_status: 403,
                code: "LAN_FORBIDDEN_ORIGIN",
                message: "Connessione rifiutata: solo rete Wi-Fi privata locale.".to_string(),
            });
        }

        let now_epoch = Utc::now().timestamp();
        let now_iso = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let ip_str = normalized_ip.to_string();

        let (auth_res, db_touch) = {
            let mut g = self.inner.lock().map_err(|_| LanAuthError {
                http_status: 500,
                code: "INTERNAL_ERROR",
                message: "Errore interno di sessione.".to_string(),
            })?;

            if !g.enabled {
                return Err(LanAuthError {
                    http_status: 403,
                    code: "LAN_DISABLED",
                    message: "Il collegamento Smartphone è momentaneamente spento sul PC."
                        .to_string(),
                });
            }

            let token = bearer_token
                .map(str::trim)
                .filter(|t| !t.is_empty() && t.len() <= MAX_BEARER_TOKEN_LEN)
                .ok_or_else(|| LanAuthError {
                    http_status: 401,
                    code: "PIN_REQUIRED",
                    message: "Sessione mancante o non valida. Ripeti l'abbinamento con il PIN."
                        .to_string(),
                })?;

            let mut matched_idx: Option<usize> = None;
            for (idx, rec) in g.sessions.iter().enumerate() {
                let candidate = hash_session_token(&rec.token_salt, token);
                if bool::from(candidate.ct_eq(&rec.token_hash)) {
                    matched_idx = Some(idx);
                }
            }

            let idx = matched_idx.ok_or_else(|| LanAuthError {
                http_status: 401,
                code: "PIN_REQUIRED",
                message: "Dispositivo non riconosciuto o scollegato dal PC. Ripeti l'abbinamento con il PIN."
                    .to_string(),
            })?;

            let rec = &mut g.sessions[idx];
            let ip_changed = rec.client_ip != ip_str;
            rec.last_seen_at = now_iso.clone();
            if ip_changed {
                rec.client_ip = ip_str.clone();
            }
            let should_touch_db = ip_changed || (now_epoch - rec.last_db_touch_epoch >= 60);
            if should_touch_db {
                rec.last_db_touch_epoch = now_epoch;
            }

            (
                AuthorizedSession {
                    device_id: rec.device_id.clone(),
                    device_name: rec.device_name.clone(),
                    client_ip: rec.client_ip.clone(),
                },
                if should_touch_db {
                    Some((rec.device_id.clone(), rec.client_ip.clone(), now_iso))
                } else {
                    None
                },
            )
        };

        if let (Some(ref db_mgr), Some((dev_id, ip, seen))) = (&self.db, db_touch) {
            let _ = db_mgr.touch_lan_paired_device(&dev_id, &ip, &seen);
        }

        Ok(auth_res)
    }

    pub fn revoke_token(&self, token: &str) -> Option<String> {
        let trimmed = token.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_BEARER_TOKEN_LEN {
            return None;
        }
        let removed_id = {
            let Ok(mut g) = self.inner.lock() else {
                return None;
            };
            let mut matched_idx: Option<usize> = None;
            for (idx, rec) in g.sessions.iter().enumerate() {
                let candidate = hash_session_token(&rec.token_salt, trimmed);
                if bool::from(candidate.ct_eq(&rec.token_hash)) {
                    matched_idx = Some(idx);
                }
            }
            matched_idx.map(|idx| g.sessions.remove(idx).device_id)
        };

        if let (Some(ref db_mgr), Some(ref dev_id)) = (&self.db, &removed_id) {
            let _ = db_mgr.delete_lan_paired_device(dev_id);
        }
        removed_id
    }

    pub fn disconnect_device(&self, device_id: &str) -> bool {
        let removed = {
            let Ok(mut g) = self.inner.lock() else {
                return false;
            };
            let before = g.sessions.len();
            g.sessions.retain(|rec| rec.device_id != device_id);
            g.sessions.len() < before
        };
        if let Some(ref db_mgr) = self.db {
            let _ = db_mgr.delete_lan_paired_device(device_id);
        }
        removed
    }

    pub fn disconnect_all(&self) -> usize {
        let count = {
            let Ok(mut g) = self.inner.lock() else {
                return 0;
            };
            let n = g.sessions.len();
            g.sessions.clear();
            n
        };
        if let Some(ref db_mgr) = self.db {
            let _ = db_mgr.delete_all_lan_paired_devices();
        }
        count
    }

    #[cfg(test)]
    pub fn current_pin_raw_for_test(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.pin_current.clone())
            .unwrap_or_default()
    }
}

impl Default for LanAuthManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_public_and_link_local_ips_and_accepts_private_ranges() {
        assert!(is_private_lan_ip("192.168.1.42".parse().unwrap()));
        assert!(is_private_lan_ip("10.0.2.2".parse().unwrap()));
        assert!(is_private_lan_ip("172.16.5.10".parse().unwrap()));
        assert!(is_private_lan_ip("172.31.255.254".parse().unwrap()));
        assert!(is_private_lan_ip("127.0.0.1".parse().unwrap()));
        assert!(is_private_lan_ip("fd12:3456:789a::1".parse().unwrap()));
        assert!(is_private_lan_ip("::ffff:192.168.1.25".parse().unwrap()));

        assert!(!is_private_lan_ip("8.8.8.8".parse().unwrap()));
        assert!(!is_private_lan_ip("1.1.1.1".parse().unwrap()));
        assert!(!is_private_lan_ip("172.32.0.1".parse().unwrap()));
        assert!(!is_private_lan_ip("169.254.10.20".parse().unwrap()));
        assert!(!is_private_lan_ip("2001:4860:4860::8888".parse().unwrap()));
        assert!(!is_private_lan_ip("fe80::1".parse().unwrap()));
    }

    #[test]
    fn qr_svg_contains_only_pair_uri_and_never_pin() {
        let mgr = LanAuthManager::new();
        mgr.regenerate_pin(Some("741963")).unwrap();
        let svg = build_qr_svg(&build_qr_payload("192.168.1.50", 8780, "abc123")).expect("qr svg");
        assert!(svg.contains("<svg"));
        assert!(!svg.contains("741963"));
        assert_eq!(
            build_qr_payload("192.168.1.50", 8780, "abc123"),
            "aicp://pair?host=192.168.1.50&port=8780&v=3&k=abc123"
        );
    }

    #[test]
    fn pairing_enforces_pin_rate_limit_and_bearer_even_on_loopback() {
        let mgr = LanAuthManager::new();
        let local_ip: IpAddr = "127.0.0.1".parse().unwrap();
        let lan_ip: IpAddr = "192.168.1.120".parse().unwrap();
        let pub_ip: IpAddr = "8.8.8.8".parse().unwrap();

        // Disabled initially
        assert_eq!(
            mgr.verify_pin_and_pair(lan_ip, "123456", None, Some(35))
                .unwrap_err()
                .code,
            "LAN_DISABLED"
        );

        mgr.set_enabled(true);
        let pin = mgr.current_pin_raw_for_test();
        assert_eq!(pin.len(), 6);

        // Public IP always rejected
        assert_eq!(
            mgr.verify_pin_and_pair(pub_ip, &pin, None, Some(35))
                .unwrap_err()
                .code,
            "LAN_FORBIDDEN_ORIGIN"
        );

        // Android < 15 rejected
        assert_eq!(
            mgr.verify_pin_and_pair(lan_ip, &pin, Some("Old Phone"), Some(34))
                .unwrap_err()
                .code,
            "UNSUPPORTED_ANDROID_VERSION"
        );

        // Loopback MUST also present a valid bearer token (no loopback bypass!)
        assert_eq!(
            mgr.authorize_bearer(local_ip, None).unwrap_err().code,
            "PIN_REQUIRED"
        );

        // 5 wrong attempts trigger 60s lockout
        for i in 0..4 {
            let err = mgr
                .verify_pin_and_pair(lan_ip, "000000", None, Some(35))
                .unwrap_err();
            assert_eq!(err.code, "PIN_REQUIRED", "attempt {i}");
        }
        let lock_err = mgr
            .verify_pin_and_pair(lan_ip, "000000", None, Some(35))
            .unwrap_err();
        assert_eq!(lock_err.code, "PIN_RATE_LIMITED");
        assert_eq!(lock_err.http_status, 429);

        // Even correct PIN from same IP is blocked while locked
        assert_eq!(
            mgr.verify_pin_and_pair(lan_ip, &pin, None, Some(35))
                .unwrap_err()
                .code,
            "PIN_RATE_LIMITED"
        );

        // Emulator bridge (127.0.0.1) succeeds with valid PIN and Android 15+
        let paired = mgr
            .verify_pin_and_pair(local_ip, &pin, Some("Pixel 8 Emulator"), Some(35))
            .expect("pair success");
        let auth = mgr
            .authorize_bearer(local_ip, Some(&paired.session_token))
            .expect("bearer accepted");
        assert_eq!(auth.device_name, "Pixel 8 Emulator");

        // Chi cambia indirizzo a ogni prova si ferma a 20 errori in tutto, anche con il PIN giusto
        for i in 0..20u8 {
            assert!(!mgr.pin_locked());
            let ip = IpAddr::from([192, 168, 7, 10 + i]);
            assert!(mgr.verify_pin_and_pair(ip, "000000", None, Some(35)).is_err());
        }
        assert!(mgr.pin_locked());
        let other: IpAddr = IpAddr::from([192, 168, 8, 1]);
        assert_eq!(mgr.verify_pin_and_pair(other, &pin, None, Some(35)).unwrap_err().code, "PIN_SUSPENDED");
        assert!(mgr.authorize_bearer(local_ip, Some(&paired.session_token)).is_ok());
        mgr.regenerate_pin(Some("123456")).unwrap();
        assert!(mgr.verify_pin_and_pair(other, "123456", None, Some(35)).is_ok());

        // Disconnect device revokes session immediately
        assert!(mgr.disconnect_device(&paired.device_id));
        assert_eq!(
            mgr.authorize_bearer(local_ip, Some(&paired.session_token))
                .unwrap_err()
                .code,
            "PIN_REQUIRED"
        );
    }

    #[test]
    fn persistent_pairing_survives_restart_toggle_and_pin_regeneration_without_plaintext_token_in_db() {
        use crate::portable::PortablePaths;
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "ai_chara_play_lan_persist_{}_{}",
            std::process::id(),
            nanos
        ));
        let paths = PortablePaths::from_root(root.clone());
        paths.ensure_directories().expect("dirs");
        let (db_raw, _) = DatabaseManager::open_and_migrate(&paths).expect("open db");
        let db = Arc::new(db_raw);

        let lan_ip_1: IpAddr = "192.168.1.55".parse().unwrap();
        let lan_ip_2: IpAddr = "192.168.1.88".parse().unwrap();

        let mgr1 = LanAuthManager::with_db(Arc::clone(&db));
        mgr1.set_enabled(true);
        let pin = mgr1.current_pin_raw_for_test();
        let paired = mgr1
            .verify_pin_and_pair(lan_ip_1, &pin, Some("Pixel 9 Pro"), Some(35))
            .expect("pair ok");
        assert_eq!(paired.expires_in_seconds, 0);

        // Il token in chiaro NON deve mai essere salvato in SQLite
        let rows = db.list_lan_paired_devices().expect("list persisted");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].device_id, paired.device_id);
        assert_ne!(rows[0].token_hash_hex, paired.session_token);
        assert!(!rows[0].token_hash_hex.contains(&paired.session_token));
        assert!(!rows[0].token_salt_hex.contains(&paired.session_token));

        // Spegnere e riaccendere il collegamento NON cancella i dispositivi salvati
        mgr1.set_enabled(false);
        assert_eq!(
            mgr1.authorize_bearer(lan_ip_1, Some(&paired.session_token))
                .unwrap_err()
                .code,
            "LAN_DISABLED"
        );
        mgr1.set_enabled(true);
        mgr1.authorize_bearer(lan_ip_1, Some(&paired.session_token))
            .expect("still valid after toggle");

        // Rigenerare il PIN mantiene collegati i dispositivi già abbinati
        mgr1.regenerate_pin(Some("654321")).expect("regen pin");
        mgr1.authorize_bearer(lan_ip_1, Some(&paired.session_token))
            .expect("still valid after pin regeneration");

        // Simula chiusura e riavvio completo del programma PC
        drop(mgr1);
        let mgr2 = LanAuthManager::with_db(Arc::clone(&db));
        let (_, _, devices_before_enable, count_before_enable) = mgr2.snapshot_for_desktop();
        assert_eq!(count_before_enable, 1);
        assert_eq!(devices_before_enable[0].device_name, "Pixel 9 Pro");

        mgr2.set_enabled(true);
        // Anche se il router assegna un nuovo IP locale allo smartphone, il token resta valido e aggiorna l'IP
        let auth = mgr2
            .authorize_bearer(lan_ip_2, Some(&paired.session_token))
            .expect("token valid after PC restart");
        assert_eq!(auth.device_id, paired.device_id);
        assert_eq!(auth.client_ip, "192.168.1.88");

        let rows_after_ip = db.list_lan_paired_devices().expect("list after ip update");
        assert_eq!(rows_after_ip[0].client_ip, "192.168.1.88");

        // Disconnessione esplicita rimuove sia dalla RAM sia da SQLite
        assert!(mgr2.disconnect_device(&paired.device_id));
        assert_eq!(
            mgr2.authorize_bearer(lan_ip_2, Some(&paired.session_token))
                .unwrap_err()
                .code,
            "PIN_REQUIRED"
        );
        assert!(db.list_lan_paired_devices().expect("list empty").is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
