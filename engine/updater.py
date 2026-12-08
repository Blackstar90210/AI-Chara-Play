"""Rilevamento nuove versioni da GitHub Releases e cronologia locale degli aggiornamenti."""

from __future__ import annotations

import posixpath
import re
from datetime import datetime, timezone
from pathlib import Path
from typing import Any
from urllib.parse import urlsplit

import httpx

from engine import APP_NAME, APP_VERSION, GITHUB_RELEASES_URL, GITHUB_REPO
from engine.database import Database


_SEMVER_RE = re.compile(
    r"^v?(?P<major>\d+)\.(?P<minor>\d+)\.(?P<patch>\d+)(?:-(?P<pre>[0-9A-Za-z.-]+))?$"
)
_CHANGELOG_HEADER_RE = re.compile(
    r"^##\s+\[(?P<version>[^\]]+)\]\s*-\s*(?P<date>.+?)\s*$"
)
_PRE_ORDER = {"alpha": 1, "beta": 2, "rc": 3}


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


def _is_allowed_github_url(url: str, repo: str) -> bool:
    """Consente solo link HTTPS ufficiali verso la repository GitHub configurata (anti path-traversal)."""
    if not url or not isinstance(url, str):
        return False
    if "\\" in url or any(ord(ch) < 32 or ch.isspace() for ch in url):
        return False
    parsed = urlsplit(url)
    if parsed.scheme != "https" or parsed.netloc.lower() != "github.com":
        return False
    raw_segments = parsed.path.split("/")
    if any(seg in ("..", ".") for seg in raw_segments):
        return False
    normalized = posixpath.normpath(parsed.path)
    expected_prefix = f"/{repo}/"
    return normalized == f"/{repo}" or normalized.startswith(expected_prefix)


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
    assets = item.get("assets") or []
    for asset in assets:
        if not isinstance(asset, dict):
            continue
        name = str(asset.get("name") or "")
        url = str(asset.get("browser_download_url") or "")
        if name.lower().endswith(".zip") and _is_allowed_github_url(url, repo):
            download_url = url
            download_name = name
            size_bytes = asset.get("size")
            if isinstance(size_bytes, (int, float)) and size_bytes > 0:
                download_size_mb = round(size_bytes / (1024 * 1024), 2)
            break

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
    }


class UpdateManager:
    """Gestisce verifica versioni su GitHub Releases e storico locale senza telemetria."""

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

    def _api_releases_url(self) -> str:
        return f"https://api.github.com/repos/{self.github_repo}/releases?per_page=15"

    def _load_saved_state(self) -> dict[str, Any]:
        saved = self.db.get_meta_json(self.DB_STATE_KEY, default=None)
        if isinstance(saved, dict):
            return saved
        return {
            "status": "never_checked",
            "checked_at": None,
            "message": "Nessun controllo effettuato. Clicca «Controlla nuove versioni» per verificare su GitHub Releases.",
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
            or "Clicca «Controlla nuove versioni» per verificare se ci sono aggiornamenti su GitHub.",
            "update_available": update_available,
            "latest_version": latest_ver,
            "latest_release": saved.get("latest_release"),
            "remote_releases": saved.get("remote_releases") or [],
            "local_history": local_history,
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
                    "pubblicamente. Il rilevamento automatico degli aggiornamenti si attiverà non appena "
                    "le GitHub Releases saranno rese pubbliche."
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
