use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const LEGACY_DB_PRIMARY: &str = "ai_chara_play.db";
pub const LEGACY_DB_HISTORICAL: &str = "project_master.db";

/// Cartelle portatili whitelisted apribili dal comando `open_portable_folder`.
/// L'uso di una enum stretta impedisce qualsiasi path traversal dal frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortableFolderKind {
    Root,
    Data,
    Models,
    Runtime,
    Exports,
}

/// Esito del rilevamento non invasivo di un database V1 esistente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyDbInfo {
    pub detected: bool,
    pub file_name: Option<String>,
}

/// Percorsi portatili gestiti accanto all'eseguibile `AI-Chara-Play.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortablePaths {
    pub root_dir: PathBuf,
    pub data_dir: PathBuf,
    pub webview_data_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub exports_dir: PathBuf,
    pub db_path: PathBuf,
    pub models_dir: PathBuf,
    pub runtime_dir: PathBuf,
}

impl PortablePaths {
    /// Risolve i percorsi portatili a partire dalla posizione dell'eseguibile corrente.
    pub fn detect() -> io::Result<Self> {
        let exe_path = std::env::current_exe()?;
        let root_dir = resolve_portable_root_from_exe(&exe_path);
        Ok(Self::from_root(root_dir))
    }

    /// Costruisce la struttura dei percorsi portatili a partire da una radice esplicita.
    pub fn from_root(root_dir: PathBuf) -> Self {
        let data_dir = root_dir.join("data");
        let webview_data_dir = data_dir.join("webview2");
        let backups_dir = data_dir.join("backups");
        let exports_dir = data_dir.join("exports");
        let db_path = data_dir.join(LEGACY_DB_PRIMARY);
        let models_dir = root_dir.join("models");
        let runtime_dir = root_dir.join("runtime");

        Self {
            root_dir,
            data_dir,
            webview_data_dir,
            backups_dir,
            exports_dir,
            db_path,
            models_dir,
            runtime_dir,
        }
    }

    /// Crea automaticamente tutte le cartelle portatili necessarie se mancanti.
    pub fn ensure_directories(&self) -> io::Result<()> {
        fs::create_dir_all(&self.root_dir)?;
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.webview_data_dir)?;
        fs::create_dir_all(&self.backups_dir)?;
        fs::create_dir_all(&self.exports_dir)?;
        fs::create_dir_all(&self.models_dir)?;
        fs::create_dir_all(&self.runtime_dir)?;
        Ok(())
    }

    /// Rileva in modo non invasivo un eventuale database V1 (`data/ai_chara_play.db`
    /// o `data/project_master.db`) controllando solo l'esistenza del file,
    /// senza mai aprirlo né leggerne il contenuto.
    pub fn detect_legacy_db(&self) -> LegacyDbInfo {
        if self.data_dir.join(LEGACY_DB_PRIMARY).is_file() {
            return LegacyDbInfo {
                detected: true,
                file_name: Some(LEGACY_DB_PRIMARY.to_string()),
            };
        }

        if self.data_dir.join(LEGACY_DB_HISTORICAL).is_file() {
            return LegacyDbInfo {
                detected: true,
                file_name: Some(LEGACY_DB_HISTORICAL.to_string()),
            };
        }

        LegacyDbInfo {
            detected: false,
            file_name: None,
        }
    }

    /// Restituisce il percorso corrispondente a una delle cartelle whitelisted.
    pub fn resolve_folder(&self, kind: PortableFolderKind) -> &Path {
        match kind {
            PortableFolderKind::Root => &self.root_dir,
            PortableFolderKind::Data => &self.data_dir,
            PortableFolderKind::Models => &self.models_dir,
            PortableFolderKind::Runtime => &self.runtime_dir,
            PortableFolderKind::Exports => &self.exports_dir,
        }
    }

    /// Verifica e canonicalizza la cartella portatile richiesta, assicurandosi
    /// che resti rigorosamente confinata nella radice portatile.
    pub fn validated_canonical_folder(&self, kind: PortableFolderKind) -> Result<PathBuf, String> {
        self.ensure_directories()
            .map_err(|err| format!("Impossibile preparare le cartelle portatili: {err}"))?;

        let canonical_root = fs::canonicalize(&self.root_dir)
            .map_err(|err| format!("Impossibile verificare la cartella radice portatile: {err}"))?;
        let target = self.resolve_folder(kind);
        let canonical_target = fs::canonicalize(target)
            .map_err(|err| format!("Impossibile verificare la cartella richiesta: {err}"))?;

        if !canonical_target.starts_with(&canonical_root) {
            return Err("Percorso fuori dal perimetro portatile consentito.".to_string());
        }

        Ok(canonical_target)
    }
}

