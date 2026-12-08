"""Rilevamento, verifica e installazione sicura degli aggiornamenti (GitHub Releases + ZIP locale)."""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
import platform
import posixpath
import re
import shutil
import stat
import subprocess
import tempfile
import uuid
import zipfile
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urlsplit

import httpx

from engine import APP_NAME, APP_VERSION, GITHUB_RELEASES_URL, GITHUB_REPO
from engine.database import Database


_SEMVER_RE = re.compile(
    r"^v?(?P<major>\d+)\.(?P<minor>\d+)\.(?P<patch>\d+)(?:-(?P<pre>[0-9A-Za-z.-]+))?$"
)
_APP_VERSION_RE = re.compile(r'APP_VERSION\s*=\s*["\']([^"\']+)["\']')
_CHANGELOG_HEADER_RE = re.compile(
    r"^##\s+\[(?P<version>[^\]]+)\]\s*-\s*(?P<date>.+?)\s*$"
)
_SHA256_RE = re.compile(r"\b([0-9a-fA-F]{64})\b")
_PRE_ORDER = {"alpha": 1, "beta": 2, "rc": 3}

# Limiti di sicurezza anti zip-bomb
MAX_UPDATE_ZIP_BYTES = 250 * 1024 * 1024
MAX_UPDATE_UNCOMPRESSED_BYTES = 600 * 1024 * 1024
MAX_UPDATE_ZIP_FILES = 5000

# Allowlist rigorosa: solo i file dell'applicazione possono essere aggiornati.
# Cartelle utente/dati/modelli/runtime (.env, data/, models/, runtime/, .venv/, .git/, handoff/)
# non sono nell'allowlist e non possono MAI essere toccate né sovrascritte.
ALLOWED_UPDATE_TOP_DIRS: frozenset[str] = frozenset({"engine", "ui", "python_embedded"})
ALLOWED_UPDATE_ROOT_FILES: frozenset[str] = frozenset(
    {
        "Avvia_AI_Chara-Play.bat",
        "Configura_Firewall_WiFi.bat",
        "LEGGIMI_GUIDA_RAPIDA.md",
        "LEGGIMI_GUIDA_RAPIDA.html",
        "README.md",
        "CHANGELOG.md",
    }
)
PROTECTED_USER_DIRS: tuple[str, ...] = ("data/", "models/", "runtime/")
REQUIRED_PACKAGE_FILES: frozenset[str] = frozenset(
    {"engine/__init__.py", "engine/server.py", "ui/index.html"}
)

# Host HTTPS ammessi per i redirect ufficiali degli asset di GitHub Releases
ALLOWED_DOWNLOAD_HOSTS: frozenset[str] = frozenset(
    {
        "github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "github-releases.githubusercontent.com",
    }
)

# Script PowerShell costante (zero interpolazione di input utente: legge tutto dal JSON manifest)
_POWERSHELL_APPLIER_SCRIPT = r"""param(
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
$relaunchBat = [string]$manifest.relaunch_bat
$shouldRelaunch = [bool]$manifest.relaunch
$updateEmbedded = [bool]$manifest.update_python_embedded
$allowDirs = @($manifest.allow_dirs)
$allowFiles = @($manifest.allow_files)

$logDir = Join-Path $appRoot "data\logs"
New-Item -ItemType Directory -Path $logDir -Force | Out-Null
$logFile = Join-Path $logDir "update.log"

function Write-UpdateLog([string]$msg) {
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Add-Content -LiteralPath $logFile -Value "$ts [UPDATE] $msg" -Encoding utf8
}

Write-UpdateLog "Avvio applicazione aggiornamento (PID attesa: $targetPid)."

# 1. Attende uscita pulita del processo Python corrente (max 25s)
if ($targetPid -gt 0) {
    for ($i = 0; $i -lt 50; $i++) {
        $proc = Get-Process -Id $targetPid -ErrorAction SilentlyContinue
        if (-not $proc) { break }
        Start-Sleep -Milliseconds 500
    }
}

try {
    New-Item -ItemType Directory -Path $backupDir -Force | Out-Null

    # 2. Backup di sicurezza dei soli file di programma (mai data/, models/, runtime/)
    foreach ($dirName in $allowDirs) {
        if ($dirName -eq "python_embedded" -and -not $updateEmbedded) { continue }
        $src = Join-Path $appRoot $dirName
        if (Test-Path -LiteralPath $src) {
            $dst = Join-Path $backupDir $dirName
            Copy-Item -LiteralPath $src -Destination $dst -Recurse -Force
        }
    }
    foreach ($fileName in $allowFiles) {
        $src = Join-Path $appRoot $fileName
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $backupDir $fileName) -Force
        }
    }

    # 3. Sostituzione pulita dei file estratti dallo staging validato
    foreach ($dirName in $allowDirs) {
        if ($dirName -eq "python_embedded" -and -not $updateEmbedded) { continue }
        $staged = Join-Path $stageDir $dirName
        if (Test-Path -LiteralPath $staged) {
            $target = Join-Path $appRoot $dirName
            if (Test-Path -LiteralPath $target) {
                Remove-Item -LiteralPath $target -Recurse -Force
            }
            Copy-Item -LiteralPath $staged -Destination $target -Recurse -Force
        }
    }
    foreach ($fileName in $allowFiles) {
        $staged = Join-Path $stageDir $fileName
        if (Test-Path -LiteralPath $staged) {
            Copy-Item -LiteralPath $staged -Destination (Join-Path $appRoot $fileName) -Force
        }
    }

    Write-UpdateLog "Aggiornamento applicato con successo."
}
catch {
    Write-UpdateLog "ERRORE durante aggiornamento: $($_.Exception.Message). Avvio ripristino backup..."
    try {
        foreach ($dirName in $allowDirs) {
            if ($dirName -eq "python_embedded" -and -not $updateEmbedded) { continue }
            $bak = Join-Path $backupDir $dirName
            if (Test-Path -LiteralPath $bak) {
                $target = Join-Path $appRoot $dirName
                if (Test-Path -LiteralPath $target) {
                    Remove-Item -LiteralPath $target -Recurse -Force -ErrorAction SilentlyContinue
                }
                Copy-Item -LiteralPath $bak -Destination $target -Recurse -Force
            }
        }
        foreach ($fileName in $allowFiles) {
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
    if (Test-Path -LiteralPath $stageDir) {
        Remove-Item -LiteralPath $stageDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $backupDir) {
        Remove-Item -LiteralPath $backupDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($workDir -and (Test-Path -LiteralPath $workDir)) {
        Get-ChildItem -LiteralPath $workDir -Force -ErrorAction SilentlyContinue | Where-Object {
            $_.Name -ne "apply_update.ps1"
        } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# 4. Riavvio automatico di AI Chara-Play (avvio diretto senza cmd.exe /c per evitare splitting/injection)
if ($shouldRelaunch -and $relaunchBat -and (Test-Path -LiteralPath $relaunchBat)) {
    Write-UpdateLog "Riavvio applicazione tramite $relaunchBat"
    Start-Process -FilePath $relaunchBat -WorkingDirectory $appRoot -WindowStyle Hidden
}
"""


