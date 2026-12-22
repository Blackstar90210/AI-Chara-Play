//! Copie di sicurezza automatiche delle storie, con ripristino.
//!
//! Le copie restano in `data/backups/` accanto al programma: nessun dato esce dal PC.
//! Una copia al giorno, più una prima di ogni aggiornamento e prima di ogni ripristino.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local, NaiveDateTime, TimeZone};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::db::DatabaseManager;
use crate::lan_server::LAN_CONFIG_PREF_KEY;
use crate::lan_tls::IDENTITY_PREF_KEY;

const PREFIX: &str = "storie_";
const STAMP: &str = "%Y%m%d-%H%M%S";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupReason {
    Giornaliera,
    Manuale,
    Aggiornamento,
    Ripristino,
}

impl BackupReason {
    fn slug(self) -> &'static str {
        match self {
            Self::Giornaliera => "giornaliera",
            Self::Manuale => "manuale",
            Self::Aggiornamento => "aggiornamento",
            Self::Ripristino => "ripristino",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        [Self::Giornaliera, Self::Manuale, Self::Aggiornamento, Self::Ripristino]
            .into_iter()
            .find(|r| r.slug() == raw)
    }

    /// Quante copie di questo tipo conservare (le giornaliere seguono una regola a parte).
    fn keep(self) -> usize {
        match self {
            Self::Giornaliera => 7,
            Self::Manuale => 20,
            Self::Aggiornamento | Self::Ripristino => 5,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    pub file_name: String,
    /// Data e ora locali in formato ISO.
    pub created_at: String,
    pub reason: BackupReason,
    pub size_bytes: u64,
    pub story_count: Option<i64>,
    pub message_count: Option<i64>,
}

struct Found {
    path: PathBuf,
    name: String,
    when: DateTime<Local>,
    reason: BackupReason,
}

fn parse_name(name: &str) -> Option<(DateTime<Local>, BackupReason)> {
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".db")?;
    let (stamp, reason) = rest.split_once('_')?;
    let reason = BackupReason::parse(reason.split('_').next()?)?;
    let naive = NaiveDateTime::parse_from_str(stamp, STAMP).ok()?;
    Some((Local.from_local_datetime(&naive).earliest()?, reason))
}

/// Solo le copie create da questo modulo, dalla più recente.
fn scan(dir: &Path) -> Vec<Found> {
    let mut found: Vec<Found> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (when, reason) = parse_name(&name)?;
            Some(Found { path: entry.path(), name, when, reason })
        })
        .collect();
    found.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.name.cmp(&a.name)));
    found
}

fn open_read_only(path: &Path) -> Result<Connection, String> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Impossibile aprire la copia: {e}"))
}

/// Controlla che una copia sia leggibile e completa.
fn verify(path: &Path) -> Result<(), String> {
    let conn = open_read_only(path)?;
    let check: String = conn
        .query_row("PRAGMA quick_check(1);", [], |r| r.get(0))
        .map_err(|e| format!("La copia non è leggibile: {e}"))?;
    if check != "ok" {
        return Err("La copia è danneggiata.".to_string());
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version;", [], |r| r.get(0))
        .map_err(|e| format!("La copia non è leggibile: {e}"))?;
    if version < 2 {
        return Err("La copia appartiene a una versione troppo vecchia.".to_string());
    }
    Ok(())
}

fn describe(found: &Found) -> BackupInfo {
    let count = |table: &str| {
        open_read_only(&found.path).ok().and_then(|c| {
            c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).ok()
        })
    };
    BackupInfo {
        file_name: found.name.clone(),
        created_at: found.when.to_rfc3339(),
        reason: found.reason,
        size_bytes: fs::metadata(&found.path).map(|m| m.len()).unwrap_or(0),
        story_count: count("stories"),
        message_count: count("messages"),
    }
}

pub fn list_backups(dir: &Path) -> Vec<BackupInfo> {
    scan(dir).iter().map(describe).collect()
}

pub fn create_backup(
    db: &DatabaseManager,
    dir: &Path,
    reason: BackupReason,
) -> Result<BackupInfo, String> {
    db.with_conn(|conn| create_backup_from(conn, dir, reason))
}