/// Determina la radice portatile partendo dal percorso dell'eseguibile.
///
/// - In modalità sviluppo (eseguibile dentro `.../src-tauri/target/...`),
///   usa `<genitore_di_src-tauri>/portable_dev` (cioè `desktop/portable_dev/`)
///   per non sporcare la cartella di compilazione `target/`.
/// - In modalità distribuita (eseguibile estratto/spostato ovunque altrove),
///   usa direttamente la cartella in cui risiede l'eseguibile.
pub fn resolve_portable_root_from_exe(exe_path: &Path) -> PathBuf {
    let exe_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    for ancestor in exe_dir.ancestors() {
        let is_target_dir = ancestor
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case("target"))
            .unwrap_or(false);

        if !is_target_dir {
            continue;
        }

        if let Some(src_tauri_dir) = ancestor.parent() {
            let is_src_tauri = src_tauri_dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("src-tauri"))
                .unwrap_or(false);

            if is_src_tauri {
                if let Some(desktop_dir) = src_tauri_dir.parent() {
                    return desktop_dir.join("portable_dev");
                }
            }
        }
    }

    exe_dir
}

/// Risultato della finestra nativa Windows di selezione file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrowseFileResult {
    pub cancelled: bool,
    pub file_path: Option<String>,
}

/// Codifica le coppie `(descrizione, pattern)` nel formato UTF-16 double-NUL richiesto da `OPENFILENAMEW`.
pub fn encode_win32_filter(filter_pairs: &[(&str, &str)]) -> Vec<u16> {
    let pairs: &[(&str, &str)] = if filter_pairs.is_empty() {
        &[("Tutti i file (*.*)", "*.*")]
    } else {
        filter_pairs
    };

    let mut out = Vec::new();
    for (label, pattern) in pairs {
        let clean_label = label.replace('\0', "");
        let clean_pattern = pattern.replace('\0', "");
        out.extend(clean_label.encode_utf16());
        out.push(0);
        out.extend(clean_pattern.encode_utf16());
        out.push(0);
    }
    out.push(0);
    out
}

/// Apre una finestra nativa Win32 `GetOpenFileNameW` in un thread con COM STA inizializzato.
#[cfg(windows)]
pub fn browse_win32_file_with_owner(
    owner_hwnd: isize,
    title: &str,
    filter_pairs: &[(&str, &str)],
) -> Result<BrowseFileResult, String> {
    use std::ffi::OsStr;
    use std::mem;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };

    struct ComStaGuard {
        should_uninit: bool,
    }
    impl Drop for ComStaGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    let hr = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let _com_guard = ComStaGuard {
        should_uninit: hr >= 0,
    };

    let filter = encode_win32_filter(filter_pairs);
    let clean_title = title.replace('\0', "");
    let title_wide: Vec<u16> = OsStr::new(&clean_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut file_buf = vec![0u16; 32768];

    let mut ofn: OPENFILENAMEW = unsafe { mem::zeroed() };
    ofn.lStructSize = mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner_hwnd as HWND;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title_wide.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return Ok(BrowseFileResult {
            cancelled: true,
            file_path: None,
        });
    }

    let len = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    let chosen = String::from_utf16_lossy(&file_buf[..len])
        .trim()
        .to_string();
    if chosen.is_empty() {
        Ok(BrowseFileResult {
            cancelled: true,
            file_path: None,
        })
    } else {
        Ok(BrowseFileResult {
            cancelled: false,
            file_path: Some(chosen),
        })
    }
}