def _utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_semver(raw: str) -> tuple[int, int, int, int, tuple[tuple[int, Any], ...]] | None:
    """Converte una versione SemVer (es. 'v1.2.0' o '1.0.0-rc.1') in tupla confrontabile.

    Una versione stabile (senza suffisso pre-release) è sempre considerata più recente
    della stessa versione in pre-release (es. 1.0.0 > 1.0.0-rc.1).
    """
    m = _SEMVER_RE.match((raw or "").strip())
    if not m:
        return None
    major = int(m.group("major"))
    minor = int(m.group("minor"))
    patch = int(m.group("patch"))
    pre_raw = m.group("pre")
    if not pre_raw:
        return (major, minor, patch, 1, ())
    tokens: list[tuple[int, Any]] = []
    for part in pre_raw.split("."):
        low = part.lower()
        if low.isdigit():
            tokens.append((2, int(low)))
        elif low in _PRE_ORDER:
            tokens.append((1, _PRE_ORDER[low]))
        else:
            tokens.append((0, low))
    return (major, minor, patch, 0, tuple(tokens))


def is_newer_version(candidate: str, current: str) -> bool:
    """Restituisce True solo se `candidate` è strettamente più recente di `current`."""
    cand_t = parse_semver(candidate)
    curr_t = parse_semver(current)
    if cand_t is None or curr_t is None:
        return False
    return cand_t > curr_t


def compare_versions(candidate: str, current: str) -> str:
    """Confronta due versioni SemVer: 'newer', 'same', 'older' oppure 'unknown'."""
    cand_t = parse_semver(candidate)
    curr_t = parse_semver(current)
    if cand_t is None or curr_t is None:
        return "unknown"
    if cand_t > curr_t:
        return "newer"
    if cand_t < curr_t:
        return "older"
    return "same"


def _is_allowed_github_url(url: str, repo: str) -> bool:
    """Consente solo link HTTPS ufficiali verso la repository GitHub configurata (anti path-traversal)."""
    if not url or not isinstance(url, str):
        return False
    if "\\" in url or any(ord(ch) < 32 or ch.isspace() for ch in url):
        return False
    parsed = urlsplit(url)
    if parsed.scheme != "https" or parsed.netloc.lower() != "github.com":
        return False
    if parsed.username or parsed.password:
        return False
    decoded_path = unquote(parsed.path)
    if "\\" in decoded_path or "\x00" in decoded_path:
        return False
    raw_segments = decoded_path.split("/")
    if any(seg in ("..", ".") for seg in raw_segments):
        return False
    normalized = posixpath.normpath(decoded_path)
    expected_prefix = f"/{repo}/"
    return normalized == f"/{repo}" or normalized.startswith(expected_prefix)


def _is_allowed_download_redirect(url: str) -> bool:
    """Consente redirect HTTPS esclusivamente verso host ufficiali di GitHub Releases CDN."""
    if not url or "\\" in url or any(ord(ch) < 32 or ch.isspace() for ch in url):
        return False
    parsed = urlsplit(url)
    if parsed.username or parsed.password:
        return False
    return parsed.scheme == "https" and parsed.netloc.lower() in ALLOWED_DOWNLOAD_HOSTS


