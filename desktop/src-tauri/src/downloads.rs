//! Scaricamento di file grandi che riprende da dove si era fermato e controlla l'integrità.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;

/// Silenzio massimo della rete prima di riprovare.
const STALL: Duration = Duration::from_secs(45);
/// Tentativi consecutivi senza alcun progresso prima di arrendersi.
const MAX_IDLE_ATTEMPTS: u32 = 6;

#[derive(Debug, PartialEq, Eq)]
pub enum Fetch {
    Done(u64),
    Cancelled,
}

fn part_len(part: &Path) -> u64 {
    fs::metadata(part).map(|m| m.len()).unwrap_or(0)
}

/// Totale dichiarato in `Content-Range: bytes 0-9/100` o `bytes */100`.
fn range_total(resp: &reqwest::Response) -> Option<u64> {
    resp.headers()
        .get(reqwest::header::CONTENT_RANGE)?
        .to_str()
        .ok()?
        .rsplit('/')
        .next()?
        .parse()
        .ok()
}

/// La ripresa vale solo se il server riparte davvero dal punto chiesto.
fn range_starts_at(resp: &reqwest::Response, start: u64) -> bool {
    resp.headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim().starts_with(&format!("bytes {start}-")))
}

/// Scarica `url` in `part`. Se la rete cade riprende dal punto raggiunto, anche dopo un riavvio.
/// `on_progress(scaricati, totale)` riceve `totale = 0` quando il server non lo dichiara.
pub async fn fetch_resumable(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<Fetch, String> {
    let mut idle_attempts = 0u32;
    loop {
        let start = part_len(part);
        let outcome = attempt(client, url, part, start, cancel, &mut on_progress).await;
        if cancel.load(Ordering::SeqCst) {
            return Ok(Fetch::Cancelled);
        }
        let err = match outcome {
            Ok(total) => return Ok(Fetch::Done(total)),
            Err(Stop::Fatal(message)) => return Err(message),
            Err(Stop::Retry(message)) => message,
        };
        idle_attempts = if part_len(part) > start { 1 } else { idle_attempts + 1 };
        if idle_attempts >= MAX_IDLE_ATTEMPTS {
            return Err(format!(
                "{err} Quello che è già arrivato resta da parte: quando riprovi, riprende da lì."
            ));
        }
        let pause = Duration::from_secs(1 << (idle_attempts - 1).min(4));
        let deadline = tokio::time::Instant::now() + pause;
        while tokio::time::Instant::now() < deadline {
            if cancel.load(Ordering::SeqCst) {
                return Ok(Fetch::Cancelled);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

enum Stop {
    Retry(String),
    Fatal(String),
}

async fn attempt(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    start: u64,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(u64, u64),
) -> Result<u64, Stop> {
    let network = |_| Stop::Retry("La connessione si è interrotta.".to_string());
    let mut req = client.get(url);
    if start > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={start}-"));
    }
    let resp = tokio::time::timeout(STALL, req.send())
        .await
        .map_err(|_| Stop::Retry("Il server non risponde.".to_string()))?
        .map_err(network)?;

    let status = resp.status().as_u16();
    let (resume, total) = match status {
        206 if !range_starts_at(&resp, start) => {
            let _ = fs::remove_file(part);
            return Err(Stop::Retry("Il server non ha ripreso dal punto giusto.".to_string()));
        }
        206 => (true, range_total(&resp).unwrap_or(0)),
        200 => (false, resp.content_length().unwrap_or(0)),
        // Il file era già completo, oppure sul server è cambiato: in quel caso si ricomincia.
        416 if range_total(&resp) == Some(start) => return Ok(start),
        416 => {
            let _ = fs::remove_file(part);
            return Err(Stop::Retry("Il file sul server è cambiato.".to_string()));
        }
        408 | 429 | 500..=599 => {
            return Err(Stop::Retry(format!("Il server è occupato (HTTP {status}).")))
        }
        _ => return Err(Stop::Fatal(format!("Il server ha risposto con HTTP {status}."))),
    };

    let disk = |e: std::io::Error| Stop::Fatal(format!("Impossibile scrivere sul disco: {e}"));
    let mut out = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resume)
        .truncate(!resume)
        .open(part)
        .await
        .map_err(disk)?;
    let mut done = if resume { start } else { 0 };
    let mut stream = resp.bytes_stream();
    let result = loop {
        if cancel.load(Ordering::SeqCst) {
            break Ok(());
        }
        match tokio::time::timeout(STALL, stream.next()).await {
            Err(_) => break Err(Stop::Retry("La rete è ferma da troppo tempo.".to_string())),
            Ok(None) => break Ok(()),
            Ok(Some(Err(e))) => break Err(network(e)),
            Ok(Some(Ok(chunk))) => {
                out.write_all(&chunk).await.map_err(disk)?;
                done += chunk.len() as u64;
                on_progress(done, total);
            }
        }
    };
    out.flush().await.map_err(disk)?;
    result?;
    if total > 0 && done < total && !cancel.load(Ordering::SeqCst) {
        return Err(Stop::Retry("Il file è arrivato incompleto.".to_string()));
    }
    Ok(done)
}

/// Confronta l'impronta SHA-256 del file con quella attesa; se non coincide lo elimina.
pub async fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let owned = path.to_path_buf();
    let actual = tokio::task::spawn_blocking(move || crate::updater::compute_sha256(&owned))
        .await
        .map_err(|e| format!("Controllo di integrità interrotto: {e}"))??;
    if actual.eq_ignore_ascii_case(expected) {
        return Ok(());
    }
    let _ = fs::remove_file(path);
    Err("Il file scaricato è danneggiato e l'ho eliminato. Avvia di nuovo lo scaricamento.".to_string())
}

/// Accetta solo un'impronta SHA-256 ben formata, con o senza prefisso e virgolette.
pub fn clean_sha256(raw: &str) -> Option<String> {
    let hex = raw.trim().trim_matches('"');
    let hex = hex.strip_prefix("sha256:").unwrap_or(hex);
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// Hugging Face dichiara l'impronta dei modelli nella prima risposta, prima del reindirizzamento.
/// `Ok(None)`: il server risponde ma non la dichiara. `Err`: il server non si raggiunge.
pub async fn huggingface_sha256(url: &str) -> Result<Option<String>, String> {
    let offline = "Hugging Face non risponde: controlla la connessione. Quello che è già arrivato resta da parte.";
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .timeout(Duration::from_secs(20))
        .user_agent("AI-Chara-Play-Runtime-Setup/2.0")
        .build()
        .map_err(|e| format!("Scaricamento non disponibile: {e}"))?;
    let resp = client.head(url).send().await.map_err(|_| offline.to_string())?;
    if resp.status().is_server_error() || matches!(resp.status().as_u16(), 408 | 429) {
        return Err(offline.to_string());
    }
    Ok(resp.headers().get("x-linked-etag").and_then(|v| v.to_str().ok()).and_then(clean_sha256))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;

    const BODY: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

    /// Server di prova: la prima volta cade a metà, poi rispetta la richiesta di ripresa.
    async fn flaky_server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let mut first = true;
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                let from: usize = req
                    .split("range: bytes=")
                    .nth(1)
                    .and_then(|r| r.split('-').next())
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let head = if from >= BODY.len() {
                    format!("HTTP/1.1 416 X\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", BODY.len())
                } else if from > 0 {
                    format!("HTTP/1.1 206 X\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", BODY.len() - 1, BODY.len(), BODY.len() - from)
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", BODY.len())
                };
                sock.write_all(head.as_bytes()).await.unwrap();
                if from < BODY.len() {
                    let end = if first { 10 } else { BODY.len() };
                    sock.write_all(&BODY[from..end]).await.unwrap();
                }
                first = false;
                let _ = sock.shutdown().await;
            }
        });
        format!("http://{addr}/f")
    }

    #[tokio::test]
    async fn resumes_after_a_drop_and_verifies_integrity() {
        let url = flaky_server().await;
        let part = std::env::temp_dir().join(format!("acp_dl_{}.part", std::process::id()));
        let _ = fs::remove_file(&part);
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let cancel = AtomicBool::new(false);
        let mut seen = 0;
        let out = fetch_resumable(&client, &url, &part, &cancel, |d, _| seen = d).await.unwrap();
        assert_eq!(out, Fetch::Done(BODY.len() as u64));
        assert_eq!((fs::read(&part).unwrap().as_slice(), seen), (BODY, BODY.len() as u64));
        // Un file già completo non viene riscaricato.
        let again = fetch_resumable(&client, &url, &part, &cancel, |_, _| panic!()).await.unwrap();
        assert_eq!(again, Fetch::Done(BODY.len() as u64));

        let good = crate::updater::compute_sha256(&part).unwrap();
        verify_sha256(&part, &good.to_uppercase()).await.unwrap();
        assert!(verify_sha256(&part, &"0".repeat(64)).await.is_err());
        assert!(!part.exists());
    }

    #[test]
    fn only_well_formed_digests_are_accepted() {
        let hex = "A".repeat(64);
        assert_eq!(clean_sha256(&format!("\"{hex}\"")), Some("a".repeat(64)));
        assert_eq!(clean_sha256(&format!("sha256:{hex}")), Some("a".repeat(64)));
        assert_eq!(clean_sha256("W/\"abc\""), None);
    }
}