/// Come `create_backup`, ma da un archivio appena aperto e non ancora aggiornato.
pub fn create_backup_from(conn: &Connection, dir: &Path, reason: BackupReason) -> Result<BackupInfo, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Impossibile creare la cartella delle copie: {e}"))?;
    let stamp = Local::now().format(STAMP).to_string();
    let mut dest = dir.join(format!("{PREFIX}{stamp}_{}.db", reason.slug()));
    let mut n = 1;
    while dest.exists() {
        dest = dir.join(format!("{PREFIX}{stamp}_{}_{n}.db", reason.slug()));
        n += 1;
    }
    // Una copia interrotta a metà non serve più e può contenere ancora i dati del collegamento.
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(PREFIX) && name.contains(".incompleta") {
            let _ = fs::remove_file(entry.path());
        }
    }
    // Scrive su un nome provvisorio: una copia interrotta non può sembrare valida.
    let temp = dest.with_extension("incompleta");
    let _ = fs::remove_file(&temp);
    let result = conn
        .execute("VACUUM INTO ?1", [temp.to_string_lossy()])
        .map_err(|e| format!("Impossibile creare la copia di sicurezza: {e}"))
        .and_then(|_| remove_phone_secrets(&temp))
        .and_then(|_| verify(&temp))
        .and_then(|_| {
            fs::rename(&temp, &dest).map_err(|e| format!("Impossibile completare la copia: {e}"))
        });
    if let Err(err) = result {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    prune(dir);
    let name = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
    let (when, reason) = parse_name(&name).ok_or_else(|| "Nome copia non valido.".to_string())?;
    Ok(describe(&Found { path: dest, name, when, reason }))
}

/// La chiave del collegamento e i telefoni abbinati appartengono a questo PC, non alle storie:
/// una copia prestata o ripristinata non deve aprire la porta a nessuno.
fn remove_phone_secrets(copy: &Path) -> Result<(), String> {
    let clean = || -> rusqlite::Result<()> {
        let conn = Connection::open(copy)?;
        conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA secure_delete = ON;")?;
        // Gli archivi più vecchi non hanno ancora l'elenco dei telefoni.
        let phones: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'lan_paired_devices'",
            [],
            |r| r.get(0),
        )?;
        if phones > 0 {
            conn.execute("DELETE FROM lan_paired_devices", [])?;
        }
        conn.execute("DELETE FROM preferences WHERE key = ?1", [IDENTITY_PREF_KEY])?;
        Ok(())
    };
    clean().map_err(|e| format!("Impossibile completare la copia: {e}"))
}

/// Porta nella copia da ripristinare il collegamento di adesso: chi è collegato resta collegato,
/// chi è stato scollegato non rientra, porta e accensione non cambiano.
fn keep_current_phone_link(db: &DatabaseManager, staged: &Path) -> Result<(), String> {
    let phones = db.list_lan_paired_devices()?;
    remove_phone_secrets(staged)?;
    let conn = Connection::open(staged).map_err(|e| format!("Impossibile preparare il ripristino: {e}"))?;
    crate::db::init_schema_conn(&conn)?;
    let fail = |e: rusqlite::Error| format!("Impossibile preparare il ripristino: {e}");
    for key in [IDENTITY_PREF_KEY, LAN_CONFIG_PREF_KEY] {
        if let Some(value) = db.get_json_preference(key)? {
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?1, ?2)",
                [key, value.to_string().as_str()],
            )
            .map_err(fail)?;
        }
    }
    phones.iter().try_for_each(|p| crate::db::upsert_lan_paired_device_conn(&conn, p))
}

/// Tiene le ultime 7 copie giornaliere, poi una a settimana per altre 8 settimane.
fn prune(dir: &Path) {
    let all = scan(dir);
    for reason in [
        BackupReason::Giornaliera,
        BackupReason::Manuale,
        BackupReason::Aggiornamento,
        BackupReason::Ripristino,
    ] {
        let mut weeks: HashSet<(i32, u32)> = HashSet::new();
        for old in all.iter().filter(|f| f.reason == reason).skip(reason.keep()) {
            let week = old.when.iso_week();
            let keep_weekly = reason == BackupReason::Giornaliera
                && weeks.len() < 8
                && weeks.insert((week.year(), week.week()));
            if !keep_weekly {
                let _ = fs::remove_file(&old.path);
            }
        }
    }
}