def _is_zip_symlink(info: zipfile.ZipInfo) -> bool:
    mode = (info.external_attr >> 16) & 0o170000
    return mode == stat.S_IFLNK


def _normalize_zip_entry_parts(raw_name: str) -> list[str]:
    """Valida il percorso interno di una voce ZIP contro zip-slip, NTFS ADS e percorsi assoluti."""
    if not raw_name or "\x00" in raw_name:
        raise ValueError("Percorso non valido all'interno del pacchetto ZIP.")
    if "\\" in raw_name:
        raise ValueError("Il pacchetto ZIP contiene separatori Windows non consentiti.")
    if ":" in raw_name:
        raise ValueError("Il pacchetto ZIP contiene caratteri di unità/stream (':') non consentiti.")
    if raw_name.startswith("/"):
        raise ValueError("Il pacchetto ZIP contiene un percorso assoluto non consentito.")
    parts = [p for p in raw_name.split("/") if p]
    if any(p in (".", "..") for p in parts):
        raise ValueError("Il pacchetto ZIP contiene un tentativo di path traversal ('..').")
    return parts


def _detect_zip_root_prefix(all_parts: list[list[str]]) -> str | None:
    """Rileva l'eventuale cartella radice unica (es. 'AI-Chara-Play/') nel pacchetto ZIP."""
    if not all_parts:
        return None
    first_segments = {parts[0] for parts in all_parts if parts}
    if len(first_segments) == 1:
        sole = next(iter(first_segments))
        if sole not in ALLOWED_UPDATE_TOP_DIRS and sole not in ALLOWED_UPDATE_ROOT_FILES:
            return sole
    return None


def _is_allowlisted_rel_parts(rel_parts: list[str]) -> bool:
    """Restituisce True solo se il percorso normalizzato ricade nell'allowlist dell'applicazione."""
    if not rel_parts:
        return False
    if len(rel_parts) == 1:
        return rel_parts[0] in ALLOWED_UPDATE_ROOT_FILES
    return rel_parts[0] in ALLOWED_UPDATE_TOP_DIRS


def compute_sha256(file_path: Path) -> str:
    h = hashlib.sha256()
    with file_path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest().lower()


def parse_sha256_text(text: str, expected_filename: str | None = None) -> str | None:
    """Estrae il checksum SHA-256 (abbinando il nome file se specificato)."""
    lines = (text or "").splitlines()
    if expected_filename:
        target = expected_filename.strip().lower()
        for line in lines:
            m = _SHA256_RE.search(line)
            if m and target in line.lower():
                return m.group(1).lower()
    m = _SHA256_RE.search(text or "")
    return m.group(1).lower() if m else None


