//! Collegamento cifrato col telefono.
//!
//! Il PC crea una volta sola una propria chiave; il telefono ne riceve l'impronta dal QR Code (o la
//! confronta a mano) e accetta soltanto quella. Chi ascolta il Wi-Fi vede solo dati cifrati e
//! nessun altro computer può fingersi questo PC.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::extract::{ConnectInfo, Request};
use axum::http::StatusCode;
use axum::middleware::{from_fn, Next};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Router};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use hyper_util::service::TowerToHyperService;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, watch, Semaphore};
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::{self, ServerConfig};
use tokio_rustls::TlsAcceptor;

use crate::db::DatabaseManager;
use crate::lan_auth::{is_private_lan_ip, normalize_ip};

pub(crate) const IDENTITY_PREF_KEY: &str = "lan_tls_identity";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Collegamenti contemporanei massimi: evita che un dispositivo in rete saturi il PC.
const MAX_CONNECTIONS: usize = 128;
/// Un solo dispositivo non può occupare tutti i posti: a un telefono ne bastano pochi.
const MAX_CONNECTIONS_PER_IP: usize = 16;
/// Chi si collega e resta muto viene chiuso, così libera il posto.
const REQUEST_HEAD_TIMEOUT: Duration = Duration::from_secs(30);
/// Le richieste del telefono sono piccole: chi tace a metà o manda troppo viene respinto.
const BODY_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BODY_BYTES: usize = 1024 * 1024;
/// Risposta in chiaro, senza dati, per le app precedenti alla cifratura.
const UPGRADE_BODY: &str = r#"{"error":"UPDATE_REQUIRED","message":"Il PC ora usa un collegamento cifrato: aggiorna l'app sul telefono e collegala di nuovo con il QR Code."}"#;

#[derive(Serialize, Deserialize)]
struct StoredIdentity {
    cert_hex: String,
    key_hex: String,
}

pub struct LanIdentity {
    cert: Vec<u8>,
    key: Vec<u8>,
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(raw: &str) -> Option<Vec<u8>> {
    if raw.len() % 2 != 0 || !raw.is_ascii() {
        return None;
    }
    (0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).ok())
        .collect()
}

impl LanIdentity {
    /// Carica la chiave di questo PC o la crea al primo utilizzo.
    pub fn load_or_create(db: &DatabaseManager) -> Result<Self, String> {
        let stored = db
            .get_json_preference(IDENTITY_PREF_KEY)?
            .and_then(|v| serde_json::from_value::<StoredIdentity>(v).ok())
            .and_then(|s| {
                Some(Self { cert: from_hex(&s.cert_hex)?, key: from_hex(&s.key_hex)? })
            })
            .filter(|id| id.server_config().is_ok());
        if let Some(identity) = stored {
            return Ok(identity);
        }
        let identity = Self::generate()?;
        let value = serde_json::to_value(StoredIdentity {
            cert_hex: to_hex(&identity.cert),
            key_hex: to_hex(&identity.key),
        })
        .map_err(|e| format!("Errore salvataggio chiave del collegamento: {e}"))?;
        db.set_json_preference(IDENTITY_PREF_KEY, &value)?;
        Ok(identity)
    }

    fn generate() -> Result<Self, String> {
        let fail = |e: rcgen::Error| format!("Impossibile creare la chiave del collegamento: {e}");
        let key = rcgen::KeyPair::generate().map_err(fail)?;
        let mut params =
            rcgen::CertificateParams::new(vec!["ai-chara-play.local".to_string()]).map_err(fail)?;
        params.distinguished_name = rcgen::DistinguishedName::new();
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "AI Chara-Play");
        params.not_before = rcgen::date_time_ymd(2025, 1, 1);
        params.not_after = rcgen::date_time_ymd(2055, 1, 1);
        let cert = params.self_signed(&key).map_err(fail)?;
        Ok(Self { cert: cert.der().to_vec(), key: key.serialize_der() })
    }

    /// Impronta SHA-256 del certificato, in 64 cifre esadecimali.
    pub fn fingerprint(&self) -> String {
        to_hex(&Sha256::digest(&self.cert))
    }

    fn server_config(&self) -> Result<ServerConfig, String> {
        // «ring» si compila senza strumenti aggiuntivi su Windows; X25519 e TLS 1.3 bastano per il Wi-Fi di casa.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| format!("Errore configurazione cifratura: {e}"))?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(self.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone())),
            )
            .map_err(|e| format!("Chiave del collegamento non valida: {e}"))
    }
}