/// Crea la copia del giorno se non c'è ancora.
pub fn ensure_daily_backup(db: &DatabaseManager, dir: &Path) -> Result<Option<BackupInfo>, String> {
    let today = Local::now().date_naive();
    let done = scan(dir)
        .iter()
        .any(|f| f.reason == BackupReason::Giornaliera && f.when.date_naive() == today);
    if done {
        return Ok(None);
    }
    create_backup(db, dir, BackupReason::Giornaliera).map(Some)
}

/// Sostituisce l'archivio con una copia. Prima salva lo stato attuale, così anche il ripristino
/// si può annullare.
pub fn restore_backup(
    db: &DatabaseManager,
    dir: &Path,
    db_path: &Path,
    file_name: &str,
) -> Result<BackupInfo, String> {
    let source = scan(dir)
        .into_iter()
        .find(|f| f.name == file_name)
        .ok_or_else(|| "Copia di sicurezza non trovata.".to_string())?;
    verify(&source.path)?;
    let info = describe(&source);
    // Copia prima il file scelto: la pulizia delle copie vecchie non può toglierlo di mezzo.
    let staged = db_path.with_extension("db.ripristino");
    fs::copy(&source.path, &staged).map_err(|e| format!("Impossibile preparare il ripristino: {e}"))?;
    // Tutto si prepara prima dello scambio: se un passo non riesce, l'archivio attuale non è toccato.
    let result = create_backup(db, dir, BackupReason::Ripristino)
        .and_then(|_| keep_current_phone_link(db, &staged))
        .and_then(|_| db.replace_database_file(db_path, &staged));
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result.map(|_| info)
}

/// All'avvio, se l'archivio non si apre: mette da parte il file danneggiato e riparte dalla copia
/// valida più recente. Nessun file viene cancellato.
pub fn recover_latest(dir: &Path, db_path: &Path) -> Result<(), String> {
    let source = latest_valid(dir).ok_or_else(|| "Nessuna copia valida disponibile.".to_string())?;
    // Prima si prepara la copia, poi si sposta il file danneggiato: se il disco è pieno non cambia niente.
    // Non si sa più chi era stato scollegato, quindi i telefoni si abbinano di nuovo.
    let ready = db_path.with_extension("db.ripristino");
    let prepared = fs::copy(&source, &ready)
        .map_err(|e| format!("Impossibile ripristinare la copia: {e}"))
        .and_then(|_| remove_phone_secrets(&ready));
    if let Err(err) = prepared {
        let _ = fs::remove_file(&ready);
        return Err(err);
    }
    let stamp = Local::now().format(STAMP);
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut swap = || -> Result<(), String> {
        for suffix in ["-wal", "-shm", ""] {
            let path = PathBuf::from(format!("{}{suffix}", db_path.display()));
            if path.exists() {
                let aside = PathBuf::from(format!("{}.danneggiato_{stamp}{suffix}", db_path.display()));
                fs::rename(&path, &aside)
                    .map_err(|e| format!("Impossibile mettere da parte l'archivio danneggiato: {e}"))?;
                moved.push((path, aside));
            }
        }
        fs::rename(&ready, db_path).map_err(|e| format!("Impossibile ripristinare la copia: {e}"))
    };
    let result = swap();
    if result.is_err() {
        // Tutto torna com'era: il file `-wal` può contenere gli ultimi messaggi.
        for (path, aside) in moved.iter().rev() {
            let _ = fs::rename(aside, path);
        }
        let _ = fs::remove_file(&ready);
    }
    result
}

fn latest_valid(dir: &Path) -> Option<PathBuf> {
    scan(dir).into_iter().map(|f| f.path).find(|p| verify(p).is_ok())
}

