//! Diario tecnico dei motori AI: registra solo righe diagnostiche, mai il testo delle storie.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MAX_LOG_BYTES: u64 = 512 * 1024;
const RECENT_LINES: usize = 60;

/// Parole che identificano una riga utile a capire un guasto.
const DIAGNOSTIC: [&str; 14] = [
    "error", "failed", "failure", "unable", "cannot", "out of memory", "abort", "exception",
    "unsupported", "unknown model", "not found", "warning: no usable gpu", "invalid", "insufficient",
];
/// Righe che potrebbero contenere testo generato o richieste: sempre escluse.
const PRIVATE: [&str; 6] = ["prompt", "content", "message", "token", "text", "\"role\""];

#[derive(Default)]
pub struct EngineLog {
    recent: Mutex<VecDeque<String>>,
}

/// Tiene solo le righe diagnostiche che non possono contenere parti della storia.
fn safe_line(raw: &str) -> Option<String> {
    let low = raw.to_lowercase();
    // «context» contiene «text» ma è una parola tecnica innocua.
    let private = low.replace("context", "");
    // A parole intere: «terrore» contiene «error», ma è una parola da storia.
    let words = format!(" {} ", low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let diagnostic = |w: &&str| words.contains(&format!(" {} ", w.replace(": ", " ")));
    if !DIAGNOSTIC.iter().any(|w| diagnostic(&w)) || PRIVATE.iter().any(|w| private.contains(w)) {
        return None;
    }
    Some(raw.trim().chars().filter(|c| !c.is_control()).take(240).collect())
}

impl EngineLog {
    /// Legge l'uscita del motore in un filo separato e ne conserva le sole righe diagnostiche.
    pub fn follow(self: &Arc<Self>, role: &'static str, output: impl Read + Send + 'static, dir: PathBuf) {
        if let Ok(mut r) = self.recent.lock() {
            r.clear();
        }
        let log = Arc::clone(self);
        std::thread::spawn(move || {
            let path = dir.join(format!("motore-{role}.log"));
            let _ = fs::create_dir_all(&dir);
            if fs::metadata(&path).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) {
                let _ = fs::rename(&path, dir.join(format!("motore-{role}.precedente.log")));
            }
            let mut file = OpenOptions::new().create(true).append(true).open(&path).ok();
            let mut reader = BufReader::new(output);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                // `read_until` continua a svuotare l'uscita: il motore non resta mai bloccato.
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let Some(line) = safe_line(&String::from_utf8_lossy(&buf)) else {
                    continue;
                };
                if let Some(f) = file.as_mut() {
                    let _ = writeln!(f, "{} {line}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
                }
                if let Ok(mut r) = log.recent.lock() {
                    if r.len() >= RECENT_LINES {
                        r.pop_front();
                    }
                    r.push_back(line);
                }
            }
        });
    }

    /// Spiega in parole semplici perché il motore non è partito.
    pub fn explain(&self, role: &str) -> Option<String> {
        let recent = self.recent.lock().ok()?;
        let all = recent.iter().map(|l| l.to_lowercase()).collect::<Vec<_>>().join("\n");
        explain_text(&all, role)
    }
}

fn explain_text(all: &str, role: &str) -> Option<String> {
    let has = |words: &[&str]| words.iter().any(|w| all.contains(w));
    let text = if has(&["out of memory", "failed to allocate", "unable to allocate", "insufficient"]) {
        if role == "director" {
            "La memoria RAM libera non basta per questo modello: chiudi qualche programma o scegline uno più piccolo."
        } else {
            "La memoria della scheda video non basta per questo modello: chiudi giochi o programmi che la usano, oppure scegline uno più piccolo."
        }
    } else if has(&["unknown model architecture", "unsupported model"]) {
        "Il motore installato è troppo vecchio per questo modello: aggiornalo dalla pagina dei modelli."
    } else if has(&["failed to load model", "failed to open", "invalid magic", "tensor"]) {
        "Il file del modello è incompleto o danneggiato: eliminalo e scaricalo di nuovo."
    } else if has(&["bind", "address already in use"]) {
        "Un altro programma sta già usando la porta del motore: riavvia il PC e riprova."
    } else {
        return None;
    };
    Some(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_text_never_reaches_the_log() {
        assert!(safe_line("slot: prompt error: Elena entra nella stanza").is_none());
        assert!(safe_line("srv  update: message content failed").is_none());
        assert!(safe_line("Elena entra nella stanza").is_none());
        assert!(safe_line("Un errore, un brivido di terrore").is_none());
        assert!(safe_line("warning: no usable GPU found").is_some());
        assert!(safe_line("ggml_cuda: failed to allocate CUDA0 buffer").is_some());
    }

    #[test]
    fn failures_are_explained_in_plain_words() {
        assert!(explain_text("cuda out of memory", "actor").unwrap().contains("scheda video"));
        assert!(explain_text("unable to allocate buffer", "director").unwrap().contains("RAM"));
        assert!(explain_text("unknown model architecture: 'x'", "actor").unwrap().contains("vecchio"));
        assert!(explain_text("", "actor").is_none());
    }
}