def inspect_update_zip(zip_path: Path, current_version: str = APP_VERSION) -> dict[str, Any]:
    """Valida in modo rigoroso un pacchetto .zip di AI Chara-Play senza estrarre file sul progetto."""
    path = Path(zip_path)
    if not path.is_file():
        raise ValueError("Il file ZIP selezionato non esiste.")
    if path.suffix.lower() != ".zip":
        raise ValueError("Seleziona un file di aggiornamento con estensione .zip.")

    zip_size = path.stat().st_size
    if zip_size <= 0 or zip_size > MAX_UPDATE_ZIP_BYTES:
        raise ValueError(
            f"Dimensione pacchetto ZIP non valida (massimo consentito: {MAX_UPDATE_ZIP_BYTES // (1024 * 1024)} MB)."
        )

    try:
        zf_ctx = zipfile.ZipFile(path, "r")
    except zipfile.BadZipFile as exc:
        raise ValueError("Il file selezionato non è un archivio ZIP valido o è danneggiato.") from exc

    with zf_ctx as zf:
        infos = zf.infolist()
        if not infos:
            raise ValueError("Il pacchetto ZIP è vuoto.")
        if len(infos) > MAX_UPDATE_ZIP_FILES:
            raise ValueError("Il pacchetto ZIP supera il limite massimo di file consentito.")

        total_uncompressed = 0
        raw_file_entries: list[tuple[zipfile.ZipInfo, list[str]]] = []
        for info in infos:
            if _is_zip_symlink(info):
                raise ValueError("Il pacchetto ZIP contiene collegamenti simbolici non consentiti.")
            parts = _normalize_zip_entry_parts(info.filename)
            if not parts or info.is_dir():
                continue
            total_uncompressed += max(0, int(info.file_size))
            if total_uncompressed > MAX_UPDATE_UNCOMPRESSED_BYTES:
                raise ValueError("Il pacchetto ZIP supera la dimensione massima decompressa consentita.")
            raw_file_entries.append((info, parts))

        if not raw_file_entries:
            raise ValueError("Il pacchetto ZIP non contiene file dell'applicazione.")

        prefix = _detect_zip_root_prefix([parts for _, parts in raw_file_entries])
        normalized_map: dict[str, zipfile.ZipInfo] = {}
        allowlisted_count = 0
        has_embedded_python = False
        updated_areas: set[str] = set()

        for info, parts in raw_file_entries:
            rel_parts = parts[1:] if (prefix and parts[0] == prefix) else parts
            if not rel_parts:
                continue
            rel_posix = "/".join(rel_parts)
            normalized_map[rel_posix] = info
            if _is_allowlisted_rel_parts(rel_parts):
                allowlisted_count += 1
                if len(rel_parts) == 1:
                    updated_areas.add(rel_parts[0])
                else:
                    updated_areas.add(f"{rel_parts[0]}/")
                if rel_parts[0] == "python_embedded":
                    has_embedded_python = True

        missing = sorted(REQUIRED_PACKAGE_FILES - set(normalized_map.keys()))
        if missing:
            raise ValueError(
                "Questo archivio ZIP non sembra un pacchetto valido di AI Chara-Play "
                f"(file mancanti: {', '.join(missing)})."
            )

        with zf.open(normalized_map["engine/__init__.py"], "r") as init_fp:
            init_bytes = init_fp.read(65537)
        if len(init_bytes) > 65536:
            raise ValueError("Il file engine/__init__.py nello ZIP supera la dimensione consentita.")
        init_text = init_bytes.decode("utf-8", errors="replace")
        ver_match = _APP_VERSION_RE.search(init_text)
        if not ver_match:
            raise ValueError("Impossibile leggere il numero di versione da engine/__init__.py nello ZIP.")
        target_version = ver_match.group(1).strip()
        if parse_semver(target_version) is None:
            raise ValueError(f"Versione non valida nel pacchetto ZIP: '{target_version}'.")

    cmp_result = compare_versions(target_version, current_version)
    warning = ""
    if cmp_result == "same":
        warning = (
            f"Il pacchetto contiene la stessa versione già installata (v{target_version}). "
            "Puoi comunque proseguire per reinstallare i file del programma."
        )
    elif cmp_result == "older":
        warning = (
            f"Attenzione: il pacchetto contiene una versione precedente (v{target_version}) "
            f"rispetto a quella attuale (v{current_version})."
        )

    return {
        "valid": True,
        "file_path": str(path.resolve()),
        "file_name": path.name,
        "version": target_version,
        "current_version": current_version,
        "comparison": cmp_result,
        "size_mb": round(zip_size / (1024 * 1024), 2),
        "file_count": allowlisted_count,
        "has_embedded_python": has_embedded_python,
        "will_update": sorted(updated_areas),
        "protected_dirs": list(PROTECTED_USER_DIRS),
        "sha256": compute_sha256(path),
        "warning": warning,
    }


def extract_allowlisted_update_zip(zip_path: Path, stage_dir: Path) -> dict[str, Any]:
    """Estrae in `stage_dir` esclusivamente i file dell'allowlist dopo validazione integrale."""
    info_summary = inspect_update_zip(zip_path)
    stage_root = Path(stage_dir).resolve()
    stage_root.mkdir(parents=True, exist_ok=True)

    with zipfile.ZipFile(zip_path, "r") as zf:
        raw_entries: list[tuple[zipfile.ZipInfo, list[str]]] = []
        for entry in zf.infolist():
            if _is_zip_symlink(entry):
                raise ValueError("Collegamento simbolico non consentito nello ZIP.")
            parts = _normalize_zip_entry_parts(entry.filename)
            if not parts or entry.is_dir():
                continue
            raw_entries.append((entry, parts))

        prefix = _detect_zip_root_prefix([parts for _, parts in raw_entries])
        extracted_files = 0
        extracted_bytes = 0
        for entry, parts in raw_entries:
            rel_parts = parts[1:] if (prefix and parts[0] == prefix) else parts
            if not _is_allowlisted_rel_parts(rel_parts):
                continue
            dest_path = (stage_root.joinpath(*rel_parts)).resolve()
            if not dest_path.is_relative_to(stage_root):
                raise ValueError("Tentativo di scrittura fuori dalla cartella di staging.")
            dest_path.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(entry, "r") as src, dest_path.open("wb") as dst:
                while True:
                    chunk = src.read(65536)
                    if not chunk:
                        break
                    extracted_bytes += len(chunk)
                    if extracted_bytes > MAX_UPDATE_UNCOMPRESSED_BYTES:
                        raise ValueError(
                            "Il pacchetto ZIP supera la dimensione massima decompressa reale consentita."
                        )
                    dst.write(chunk)
            extracted_files += 1

    info_summary["extracted_files"] = extracted_files
    info_summary["stage_dir"] = str(stage_root)
    return info_summary