/// Codice breve da confrontare a occhio quando ci si collega senza QR (80 bit dell'impronta).
pub fn security_code(fingerprint: &str) -> String {
    let short: Vec<char> = fingerprint.to_uppercase().chars().take(20).collect();
    short
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Posto occupato da un indirizzo; si libera da solo quando il collegamento finisce.
struct IpSlot {
    ip: IpAddr,
    open: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl IpSlot {
    fn take(open: &Arc<Mutex<HashMap<IpAddr, usize>>>, ip: IpAddr) -> Option<Self> {
        let mut map = open.lock().ok()?;
        let count = map.entry(ip).or_insert(0);
        if *count >= MAX_CONNECTIONS_PER_IP {
            return None;
        }
        *count += 1;
        Some(Self { ip, open: Arc::clone(open) })
    }
}

impl Drop for IpSlot {
    fn drop(&mut self) {
        if let Ok(mut map) = self.open.lock() {
            if let Some(count) = map.get_mut(&self.ip) {
                *count -= 1;
                if *count == 0 {
                    map.remove(&self.ip);
                }
            }
        }
    }
}

/// Serve le richieste cifrate finché non arriva lo spegnimento, poi chiude tutti i collegamenti.
pub async fn serve(
    listener: TcpListener,
    router: Router,
    identity: &LanIdentity,
    mut shutdown: oneshot::Receiver<()>,
) -> Result<(), String> {
    let mut config = identity.server_config()?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let router = router.layer(from_fn(read_body_in_time));
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let per_ip = Arc::new(Mutex::new(HashMap::new()));
    let (closing_tx, closing_rx) = watch::channel(false);

    loop {
        let (stream, addr) = tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => match accepted {
                Ok(pair) => pair,
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
        };
        let ip = normalize_ip(addr.ip());
        if !is_private_lan_ip(ip) {
            continue;
        }
        let Some(ip_slot) = IpSlot::take(&per_ip, ip) else {
            continue;
        };
        let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
            continue;
        };
        let (acceptor, router, mut closing) = (acceptor.clone(), router.clone(), closing_rx.clone());
        tokio::spawn(async move {
            let _slots = (slot, ip_slot);
            tokio::select! {
                _ = handle_connection(stream, addr, acceptor, router) => {}
                _ = closing.changed() => {}
            }
        });
    }
    let _ = closing_tx.send(true);
    Ok(())
}

async fn handle_connection(
    mut stream: TcpStream,
    addr: SocketAddr,
    acceptor: TlsAcceptor,
    router: Router,
) {
    let _ = stream.set_nodelay(true);
    let mut first = [0u8; 1];
    let peeked = tokio::time::timeout(HANDSHAKE_TIMEOUT, stream.peek(&mut first)).await;
    if !matches!(peeked, Ok(Ok(1))) {
        return;
    }
    // 0x16 = inizio di un collegamento cifrato; altrimenti è un'app vecchia che parla in chiaro.
    if first[0] != 0x16 {
        refuse_plaintext(&mut stream).await;
        return;
    }
    let Ok(Ok(tls)) = tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await else {
        return;
    };
    let service = TowerToHyperService::new(router.layer(Extension(ConnectInfo(addr))));
    let mut server = Builder::new(TokioExecutor::new()).http1_only();
    server.http1().timer(TokioTimer::new()).header_read_timeout(REQUEST_HEAD_TIMEOUT);
    let _ = server.serve_connection(TokioIo::new(tls), service).await;
}

async fn read_body_in_time(req: Request, next: Next) -> Response {
    let (parts, body) = req.into_parts();
    match tokio::time::timeout(BODY_TIMEOUT, to_bytes(body, MAX_BODY_BYTES)).await {
        Ok(Ok(bytes)) => next.run(Request::from_parts(parts, Body::from(bytes))).await,
        Ok(Err(_)) => StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(_) => StatusCode::REQUEST_TIMEOUT.into_response(),
    }
}

async fn refuse_plaintext(stream: &mut TcpStream) {
    let mut discard = [0u8; 4096];
    let _ = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut discard)).await;
    let reply = format!(
        "HTTP/1.1 426 Upgrade Required\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{UPGRADE_BODY}",
        UPGRADE_BODY.len()
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;

    #[test]
    fn identity_is_created_once_and_code_is_readable() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::configure_connection(&conn).unwrap();
        crate::db::init_schema_conn(&conn).unwrap();
        crate::db::seed_if_empty_conn(&mut conn).unwrap();
        let db = DatabaseManager::from_connection(conn);
        let first = LanIdentity::load_or_create(&db).unwrap().fingerprint();
        let second = LanIdentity::load_or_create(&db).unwrap().fingerprint();
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        assert_eq!(security_code(&first).len(), 24);
    }

    #[test]
    fn one_device_cannot_take_every_slot() {
        let open = Arc::new(Mutex::new(HashMap::new()));
        let (a, b): (IpAddr, IpAddr) = ("192.168.1.5".parse().unwrap(), "192.168.1.6".parse().unwrap());
        let held: Vec<_> = (0..MAX_CONNECTIONS_PER_IP).map(|_| IpSlot::take(&open, a).unwrap()).collect();
        assert!(IpSlot::take(&open, a).is_none());
        assert!(IpSlot::take(&open, b).is_some());
        drop(held);
        assert!(IpSlot::take(&open, a).is_some());
        assert!(open.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn encrypted_works_plaintext_is_refused_and_shutdown_closes() {
        let identity = LanIdentity::generate().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, rx) = oneshot::channel();
        let router = Router::new().route(
            "/chi",
            get(|ConnectInfo(a): ConnectInfo<SocketAddr>| async move { a.ip().to_string() }),
        );
        let cert = reqwest::Certificate::from_der(&identity.cert).unwrap();
        let server = tokio::spawn(async move { serve(listener, router, &identity, rx).await });

        // Il certificato di questo PC è l'unico accettato.
        let client = reqwest::Client::builder()
            .no_proxy()
            .tls_built_in_root_certs(false)
            .add_root_certificate(cert)
            .resolve("ai-chara-play.local", addr)
            .build()
            .unwrap();
        let url = format!("https://ai-chara-play.local:{}/chi", addr.port());
        assert_eq!(client.get(&url).send().await.unwrap().text().await.unwrap(), "127.0.0.1");
        let stranger = reqwest::Client::builder().no_proxy().build().unwrap();
        assert!(stranger.get(format!("https://{addr}/chi")).send().await.is_err());

        let plain = stranger.get(format!("http://{addr}/chi")).send().await.unwrap();
        assert_eq!(plain.status().as_u16(), 426);
        assert!(plain.text().await.unwrap().contains("UPDATE_REQUIRED"));

        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
        assert!(client.get(&url).send().await.is_err());
    }
}