/// Data leggibile dell'ultima copia valida, per il messaggio di avvio.
pub fn latest_valid_label(dir: &Path) -> Option<String> {
    let path = latest_valid(dir)?;
    let (when, _) = parse_name(path.file_name()?.to_str()?)?;
    Some(when.format("%d/%m/%Y alle %H:%M").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portable::PortablePaths;

    struct Env {
        paths: PortablePaths,
        db: DatabaseManager,
    }
    impl Drop for Env {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.paths.root_dir);
        }
    }

    fn env(label: &str) -> Env {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let paths = PortablePaths::from_root(std::env::temp_dir().join(format!("acp_bk_{label}_{nanos}")));
        let (db, _) = DatabaseManager::open_and_migrate(&paths).unwrap();
        Env { paths, db }
    }

    #[test]
    fn daily_backup_runs_once_and_restore_is_reversible() {
        let e = env("day");
        let dir = &e.paths.backups_dir;
        let copy = ensure_daily_backup(&e.db, dir).unwrap().expect("prima copia");
        assert!(ensure_daily_backup(&e.db, dir).unwrap().is_none());
        let before = e.db.list_stories().unwrap();
        assert_eq!(copy.story_count, Some(before.len() as i64));

        e.db.delete_story(&before[0].id).unwrap();
        restore_backup(&e.db, dir, &e.paths.db_path, &copy.file_name).unwrap();
        assert_eq!(e.db.list_stories().unwrap(), before);
        // L'archivio ripristinato resta scrivibile e lo stato precedente è recuperabile.
        e.db.append_message(&before[0].id, "user", "x", "L", "L", "#fff", "ciao").unwrap();
        let undo = list_backups(dir)
            .into_iter()
            .find(|b| b.reason == BackupReason::Ripristino)
            .unwrap();
        assert_eq!(undo.story_count, Some(before.len() as i64 - 1));
    }

    #[test]
    fn first_start_with_the_new_version_saves_the_old_archive() {
        let e = env("upg");
        let stories = e.db.list_stories().unwrap();
        // Riporta l'archivio a com'era nella 2.3.0, con un Regista spento per una sola storia.
        e.db.with_conn(|c| {
            c.execute_batch(
                "DROP TRIGGER trg_snapshot_before_message; DROP TRIGGER trg_snapshot_after_memory;
                 DROP TABLE story_snapshots; DROP TABLE rewind_trash;
                 ALTER TABLE messages DROP COLUMN interrupted_json;
                 UPDATE stories SET settings_json = json_set(settings_json, '$.director_enabled', json('false'));",
            )
            .map_err(|e| e.to_string())
        })
        .unwrap();
        let Env { paths, .. } = &e;
        let (db, _) = DatabaseManager::open_and_migrate(paths).unwrap();
        let copies = list_backups(&paths.backups_dir);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].reason, BackupReason::Aggiornamento);
        assert_eq!(copies[0].story_count, Some(stories.len() as i64));
        let old = open_read_only(&paths.backups_dir.join(&copies[0].file_name)).unwrap();
        assert!(old.prepare("SELECT interrupted_json FROM messages").is_err());
        assert!(db.list_stories().unwrap().iter().all(|s| s.settings.director_enabled));
        // Dalla seconda volta in poi non serve più.
        DatabaseManager::open_and_migrate(paths).unwrap();
        assert_eq!(list_backups(&paths.backups_dir).len(), 1);
    }

    #[test]
    fn copies_never_carry_the_phone_link_and_restore_keeps_the_current_one() {
        let e = env("lan");
        let dir = &e.paths.backups_dir;
        let phone = |id: &str| crate::db::StoredLanPairedDevice {
            device_id: id.to_string(),
            device_name: "Telefono".to_string(),
            client_ip: "192.168.1.9".to_string(),
            token_salt_hex: "ab".repeat(16),
            token_hash_hex: "cd".repeat(32),
            paired_at: "2026-01-01T00:00:00Z".to_string(),
            last_seen_at: "2026-01-01T00:00:00Z".to_string(),
        };
        let key = crate::lan_tls::LanIdentity::load_or_create(&e.db).unwrap().fingerprint();
        e.db.upsert_lan_paired_device(&phone("perso")).unwrap();
        let copy = create_backup(&e.db, dir, BackupReason::Manuale).unwrap();
        let raw = fs::read(dir.join(&copy.file_name)).unwrap();
        for secret in ["cdcdcdcdcdcd", "key_hex"] {
            assert!(!raw.windows(secret.len()).any(|w| w == secret.as_bytes()), "{secret}");
        }

        e.db.delete_lan_paired_device("perso").unwrap();
        e.db.upsert_lan_paired_device(&phone("nuovo")).unwrap();
        restore_backup(&e.db, dir, &e.paths.db_path, &copy.file_name).unwrap();
        let ids: Vec<_> = e.db.list_lan_paired_devices().unwrap().into_iter().map(|d| d.device_id).collect();
        assert_eq!(ids, vec!["nuovo".to_string()]);
        assert_eq!(crate::lan_tls::LanIdentity::load_or_create(&e.db).unwrap().fingerprint(), key);
    }

    #[test]
    fn restore_rejects_unknown_and_damaged_files() {
        let e = env("bad");
        let dir = &e.paths.backups_dir;
        assert!(restore_backup(&e.db, dir, &e.paths.db_path, "../ai_chara_play.db").is_err());
        let bad = "storie_20260101-100000_manuale.db";
        fs::write(dir.join(bad), b"non sono un archivio").unwrap();
        assert!(restore_backup(&e.db, dir, &e.paths.db_path, bad).is_err());
        assert!(!e.db.list_stories().unwrap().is_empty());
    }

    #[test]
    fn prune_keeps_recent_and_weekly_and_never_touches_other_files() {
        let e = env("prune");
        let dir = &e.paths.backups_dir;
        let today = Local::now();
        for d in 0..120 {
            let when = today - chrono::Duration::days(d);
            fs::write(dir.join(format!("storie_{}_giornaliera.db", when.format(STAMP))), b"x").unwrap();
        }
        fs::write(dir.join("ai_chara_play_v1_backup_1.db"), b"x").unwrap();
        prune(dir);
        assert_eq!(scan(dir).len(), 15);
        assert!(dir.join("ai_chara_play_v1_backup_1.db").exists());
    }

    #[test]
    fn damaged_archive_recovers_from_latest_copy() {
        let e = env("rec");
        let half = e.paths.backups_dir.join("storie_20260101-100000_giornaliera.incompleta");
        fs::write(&half, b"a meta").unwrap();
        let copy = create_backup(&e.db, &e.paths.backups_dir, BackupReason::Manuale).unwrap();
        assert!(!half.exists());
        // Le copie delle versioni precedenti contenevano ancora i telefoni abbinati.
        rusqlite::Connection::open(e.paths.backups_dir.join(&copy.file_name))
            .unwrap()
            .execute(
                "INSERT INTO lan_paired_devices VALUES ('x','T','192.168.1.9','aa','bb','2026-01-01','2026-01-01')",
                [],
            )
            .unwrap();
        let other = e.paths.data_dir.join("altro.db");
        fs::write(&other, b"rotto").unwrap();
        recover_latest(&e.paths.backups_dir, &other).unwrap();
        assert!(verify(&other).is_ok());
        let phones: i64 = open_read_only(&other)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM lan_paired_devices", [], |r| r.get(0))
            .unwrap();
        assert_eq!(phones, 0);
        assert!(fs::read_dir(&e.paths.data_dir)
            .unwrap()
            .flatten()
            .any(|f| f.file_name().to_string_lossy().contains("danneggiato")));
    }

    /// Un altro programma tiene occupato l'archivio: il recupero si ferma e nulla deve cambiare posto.
    #[cfg(windows)]
    #[test]
    fn interrupted_recovery_puts_everything_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let e = env("rec_bloccato");
        create_backup(&e.db, &e.paths.backups_dir, BackupReason::Manuale).unwrap();
        let other = e.paths.data_dir.join("altro.db");
        let wal = e.paths.data_dir.join("altro.db-wal");
        fs::write(&other, b"principale").unwrap();
        fs::write(&wal, b"ultimi messaggi").unwrap();
        let busy = fs::OpenOptions::new().read(true).share_mode(0).open(&other).unwrap();
        assert!(recover_latest(&e.paths.backups_dir, &other).is_err());
        drop(busy);
        assert_eq!(fs::read(&other).unwrap(), b"principale");
        assert_eq!(fs::read(&wal).unwrap(), b"ultimi messaggi");
        assert!(!other.with_extension("db.ripristino").exists());
        recover_latest(&e.paths.backups_dir, &other).unwrap();
        assert!(verify(&other).is_ok() && !wal.exists());
    }
}