def prepare_update_helper(
    *,
    app_root: Path,
    stage_dir: Path,
    work_dir: Path,
    current_pid: int,
    relaunch: bool = True,
    update_python_embedded: bool | None = None,
) -> tuple[Path, Path]:
    """Crea lo script PowerShell statico e il manifest JSON per applicare l'aggiornamento in sicurezza."""
    app_root_resolved = Path(app_root).resolve()
    stage_resolved = Path(stage_dir).resolve()
    work_resolved = Path(work_dir).resolve()
    work_resolved.mkdir(parents=True, exist_ok=True)

    if update_python_embedded is None:
        update_python_embedded = (app_root_resolved / "python_embedded").is_dir() and (
            stage_resolved / "python_embedded"
        ).is_dir()

    backup_dir = work_resolved / "backup"
    manifest_path = work_resolved / "update_manifest.json"
    script_path = work_resolved / "apply_update.ps1"

    manifest = {
        "pid": int(current_pid),
        "app_root": str(app_root_resolved),
        "stage_dir": str(stage_resolved),
        "backup_dir": str(backup_dir),
        "work_dir": str(work_resolved),
        "relaunch_bat": str(app_root_resolved / "Avvia_AI_Chara-Play.bat"),
        "relaunch": bool(relaunch),
        "update_python_embedded": bool(update_python_embedded),
        "allow_dirs": sorted(ALLOWED_UPDATE_TOP_DIRS),
        "allow_files": sorted(ALLOWED_UPDATE_ROOT_FILES),
    }
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    script_path.write_text(_POWERSHELL_APPLIER_SCRIPT, encoding="utf-8")
    return script_path, manifest_path


def parse_local_changelog(changelog_path: Path, max_entries: int = 15) -> list[dict[str, Any]]:
    """Estrae la cronologia delle versioni dal file CHANGELOG.md locale."""
    if not changelog_path.is_file():
        return []
    try:
        lines = changelog_path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return []

    entries: list[dict[str, Any]] = []
    current: dict[str, Any] | None = None
    body_lines: list[str] = []

    def _flush() -> None:
        nonlocal current, body_lines
        if not current:
            return
        clean_body = "\n".join(body_lines).strip()
        highlights: list[str] = []
        for ln in body_lines:
            stripped = ln.strip()
            if stripped.startswith("- "):
                highlights.append(stripped[2:].strip())
        current["notes"] = clean_body
        current["highlights"] = highlights[:6]
        entries.append(current)
        current = None
        body_lines = []

    for line in lines:
        m = _CHANGELOG_HEADER_RE.match(line.strip())
        if m:
            _flush()
            ver = m.group("version").strip()
            current = {
                "version": ver.lstrip("v"),
                "tag": f"v{ver.lstrip('v')}",
                "name": f"{APP_NAME} v{ver.lstrip('v')}",
                "published_at": m.group("date").strip(),
                "source": "local",
                "is_prerelease": "-" in ver,
                "url": "",
                "download_url": "",
                "download_name": "",
                "download_size_mb": None,
                "sha256_url": "",
                "sha256_name": "",
            }
        elif current is not None:
            body_lines.append(line)

    _flush()
    return entries[:max_entries]


def _normalize_github_release(item: dict[str, Any], repo: str) -> dict[str, Any] | None:
    if not isinstance(item, dict) or item.get("draft"):
        return None
    tag = str(item.get("tag_name") or "").strip()
    if not tag:
        return None
    version = tag.lstrip("v")
    html_url = str(item.get("html_url") or "")
    if not _is_allowed_github_url(html_url, repo):
        html_url = f"https://github.com/{repo}/releases"

    download_url = ""
    download_name = ""
    download_size_mb: float | None = None
    sha256_url = ""
    sha256_name = ""
    assets = item.get("assets") or []
    for asset in assets:
        if not isinstance(asset, dict):
            continue
        name = str(asset.get("name") or "")
        url = str(asset.get("browser_download_url") or "")
        if not _is_allowed_github_url(url, repo):
            continue
        low = name.lower()
        if low.endswith(".zip") and not download_url:
            download_url = url
            download_name = name
            size_bytes = asset.get("size")
            if isinstance(size_bytes, (int, float)) and size_bytes > 0:
                download_size_mb = round(size_bytes / (1024 * 1024), 2)
        elif low.endswith(".sha256") and not sha256_url:
            sha256_url = url
            sha256_name = name

    body = str(item.get("body") or "").strip()
    highlights: list[str] = []
    for ln in body.splitlines():
        stripped = ln.strip()
        if stripped.startswith(("- ", "* ")):
            highlights.append(stripped[2:].strip())

    published_raw = str(item.get("published_at") or item.get("created_at") or "")
    return {
        "version": version,
        "tag": tag,
        "name": str(item.get("name") or f"{APP_NAME} {tag}"),
        "published_at": published_raw[:10] if len(published_raw) >= 10 else published_raw,
        "source": "github",
        "is_prerelease": bool(item.get("prerelease")) or ("-" in version),
        "notes": body,
        "highlights": highlights[:6],
        "url": html_url,
        "download_url": download_url,
        "download_name": download_name,
        "download_size_mb": download_size_mb,
        "sha256_url": sha256_url,
        "sha256_name": sha256_name,
    }