#[cfg(not(windows))]
pub fn browse_win32_file_with_owner(
    _owner_hwnd: isize,
    _title: &str,
    _filter_pairs: &[(&str, &str)],
) -> Result<BrowseFileResult, String> {
    Err("Selettore file nativo disponibile solo su Windows.".to_string())
}

/// Apre la finestra nativa Win32 di selezione file senza finestra padre esplicita.
pub fn browse_win32_file(
    title: &str,
    filter_pairs: &[(&str, &str)],
) -> Result<BrowseFileResult, String> {
    browse_win32_file_with_owner(0, title, filter_pairs)
}

/// Formatta un percorso Windows rimuovendo l'eventuale prefisso verbatim `\\?\`
/// generato da `fs::canonicalize`, così da ottenere un percorso leggibile e
/// compatibile con `explorer.exe`.
pub fn path_to_display_string(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc_rest) = raw.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc_rest}");
    }
    if let Some(local_rest) = raw.strip_prefix(r"\\?\") {
        return local_rest.to_string();
    }
    raw.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("orologio di sistema valido")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ai_chara_play_test_{label}_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn resolves_distributed_exe_directory_as_portable_root() {
        let exe = PathBuf::from(r"C:\Giochi\AI-Chara-Play\AI-Chara-Play.exe");
        let root = resolve_portable_root_from_exe(&exe);
        assert_eq!(root, PathBuf::from(r"C:\Giochi\AI-Chara-Play"));
    }

    #[test]
    fn resolves_dev_target_debug_and_release_to_portable_dev() {
        let debug_exe =
            PathBuf::from(r"C:\Progetti\AI_Chara_Play\desktop\src-tauri\target\debug\AI-Chara-Play.exe");
        assert_eq!(
            resolve_portable_root_from_exe(&debug_exe),
            PathBuf::from(r"C:\Progetti\AI_Chara_Play\desktop\portable_dev")
        );

        let release_exe = PathBuf::from(
            r"C:\Progetti\AI_Chara_Play\desktop\src-tauri\target\release\AI-Chara-Play.exe",
        );
        assert_eq!(
            resolve_portable_root_from_exe(&release_exe),
            PathBuf::from(r"C:\Progetti\AI_Chara_Play\desktop\portable_dev")
        );

        let triple_exe = PathBuf::from(
            r"C:\Progetti\AI_Chara_Play\desktop\src-tauri\target\x86_64-pc-windows-gnu\release\AI-Chara-Play.exe",
        );
        assert_eq!(
            resolve_portable_root_from_exe(&triple_exe),
            PathBuf::from(r"C:\Progetti\AI_Chara_Play\desktop\portable_dev")
        );
    }

    #[test]
    fn target_dir_outside_src_tauri_stays_portable() {
        let exe = PathBuf::from(r"D:\Portable\target\AI-Chara-Play.exe");
        assert_eq!(
            resolve_portable_root_from_exe(&exe),
            PathBuf::from(r"D:\Portable\target")
        );
    }

    #[test]
    fn creates_all_portable_subdirectories_and_validates_whitelist() {
        let root = unique_temp_dir("dirs");
        let paths = PortablePaths::from_root(root.clone());

        paths
            .ensure_directories()
            .expect("creazione sottocartelle portatili");

        assert!(paths.root_dir.is_dir());
        assert!(paths.data_dir.is_dir());
        assert!(paths.webview_data_dir.is_dir());
        assert!(paths.backups_dir.is_dir());
        assert!(paths.exports_dir.is_dir());
        assert!(paths.models_dir.is_dir());
        assert!(paths.runtime_dir.is_dir());

        for kind in [
            PortableFolderKind::Root,
            PortableFolderKind::Data,
            PortableFolderKind::Models,
            PortableFolderKind::Runtime,
            PortableFolderKind::Exports,
        ] {
            let validated = paths
                .validated_canonical_folder(kind)
                .expect("cartella whitelisted valida");
            assert!(validated.is_dir());
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_legacy_databases_non_invasively_with_priority() {
        let root = unique_temp_dir("legacy_db");
        let paths = PortablePaths::from_root(root.clone());
        paths.ensure_directories().expect("creazione directory");

        // Nessun DB presente
        let none = paths.detect_legacy_db();
        assert!(!none.detected);
        assert_eq!(none.file_name, None);

        // Solo project_master.db
        fs::write(paths.data_dir.join(LEGACY_DB_HISTORICAL), b"").expect("crea file segnaposto");
        let hist = paths.detect_legacy_db();
        assert!(hist.detected);
        assert_eq!(hist.file_name.as_deref(), Some(LEGACY_DB_HISTORICAL));

        // Entrambi presenti -> priorità a ai_chara_play.db
        fs::write(paths.data_dir.join(LEGACY_DB_PRIMARY), b"").expect("crea file segnaposto");
        let primary = paths.detect_legacy_db();
        assert!(primary.detected);
        assert_eq!(primary.file_name.as_deref(), Some(LEGACY_DB_PRIMARY));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn folder_kind_deserialization_rejects_traversal_and_unknown_values() {
        assert_eq!(
            serde_json::from_str::<PortableFolderKind>("\"root\"").unwrap(),
            PortableFolderKind::Root
        );
        assert_eq!(
            serde_json::from_str::<PortableFolderKind>("\"data\"").unwrap(),
            PortableFolderKind::Data
        );
        assert_eq!(
            serde_json::from_str::<PortableFolderKind>("\"models\"").unwrap(),
            PortableFolderKind::Models
        );
        assert_eq!(
            serde_json::from_str::<PortableFolderKind>("\"runtime\"").unwrap(),
            PortableFolderKind::Runtime
        );
        assert_eq!(
            serde_json::from_str::<PortableFolderKind>("\"exports\"").unwrap(),
            PortableFolderKind::Exports
        );

        for forbidden in [
            "\"../\"",
            "\"data/..\"",
            "\"C:\\\\Windows\"",
            "\"webview2\"",
            "\"ROOT\"",
            "\"\"",
        ] {
            assert!(
                serde_json::from_str::<PortableFolderKind>(forbidden).is_err(),
                "valore {forbidden} doveva essere rifiutato"
            );
        }
    }

    #[test]
    fn strips_windows_verbatim_prefix_cleanly() {
        assert_eq!(
            path_to_display_string(Path::new(r"\\?\C:\AI-Chara-Play\data")),
            r"C:\AI-Chara-Play\data"
        );
        assert_eq!(
            path_to_display_string(Path::new(r"\\?\UNC\server\share\models")),
            r"\\server\share\models"
        );
        assert_eq!(
            path_to_display_string(Path::new(r"C:\AI-Chara-Play\models")),
            r"C:\AI-Chara-Play\models"
        );
    }

    #[test]
    fn encodes_win32_filter_with_double_nul_termination() {
        let encoded = encode_win32_filter(&[("Pacchetto ZIP (*.zip)", "*.zip")]);
        assert!(encoded.ends_with(&[0, 0]));
        let decoded = String::from_utf16_lossy(&encoded);
        assert_eq!(decoded, "Pacchetto ZIP (*.zip)\0*.zip\0\0");

        let fallback = encode_win32_filter(&[]);
        assert_eq!(
            String::from_utf16_lossy(&fallback),
            "Tutti i file (*.*)\0*.*\0\0"
        );
    }
}