@dataclass
class UpdateDownloadJob:
    job_id: str
    tag: str
    version: str
    status: str = "queued"  # queued | downloading | verifying | ready | error
    progress_percent: float = 0.0
    downloaded_mb: float = 0.0
    total_mb: float = 0.0
    message: str = "Preparazione download aggiornamento..."
    error: str | None = None
    sha256_verified: bool = False
    work_dir: str = ""
    stage_dir: str = ""
    inspection: dict[str, Any] = field(default_factory=dict)

    def to_event(self) -> dict[str, Any]:
        return {
            "job_id": self.job_id,
            "tag": self.tag,
            "version": self.version,
            "status": self.status,
            "progress_percent": round(self.progress_percent, 1),
            "downloaded_mb": round(self.downloaded_mb, 2),
            "total_mb": round(self.total_mb, 2),
            "message": self.message,
            "error": self.error,
            "sha256_verified": self.sha256_verified,
            "inspection": self.inspection if self.status == "ready" else None,
        }


class UpdateManager:
    """Gestisce verifica, download sicuro GitHub Releases e applicazione aggiornamenti da ZIP."""

    DB_STATE_KEY = "update_state"

    def __init__(
        self,
        root_dir: Path,
        db: Database,
        current_version: str = APP_VERSION,
        github_repo: str = GITHUB_REPO,
    ) -> None:
        self.root_dir = Path(root_dir)
        self.db = db
        self.current_version = current_version
        self.github_repo = github_repo
        self.releases_url = (
            GITHUB_RELEASES_URL
            if github_repo == GITHUB_REPO
            else f"https://github.com/{github_repo}/releases"
        )
        self._jobs: dict[str, UpdateDownloadJob] = {}
        self._cleanup_stale_temp_dirs()

    @staticmethod
    def _cleanup_stale_temp_dirs() -> None:
        """Rimuove eventuali cartelle temporanee di aggiornamenti precedenti rimaste in %TEMP%."""
        tmp_root = Path(tempfile.gettempdir())
        try:
            for item in tmp_root.iterdir():
                if item.is_dir() and item.name.startswith(("aicp_update_local_", "aicp_update_gh_")):
                    shutil.rmtree(item, ignore_errors=True)
        except OSError:
            pass

    def cancel_download_job(self, job_id: str) -> bool:
        job = self._jobs.pop(job_id, None)
        if not job:
            return False
        if job.work_dir:
            shutil.rmtree(Path(job.work_dir), ignore_errors=True)
        return True

    def _api_releases_url(self) -> str:
        return f"https://api.github.com/repos/{self.github_repo}/releases?per_page=15"

    def _load_saved_state(self) -> dict[str, Any]:
        saved = self.db.get_meta_json(self.DB_STATE_KEY, default=None)
        if isinstance(saved, dict):
            return saved
        return {
            "status": "never_checked",
            "checked_at": None,
            "message": "Nessun controllo effettuato. Clicca «Controlla su GitHub» oppure scegli un file ZIP locale.",
            "update_available": False,
            "latest_version": self.current_version,
            "latest_release": None,
            "remote_releases": [],
        }

    def get_status(self) -> dict[str, Any]:
        """Restituisce lo stato salvato in locale + cronologia CHANGELOG (zero traffico di rete)."""
        saved = self._load_saved_state()
        local_history = parse_local_changelog(self.root_dir / "CHANGELOG.md")
        latest_ver = str(saved.get("latest_version") or self.current_version)
        update_available = bool(
            saved.get("latest_release") and is_newer_version(latest_ver, self.current_version)
        )
        status = str(saved.get("status") or "never_checked")
        if status == "update_available" and not update_available:
            status = "up_to_date"

        return {
            "app_name": APP_NAME,
            "current_version": self.current_version,
            "github_repo": self.github_repo,
            "releases_url": self.releases_url,
            "status": status,
            "checked_at": saved.get("checked_at"),
            "message": saved.get("message")
            or "Clicca «Controlla su GitHub» per verificare se ci sono aggiornamenti online.",
            "update_available": update_available,
            "latest_version": latest_ver,
            "latest_release": saved.get("latest_release"),
            "remote_releases": saved.get("remote_releases") or [],
            "local_history": local_history,
            "protected_dirs": list(PROTECTED_USER_DIRS),
            "supports_in_app_update": platform.system() == "Windows",
        }

    async def check_for_updates(self, timeout_seconds: float = 10.0) -> dict[str, Any]:
        """Interroga GitHub Releases su richiesta esplicita dell'utente e salva lo stato in SQLite."""
        checked_at = _utc_now_iso()
        headers = {
            "Accept": "application/vnd.github+json",
            "User-Agent": f"AI-Chara-Play/{self.current_version}",
            "X-GitHub-Api-Version": "2022-11-28",
        }

        try:
            async with httpx.AsyncClient(timeout=timeout_seconds, follow_redirects=False) as client:
                resp = await client.get(self._api_releases_url(), headers=headers)
        except httpx.HTTPError:
            state = {
                "status": "network_error",
                "checked_at": checked_at,
                "message": "Impossibile contattare GitHub. Controlla la connessione Internet e riprova.",
                "update_available": False,
                "latest_version": self.current_version,
                "latest_release": None,
                "remote_releases": [],
            }
            self.db.set_meta_json(self.DB_STATE_KEY, state)
            return self.get_status()

        if resp.status_code in (401, 403, 404):
            state = {
                "status": "private_or_unavailable",
                "checked_at": checked_at,
                "message": (
                    f"La repository GitHub ({self.github_repo}) è attualmente privata o non accessibile "
                    "pubblicamente. Puoi comunque aggiornare in qualsiasi momento usando un pacchetto .zip locale."
                ),
                "update_available": False,
                "latest_version": self.current_version,
                "latest_release": None,
                "remote_releases": [],
            }
            self.db.set_meta_json(self.DB_STATE_KEY, state)
            return self.get_status()

        if resp.status_code != 200:
            state = {
                "status": "error",
                "checked_at": checked_at,
                "message": f"GitHub ha risposto con stato HTTP {resp.status_code}. Riprova più tardi.",
                "update_available": False,
                "latest_version": self.current_version,
                "latest_release": None,
                "remote_releases": [],
            }
            self.db.set_meta_json(self.DB_STATE_KEY, state)
            return self.get_status()

        try:
            payload = resp.json()
        except ValueError:
            payload = []

        if not isinstance(payload, list):
            payload = []

        releases = [
            rel
            for raw_item in payload
            if (rel := _normalize_github_release(raw_item, self.github_repo)) is not None
        ]

        if not releases:
            state = {
                "status": "no_releases",
                "checked_at": checked_at,
                "message": "Nessuna release pubblicata trovata al momento su GitHub.",
                "update_available": False,
                "latest_version": self.current_version,
                "latest_release": None,
                "remote_releases": [],
            }
            self.db.set_meta_json(self.DB_STATE_KEY, state)
            return self.get_status()

        # Preferisce le release stabili; se esistono solo pre-release usa la più recente
        stable = [r for r in releases if not r["is_prerelease"]]
        pool = stable if stable else releases
        valid_semver = [r for r in pool if parse_semver(r["version"]) is not None]
        if valid_semver:
            latest = max(valid_semver, key=lambda r: parse_semver(r["version"]) or (0, 0, 0, 0, ()))
        else:
            latest = pool[0]

        has_update = is_newer_version(latest["version"], self.current_version)
        if has_update:
            status = "update_available"
            message = (
                f"Nuova versione disponibile: v{latest['version']} "
                f"(attualmente installata: v{self.current_version})."
            )
        else:
            status = "up_to_date"
            message = f"AI Chara-Play è aggiornato all'ultima versione disponibile (v{self.current_version})."

        state = {
            "status": status,
            "checked_at": checked_at,
            "message": message,
            "update_available": has_update,
            "latest_version": latest["version"],
            "latest_release": latest,
            "remote_releases": releases,
        }
        self.db.set_meta_json(self.DB_STATE_KEY, state)
        return self.get_status()

    # ------------------------------------------------------------------
    # Aggiornamento Locale da file .zip
    # ------------------------------------------------------------------
    def inspect_local_zip(self, file_path: str) -> dict[str, Any]:
        return inspect_update_zip(Path(file_path), current_version=self.current_version)

    def stage_local_zip(self, file_path: str) -> tuple[Path, Path, dict[str, Any]]:
        work_dir = Path(tempfile.mkdtemp(prefix="aicp_update_local_"))
        stage_dir = work_dir / "stage"
        try:
            summary = extract_allowlisted_update_zip(Path(file_path), stage_dir)
            return work_dir, stage_dir, summary
        except Exception:
            shutil.rmtree(work_dir, ignore_errors=True)
            raise

    # ------------------------------------------------------------------
    # Aggiornamento Online da GitHub Releases (Download + SHA-256 + Staging)
    # ------------------------------------------------------------------
    def _find_release_by_tag(self, tag: str | None) -> dict[str, Any] | None:
        saved = self._load_saved_state()
        if not tag:
            latest = saved.get("latest_release")
            return latest if isinstance(latest, dict) else None
        for rel in saved.get("remote_releases") or []:
            if isinstance(rel, dict) and rel.get("tag") == tag:
                return rel
        latest = saved.get("latest_release")
        if isinstance(latest, dict) and latest.get("tag") == tag:
            return latest
        return None

    async def _download_github_asset_to_file(
        self,
        url: str,
        dest_file: Path,
        max_bytes: int,
        job: UpdateDownloadJob | None = None,
    ) -> None:
        """Scarica un asset GitHub seguendo al massimo 5 redirect solo verso host ufficiali."""
        if not _is_allowed_github_url(url, self.github_repo):
            raise ValueError("URL di download non appartenente alla repository GitHub ufficiale.")

        headers = {"User-Agent": f"AI-Chara-Play/{self.current_version}"}
        current_url = url
        async with httpx.AsyncClient(timeout=httpx.Timeout(20.0, read=120.0), follow_redirects=False) as client:
            for _ in range(5):
                async with client.stream("GET", current_url, headers=headers) as resp:
                    if resp.status_code in (301, 302, 303, 307, 308):
                        location = resp.headers.get("location", "")
                        if not _is_allowed_download_redirect(location):
                            raise ValueError("Redirect di download bloccato per sicurezza (host non autorizzato).")
                        current_url = location
                        continue
                    if resp.status_code != 200:
                        raise ValueError(f"Download fallito da GitHub (HTTP {resp.status_code}).")

                    total = int(resp.headers.get("content-length") or 0)
                    if total > max_bytes:
                        raise ValueError("Il file di aggiornamento supera il limite massimo consentito.")
                    if job is not None and total > 0:
                        job.total_mb = total / (1024 * 1024)

                    written = 0
                    with dest_file.open("wb") as out:
                        async for chunk in resp.aiter_bytes(chunk_size=128 * 1024):
                            written += len(chunk)
                            if written > max_bytes:
                                raise ValueError("Il file scaricato supera il limite massimo consentito.")
                            out.write(chunk)
                            if job is not None:
                                job.downloaded_mb = written / (1024 * 1024)
                                if total > 0:
                                    job.progress_percent = min(99.0, (written / total) * 100.0)
                    return
        raise ValueError("Troppi reindirizzamenti durante il download da GitHub.")

    def start_github_download(self, tag: str | None = None) -> UpdateDownloadJob:
        release = self._find_release_by_tag(tag)
        if not release:
            raise ValueError("Nessuna release GitHub disponibile in memoria. Clicca prima «Controlla su GitHub».")
        dl_url = str(release.get("download_url") or "")
        if not dl_url or not _is_allowed_github_url(dl_url, self.github_repo):
            raise ValueError("La release selezionata non contiene un pacchetto ZIP valido da scaricare.")

        job_id = f"upd_{uuid.uuid4().hex[:10]}"
        job = UpdateDownloadJob(
            job_id=job_id,
            tag=str(release.get("tag") or ""),
            version=str(release.get("version") or ""),
            total_mb=float(release.get("download_size_mb") or 0.0),
        )
        self._jobs[job_id] = job
        asyncio.create_task(self._run_github_download_job(job, release))
        return job

    async def _run_github_download_job(self, job: UpdateDownloadJob, release: dict[str, Any]) -> None:
        work_dir = Path(tempfile.mkdtemp(prefix="aicp_update_gh_"))
        zip_path = work_dir / "release.zip"
        sha_path = work_dir / "release.sha256"
        stage_dir = work_dir / "stage"
        try:
            job.status = "downloading"
            job.message = f"Scaricamento AI Chara-Play v{job.version} da GitHub Releases..."
            await self._download_github_asset_to_file(
                str(release["download_url"]),
                zip_path,
                max_bytes=MAX_UPDATE_ZIP_BYTES,
                job=job,
            )

            job.status = "verifying"
            job.progress_percent = 99.0
            job.message = "Verifica integrità SHA-256 e controllo sicurezza del pacchetto..."

            sha_url = str(release.get("sha256_url") or "")
            if not sha_url or not _is_allowed_github_url(sha_url, self.github_repo):
                raise ValueError(
                    "Verifica integrità SHA-256 obbligatoria: la GitHub Release non contiene il file .sha256 ufficiale."
                )

            await self._download_github_asset_to_file(
                sha_url,
                sha_path,
                max_bytes=64 * 1024,
                job=None,
            )
            expected_sha = parse_sha256_text(
                sha_path.read_text(encoding="utf-8", errors="replace"),
                expected_filename=str(release.get("download_name") or ""),
            )
            actual_sha = compute_sha256(zip_path)
            if not expected_sha or expected_sha != actual_sha:
                raise ValueError(
                    "Verifica integrità SHA-256 fallita: il pacchetto scaricato non corrisponde al checksum ufficiale."
                )
            job.sha256_verified = True

            summary = await asyncio.to_thread(extract_allowlisted_update_zip, zip_path, stage_dir)
            job.work_dir = str(work_dir)
            job.stage_dir = str(stage_dir)
            job.inspection = summary
            job.progress_percent = 100.0
            job.status = "ready"
            job.message = (
                f"Pacchetto v{summary['version']} verificato e pronto per l'installazione"
                + (" (SHA-256 confermato)." if job.sha256_verified else ".")
            )
        except Exception as exc:
            shutil.rmtree(work_dir, ignore_errors=True)
            job.status = "error"
            job.error = str(exc)
            job.message = f"Aggiornamento non riuscito: {exc}"

    def get_download_job(self, job_id: str) -> UpdateDownloadJob | None:
        return self._jobs.get(job_id)

    def launch_staged_update(
        self,
        *,
        work_dir: Path,
        stage_dir: Path,
        relaunch: bool = True,
        dry_run: bool = False,
    ) -> dict[str, Any]:
        """Avvia l'helper PowerShell separato che applica l'aggiornamento appena il processo esce."""
        if platform.system() != "Windows":
            raise ValueError("L'installazione automatica in-place è supportata su Windows.")
        script_path, manifest_path = prepare_update_helper(
            app_root=self.root_dir,
            stage_dir=stage_dir,
            work_dir=work_dir,
            current_pid=os.getpid(),
            relaunch=relaunch,
        )
        if not dry_run:
            creation_flags = getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(
                subprocess, "DETACHED_PROCESS", 0
            )
            subprocess.Popen(
                [
                    "powershell",
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(script_path),
                    "-ManifestPath",
                    str(manifest_path),
                ],
                cwd=str(work_dir),
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=creation_flags,
            )
        return {
            "script_path": str(script_path),
            "manifest_path": str(manifest_path),
        }
