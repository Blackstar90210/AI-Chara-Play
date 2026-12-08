"""Server locale FastAPI di AI Chara-Play (allinea tutti gli endpoint di CONTRATTO_API.md)."""

from __future__ import annotations

import asyncio
import json
import os
import platform
import shutil
import subprocess
import time
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Any, AsyncIterator
from urllib.parse import urlsplit

from fastapi import FastAPI, Query, Request, Response
from fastapi.responses import HTMLResponse, JSONResponse, PlainTextResponse, StreamingResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, Field

from engine import APP_NAME, APP_VERSION
from engine.config import EngineConfig, detect_hardware_profile, detect_lan_ip
from engine.database import Database
from engine.exporters import export_story
from engine.lan_auth import (
    SESSION_COOKIE_NAME,
    SESSION_TTL_SECONDS,
    LanAuthManager,
    is_loopback_ip,
    is_private_lan_ip,
)
from engine.llama_orchestrator import DualAIOrchestrator
from engine.model_manager import ModelManager
from engine.prompt_builder import build_actor_prompt
from engine.runtime_manager import RuntimeManager
from engine.updater import UpdateManager


def _api_error(status_code: int, code: str, message: str, details: dict[str, Any] | None = None) -> JSONResponse:
    return JSONResponse(
        status_code=status_code,
        content={"error": {"code": code, "message": message, "details": details or {}}},
    )


def _sse_event(event_name: str, data: dict[str, Any]) -> str:
    return f"event: {event_name}\ndata: {json.dumps(data, ensure_ascii=False)}\n\n"


# ----------------------------------------------------------------------
# Modelli Pydantic (validazione pulita degli input API)
# ----------------------------------------------------------------------
class DirectorToggleBody(BaseModel):
    enabled: bool


class PreferencesPatchBody(BaseModel):
    theme: str | None = None
    font_family: str | None = None
    font_size_px: int | None = Field(default=None, ge=12, le=28)
    line_height: float | None = Field(default=None, ge=1.2, le=2.4)


class RemoteToggleBody(BaseModel):
    enabled: bool


class RemotePinRegenBody(BaseModel):
    custom_pin: str | None = None
    revoke_existing: bool = True


class RemoteAuthBody(BaseModel):
    pin: str
    device_label: str | None = "Smartphone Wi-Fi"


class ModelDownloadBody(BaseModel):
    model_id: str


class ModelImportBody(BaseModel):
    file_path: str
    role: str
    display_name: str | None = None


class ModelActivateBody(BaseModel):
    model_id: str
    role: str


class RuntimeInstallBody(BaseModel):
    include_cuda: bool = True
    include_cpu: bool = True


class PersonaBody(BaseModel):
    name: str = Field(min_length=1, max_length=120)
    role_summary: str = ""
    appearance: str = ""
    notes: str = ""
    avatar_accent: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")
    is_default: bool = False


class CharacterBody(BaseModel):
    name: str = Field(min_length=1, max_length=120)
    subtitle: str = ""
    appearance: str = ""
    personality: str = ""
    speech_style: str = ""
    boundaries: str = ""
    opening_message: str = ""
    avatar_accent: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")
    tags: list[str] = Field(default_factory=list)


class ScenarioBody(BaseModel):
    title: str = Field(min_length=1, max_length=160)
    setting: str = ""
    atmosphere: str = ""
    opening_premise: str = ""
    default_style: str = "gotico"
    default_explicit: bool = False
    recommended_character_ids: list[str] = Field(default_factory=list)


class StoryCreateBody(BaseModel):
    title: str = ""
    scenario_id: str | None = None
    user_persona_id: str | None = None
    active_character_ids: list[str] = Field(default_factory=list)


class StorySettingsPatchBody(BaseModel):
    title: str | None = None
    user_persona_id: str | None = None
    active_character_ids: list[str] | None = None
    explicit_mode: bool | None = None
    literary_style: str | None = None
    custom_style_prompt: str | None = None
    pov: str | None = None
    response_length: str | None = None
    creativity: str | None = None
    director_enabled: bool | None = None


class MessageSendBody(BaseModel):
    content: str = Field(min_length=1)
    user_persona_id: str | None = None
    target_character_id: str | None = None


class MessageEditBody(BaseModel):
    content: str = Field(min_length=1)


class StoryRewindBody(BaseModel):
    to_message_id: str


class MemoryUpdateBody(BaseModel):
    summary: str = ""
    director_notes: str = ""
    locked_by_user: bool | None = None


class LorebookBody(BaseModel):
    title: str = Field(min_length=1, max_length=160)
    keywords: list[str] = Field(default_factory=list)
    content: str = ""
    enabled: bool = True
    always_active: bool = False


class UpdateZipBody(BaseModel):
    file_path: str = Field(min_length=1, max_length=1024)


class UpdateDownloadGithubBody(BaseModel):
    tag: str | None = Field(default=None, max_length=64)


class UpdateApplyGithubBody(BaseModel):
    job_id: str = Field(min_length=1, max_length=64)


def _client_ip(request: Request) -> str:
    return request.client.host if request.client else "127.0.0.1"


def _is_allowed_host_header(host_header: str, lan_ip: str) -> bool:
    """Protegge da DNS Rebinding accettando solo host loopback o IP LAN privato."""
    raw = (host_header or "").strip()
    if not raw:
        return False
    try:
        parsed = urlsplit(f"http://{raw}")
        hostname = (parsed.hostname or "").strip().lower()
    except ValueError:
        return False
    if not hostname:
        return False
    if hostname in ("localhost", "127.0.0.1", "::1", (lan_ip or "").strip().lower()):
        return True
    if is_loopback_ip(hostname) or is_private_lan_ip(hostname):
        return True
    if hostname == "testserver" and "PYTEST_CURRENT_TEST" in os.environ:
        return True
    return False


def create_app(
    config: EngineConfig | None = None,
    seed_demo: bool = True,
) -> FastAPI:
    """Factory dell'applicazione FastAPI (comoda anche per test isolati con DB temporaneo)."""
    cfg = config or EngineConfig()
    cfg.ensure_directories()

    db = Database(cfg.db_path, seed_demo=seed_demo)
    models = ModelManager(cfg.models_dir, db)
    orchestrator = DualAIOrchestrator(cfg, db)
    runtime_mgr = RuntimeManager(cfg.runtime_dir, on_installed_callback=orchestrator._sync_initial_metadata)
    updater = UpdateManager(cfg.root_dir, db)
    lan_auth = LanAuthManager(lan_ip=detect_lan_ip(), port=cfg.app_port)

    @asynccontextmanager
    async def lifespan(_app: FastAPI) -> AsyncIterator[None]:
        models.scan_models_directory()
        try:
            yield
        finally:
            orchestrator.shutdown_sync()

    app = FastAPI(
        title=f"{APP_NAME} Local Engine",
        version=APP_VERSION,
        lifespan=lifespan,
    )

    # Espone i componenti su app.state per test e diagnostica pulita
    app.state.config = cfg
    app.state.db = db
    app.state.models = models
    app.state.orchestrator = orchestrator
    app.state.runtime = runtime_mgr
    app.state.updater = updater
    app.state.lan_auth = lan_auth

    # ------------------------------------------------------------------
    # Middleware di sicurezza LAN (RFC 1918 + PIN + Security Headers / CSP)
    # ------------------------------------------------------------------
    LOCALHOST_ONLY_PREFIXES = (
        "/api/v1/remote/config",
        "/api/v1/remote/toggle",
        "/api/v1/remote/pin/regenerate",
        "/api/v1/runtime/install",
        "/api/v1/models/browse",
        "/api/v1/models/import",
        "/api/v1/updates/check",
        "/api/v1/updates/browse",
        "/api/v1/updates/inspect-zip",
        "/api/v1/updates/apply-local",
        "/api/v1/updates/download-github",
        "/api/v1/updates/apply-github",
        "/api/v1/updates/jobs/",
    )

    def _apply_security_headers(resp: Response) -> Response:
        resp.headers["X-Content-Type-Options"] = "nosniff"
        resp.headers["X-Frame-Options"] = "DENY"
        resp.headers["Referrer-Policy"] = "no-referrer"
        resp.headers["Content-Security-Policy"] = (
            "default-src 'self'; "
            "script-src 'self'; "
            "style-src 'self' 'unsafe-inline'; "
            "img-src 'self' data:; "
            "connect-src 'self'; "
            "font-src 'self'; "
            "object-src 'none'; "
            "base-uri 'self'; "
            "frame-ancestors 'none'"
        )
        return resp

    @app.middleware("http")
    async def lan_security_middleware(request: Request, call_next: Any) -> Response:
        path = request.url.path
        client_ip = _client_ip(request)
        is_local = is_loopback_ip(client_ip)

        # 1. Blocca SEMPRE IP pubblici esterni (anche su file statici)
        if not is_local and not is_private_lan_ip(client_ip):
            if path.startswith("/api/v1/"):
                return _apply_security_headers(
                    _api_error(403, "LAN_DISABLED", "Accesso consentito esclusivamente nella rete Wi-Fi locale.")
                )
            return _apply_security_headers(
                HTMLResponse("<h1>Accesso negato</h1><p>AI Chara-Play funziona solo sulla rete locale.</p>", status_code=403)
            )

        # 1b. Protezione DNS Rebinding: accetta solo Host locale o IP LAN privato
        host_header = request.headers.get("host", "")
        if host_header and not _is_allowed_host_header(host_header, lan_auth.lan_ip):
            if path.startswith("/api/v1/"):
                return _apply_security_headers(
                    _api_error(403, "INVALID_HOST", "Intestazione Host non autorizzata.")
                )
            return _apply_security_headers(
                HTMLResponse("<h1>Host non autorizzato</h1>", status_code=403)
            )

        # 2. Se l'accesso Smartphone LAN è spento, blocca QUALSIASI richiesta non-localhost (anche /)
        if not is_local and not lan_auth.enabled:
            if path.startswith("/api/v1/"):
                return _apply_security_headers(
                    _api_error(403, "LAN_DISABLED", "L'accesso da smartphone è disattivato sul PC.")
                )
            return _apply_security_headers(
                HTMLResponse(
                    "<!DOCTYPE html><html lang='it'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>AI Chara-Play</title>"
                    "<style>body{font-family:sans-serif;background:#121114;color:#ece7df;display:grid;place-items:center;min-height:100vh;margin:0;padding:20px;text-align:center;}div{max-width:380px;background:#1b191f;border:1px solid #332e38;border-radius:14px;padding:24px;}</style>"
                    "</head><body><div><h2>Accesso Smartphone disattivato</h2><p>Apri <strong>AI Chara-Play</strong> sul PC, clicca <strong>Collega Smartphone</strong> e attiva l'interruttore Wi-Fi locale.</p></div></body></html>",
                    status_code=403,
                )
            )

        if not path.startswith("/api/v1/"):
            return _apply_security_headers(await call_next(request))

        # 3. Protezione anti-CSRF / Cross-Origin su richieste mutanti e richieste cross-site
        sec_fetch_site = (request.headers.get("sec-fetch-site") or "").strip().lower()
        if sec_fetch_site == "cross-site":
            return _apply_security_headers(
                _api_error(
                    403,
                    "CROSS_ORIGIN_BLOCKED",
                    "Richiesta bloccata per sicurezza: contesto cross-site non autorizzato.",
                )
            )
        if request.method in ("POST", "PUT", "PATCH", "DELETE"):
            origin = request.headers.get("origin")
            host = request.headers.get("host")
            if origin and host and origin not in (f"http://{host}", f"https://{host}"):
                return _apply_security_headers(
                    _api_error(
                        403,
                        "CROSS_ORIGIN_BLOCKED",
                        "Richiesta bloccata per sicurezza: origine esterna non autorizzata.",
                    )
                )

        # Endpoint pubblici per lo sblocco PIN dallo smartphone su LAN autorizzata
        if path in ("/api/v1/remote/auth", "/api/v1/remote/logout"):
            return _apply_security_headers(await call_next(request))

        # Endpoint sensibili riservati ESCLUSIVAMENTE al PC locale (localhost)
        is_model_delete = request.method == "DELETE" and path.startswith("/api/v1/models/")
        if is_model_delete or any(path.startswith(prefix) for prefix in LOCALHOST_ONLY_PREFIXES):
            if not is_local:
                return _apply_security_headers(
                    _api_error(
                        403,
                        "LOCALHOST_ONLY",
                        "Questa operazione è consentita solo dal computer principale.",
                    )
                )
            return _apply_security_headers(await call_next(request))

        token = request.cookies.get(SESSION_COOKIE_NAME) or request.headers.get("X-PM-Session")
        ok, err_code, http_status = lan_auth.is_request_authorized(client_ip, token)
        if not ok:
            msg = (
                "L'accesso da smartphone è disattivato sul PC."
                if err_code == "LAN_DISABLED"
                else "Inserisci il PIN mostrato sul PC per accedere da smartphone."
            )
            return _apply_security_headers(_api_error(http_status, err_code or "PIN_REQUIRED", msg))
        return _apply_security_headers(await call_next(request))

    # ------------------------------------------------------------------
    # 4.1 Sistema, Bootstrap & Stato Doppia AI (VRAM + RAM)
    # ------------------------------------------------------------------
    @app.get("/api/v1/bootstrap")
    async def get_bootstrap(request: Request) -> dict[str, Any]:
        """Caricamento iniziale completo in una sola chiamata HTTP (con remote solo su localhost)."""
        hw = detect_hardware_profile()
        ai = orchestrator.get_status_dict()
        client_is_local = is_loopback_ip(_client_ip(request))
        return {
            "system": {
                "app_name": APP_NAME,
                "app_version": APP_VERSION,
                "mode": "live",
                "hardware_profile": hw,
                "actor": ai["actor"],
                "director": ai["director"],
                "remote_access": {
                    "enabled": lan_auth.enabled,
                    "lan_url": lan_auth.lan_url,
                    "active_devices": lan_auth.active_session_count(),
                },
            },
            "is_localhost": client_is_local,
            "preferences": db.get_preferences(),
            "personas": db.list_personas(),
            "characters": db.list_characters(),
            "scenarios": db.list_scenarios(),
            "stories": db.list_stories(),
            "models": models.get_catalog_view(),
            "runtime": runtime_mgr.get_status(),
            "updates": updater.get_status(),
            "remote": lan_auth.get_localhost_config() if client_is_local else None,
        }

    @app.get("/api/v1/system/status")
    async def get_system_status() -> dict[str, Any]:
        hw = detect_hardware_profile()
        ai = orchestrator.get_status_dict()
        return {
            "app_name": APP_NAME,
            "app_version": APP_VERSION,
            "mode": "live",
            "hardware_profile": hw,
            "actor": ai["actor"],
            "director": ai["director"],
            "remote_access": {
                "enabled": lan_auth.enabled,
                "lan_url": lan_auth.lan_url,
                "active_devices": lan_auth.active_session_count(),
            },
        }

    # ------------------------------------------------------------------
    # 4.1b Aggiornamenti e Cronologia Releases (GitHub Releases + ZIP locale)
    # ------------------------------------------------------------------
    app.state.update_applying = False
    update_apply_lock = asyncio.Lock()

    async def _schedule_clean_shutdown() -> None:
        await asyncio.sleep(0.75)
        orchestrator.shutdown_sync()
        shutdown_cb = getattr(app.state, "request_shutdown", None)
        if callable(shutdown_cb):
            shutdown_cb()

    @app.get("/api/v1/updates/status")
    async def get_updates_status() -> dict[str, Any]:
        """Restituisce stato aggiornamenti salvato in locale e cronologia versioni."""
        return updater.get_status()

    @app.post("/api/v1/updates/check")
    async def post_updates_check() -> dict[str, Any]:
        """Controlla su richiesta esplicita dell'utente se esistono nuove GitHub Releases."""
        return await updater.check_for_updates()

    @app.post("/api/v1/updates/browse")
    async def post_updates_browse() -> Response:
        """Apre il selettore file nativo Windows per scegliere un pacchetto aggiornamento .zip (solo localhost)."""
        if platform.system() != "Windows":
            return _api_error(400, "UNSUPPORTED_OS", "Selettore file nativo disponibile su Windows.")
        ps_cmd = (
            "Add-Type -AssemblyName System.Windows.Forms; "
            "$dlg = New-Object System.Windows.Forms.OpenFileDialog; "
            "$dlg.Title = 'Seleziona un pacchetto aggiornamento AI Chara-Play (.zip)'; "
            "$dlg.Filter = 'Pacchetto aggiornamento (*.zip)|*.zip'; "
            "if ($dlg.ShowDialog() -eq 'OK') { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dlg.FileName }"
        )
        try:
            proc = await asyncio.to_thread(
                subprocess.run,
                ["powershell", "-NoProfile", "-STA", "-Command", ps_cmd],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
            )
            chosen = (proc.stdout or "").strip()
            if not chosen:
                return JSONResponse({"cancelled": True, "file_path": None})
            return JSONResponse({"cancelled": False, "file_path": chosen})
        except Exception:
            return _api_error(500, "DIALOG_ERROR", "Impossibile aprire la finestra di selezione file su Windows.")

    @app.post("/api/v1/updates/inspect-zip")
    async def post_updates_inspect_zip(body: UpdateZipBody) -> Response:
        """Valida in sicurezza un pacchetto .zip locale prima di confermare l'aggiornamento."""
        try:
            summary = await asyncio.to_thread(updater.inspect_local_zip, body.file_path)
            return JSONResponse(summary)
        except ValueError as exc:
            return _api_error(400, "INVALID_UPDATE_ZIP", str(exc))
        except Exception:
            return _api_error(500, "UPDATE_INSPECT_ERROR", "Impossibile analizzare il pacchetto ZIP selezionato.")

    @app.post("/api/v1/updates/apply-local")
    async def post_updates_apply_local(body: UpdateZipBody) -> Response:
        """Estrae in staging un pacchetto .zip locale validato, avvia l'updater e riavvia l'app."""
        async with update_apply_lock:
            if app.state.update_applying:
                return _api_error(409, "UPDATE_IN_PROGRESS", "Un aggiornamento è già in fase di applicazione.")
            app.state.update_applying = True

        work_dir: Path | None = None
        try:
            work_dir, stage_dir, summary = await asyncio.to_thread(updater.stage_local_zip, body.file_path)
            orchestrator.shutdown_sync()
            updater.launch_staged_update(work_dir=work_dir, stage_dir=stage_dir, relaunch=True)
            asyncio.create_task(_schedule_clean_shutdown())
            return JSONResponse(
                status_code=202,
                content={
                    "status": "applying",
                    "target_version": summary["version"],
                    "message": (
                        f"Aggiornamento alla versione v{summary['version']} avviato. "
                        "AI Chara-Play si chiuderà tra un istante e si riavvierà automaticamente. "
                        "Storie, personaggi, modelli AI e motore restano intatti."
                    ),
                },
            )
        except ValueError as exc:
            if work_dir is not None:
                shutil.rmtree(work_dir, ignore_errors=True)
            app.state.update_applying = False
            return _api_error(400, "INVALID_UPDATE_ZIP", str(exc))
        except Exception:
            if work_dir is not None:
                shutil.rmtree(work_dir, ignore_errors=True)
            app.state.update_applying = False
            return _api_error(500, "UPDATE_APPLY_ERROR", "Impossibile avviare l'aggiornamento locale.")

    @app.post("/api/v1/updates/download-github")
    async def post_updates_download_github(body: UpdateDownloadGithubBody) -> Response:
        """Avvia download e verifica SHA-256 della GitHub Release selezionata (solo localhost)."""
        try:
            job = updater.start_github_download(tag=body.tag)
            return JSONResponse(status_code=202, content=job.to_event())
        except ValueError as exc:
            return _api_error(400, "UPDATE_DOWNLOAD_ERROR", str(exc))

    @app.get("/api/v1/updates/jobs/{job_id}/stream")
    async def stream_update_job(job_id: str) -> Response:
        job = updater.get_download_job(job_id)
        if not job:
            return _api_error(404, "NOT_FOUND", "Operazione di aggiornamento non trovata.")

        async def event_gen() -> AsyncIterator[str]:
            while True:
                payload = job.to_event()
                if job.status == "ready":
                    yield _sse_event("done", payload)
                    break
                if job.status == "error":
                    yield _sse_event("error", payload)
                    break
                yield _sse_event("progress", payload)
                await asyncio.sleep(0.25)

        return StreamingResponse(event_gen(), media_type="text/event-stream")

    @app.delete("/api/v1/updates/jobs/{job_id}")
    async def delete_update_job(job_id: str) -> JSONResponse:
        """Annulla un pacchetto scaricato in attesa e rimuove i file temporanei."""
        cancelled = updater.cancel_download_job(job_id)
        return JSONResponse({"cancelled": cancelled, "job_id": job_id})

    @app.post("/api/v1/updates/apply-github")
    async def post_updates_apply_github(body: UpdateApplyGithubBody) -> Response:
        """Applica una GitHub Release già scaricata e verificata via SHA-256, poi riavvia l'app."""
        async with update_apply_lock:
            if app.state.update_applying:
                return _api_error(409, "UPDATE_IN_PROGRESS", "Un aggiornamento è già in fase di applicazione.")
            job = updater.get_download_job(body.job_id)
            if not job or job.status != "ready" or not job.work_dir or not job.stage_dir:
                return _api_error(400, "UPDATE_NOT_READY", "Il pacchetto da GitHub non è pronto o non è stato verificato.")
            app.state.update_applying = True

        try:
            orchestrator.shutdown_sync()
            updater.launch_staged_update(
                work_dir=Path(job.work_dir),
                stage_dir=Path(job.stage_dir),
                relaunch=True,
            )
            asyncio.create_task(_schedule_clean_shutdown())
            return JSONResponse(
                status_code=202,
                content={
                    "status": "applying",
                    "target_version": job.version,
                    "sha256_verified": job.sha256_verified,
                    "message": (
                        f"Aggiornamento da GitHub alla versione v{job.version} avviato. "
                        "AI Chara-Play si chiuderà tra un istante e si riavvierà automaticamente."
                    ),
                },
            )
        except Exception:
            app.state.update_applying = False
            return _api_error(500, "UPDATE_APPLY_ERROR", "Impossibile applicare l'aggiornamento GitHub.")

    @app.patch("/api/v1/system/director")
    async def toggle_director(body: DirectorToggleBody) -> dict[str, Any]:
        db.set_director_enabled(body.enabled)
        if body.enabled:
            await orchestrator.start_role("director")
        else:
            orchestrator.stop_role("director")
            orchestrator.director.status = "disabled"
            orchestrator.director.status_message = "AI Regista disattivata dall'utente."
        return orchestrator.get_status_dict()["director"]

    @app.get("/api/v1/system/preferences")
    async def get_preferences() -> dict[str, Any]:
        return db.get_preferences()

    @app.patch("/api/v1/system/preferences")
    async def patch_preferences(body: PreferencesPatchBody) -> dict[str, Any]:
        return db.update_preferences(body.model_dump(exclude_none=True))

    # ------------------------------------------------------------------
    # 4.2 Accesso Smartphone (QR Code + PIN)
    # ------------------------------------------------------------------
    @app.get("/api/v1/remote/config")
    async def get_remote_config() -> dict[str, Any]:
        return lan_auth.get_localhost_config()

    @app.post("/api/v1/remote/toggle")
    async def post_remote_toggle(body: RemoteToggleBody) -> dict[str, Any]:
        lan_auth.set_enabled(body.enabled)
        return lan_auth.get_localhost_config()

    @app.post("/api/v1/remote/pin/regenerate")
    async def post_remote_pin_regen(body: RemotePinRegenBody) -> Response:
        try:
            lan_auth.regenerate_pin(
                custom_pin=body.custom_pin, revoke_existing=body.revoke_existing
            )
        except ValueError as exc:
            return _api_error(400, "VALIDATION_ERROR", str(exc))
        return JSONResponse(lan_auth.get_localhost_config())

    @app.post("/api/v1/remote/auth")
    async def post_remote_auth(request: Request, body: RemoteAuthBody) -> Response:
        token, err_code, status = lan_auth.verify_pin_and_issue_token(
            _client_ip(request), body.pin
        )
        if err_code or not token:
            messages = {
                "LAN_DISABLED": "L'accesso da smartphone è attualmente disattivato sul PC.",
                "PIN_RATE_LIMITED": "Troppi tentativi errati di PIN. Attendi 60 secondi prima di riprovare.",
                "PIN_REQUIRED": "PIN non corretto. Controlla il codice mostrato sul computer.",
            }
            return _api_error(status, err_code or "PIN_REQUIRED", messages.get(err_code or "", "Accesso negato."))

        resp = JSONResponse({"authenticated": True, "expires_in_hours": SESSION_TTL_SECONDS // 3600})
        resp.set_cookie(
            key=SESSION_COOKIE_NAME,
            value=token,
            max_age=SESSION_TTL_SECONDS,
            httponly=True,
            samesite="strict",
        )
        return resp

    @app.post("/api/v1/remote/logout")
    async def post_remote_logout(request: Request) -> Response:
        token = request.cookies.get(SESSION_COOKIE_NAME) or request.headers.get("X-PM-Session")
        lan_auth.revoke_token(token)
        resp = JSONResponse({"logged_out": True})
        resp.delete_cookie(SESSION_COOKIE_NAME)
        return resp

    # ------------------------------------------------------------------
    # 4.3 Gestore Modelli AI (.gguf)
    # ------------------------------------------------------------------
    @app.get("/api/v1/models/catalog")
    async def get_models_catalog() -> list[dict[str, Any]]:
        return models.get_catalog_view()

    @app.get("/api/v1/models/installed")
    async def get_models_installed() -> list[dict[str, Any]]:
        models.scan_models_directory()
        return db.list_installed_models()

    @app.post("/api/v1/models/download")
    async def post_models_download(body: ModelDownloadBody) -> Response:
        try:
            job = models.start_download(body.model_id)
        except KeyError as exc:
            return _api_error(404, "NOT_FOUND", str(exc))
        except OSError as exc:
            if "INSUFFICIENT_DISK_SPACE" in str(exc):
                return _api_error(
                    507,
                    "INSUFFICIENT_DISK_SPACE",
                    "Spazio su disco insufficiente per scaricare il modello scelto.",
                )
            return _api_error(500, "DOWNLOAD_ERROR", f"Impossibile avviare il download: {exc}")

        return JSONResponse(
            status_code=202,
            content={
                "job_id": job.job_id,
                "model_id": job.model_id,
                "total_bytes": job.total_bytes,
            },
        )

    @app.get("/api/v1/models/download/{job_id}/stream")
    async def stream_model_download(job_id: str) -> StreamingResponse:
        async def event_gen() -> AsyncIterator[str]:
            async for item in models.stream_download_progress(job_id):
                yield _sse_event(item["event"], item["data"])

        return StreamingResponse(event_gen(), media_type="text/event-stream")

    @app.post("/api/v1/models/import")
    async def post_models_import(body: ModelImportBody) -> Response:
        try:
            imported = models.import_local_model(body.file_path, body.role, body.display_name)
        except FileNotFoundError as exc:
            return _api_error(404, "NOT_FOUND", str(exc))
        except ValueError as exc:
            return _api_error(400, "VALIDATION_ERROR", str(exc))
        return JSONResponse(status_code=201, content=imported)

    @app.post("/api/v1/models/browse")
    async def post_models_browse() -> Response:
        """Apre il selettore file nativo Windows per scegliere un file .gguf (solo localhost)."""
        if platform.system() != "Windows":
            return _api_error(400, "UNSUPPORTED_OS", "Selettore file nativo disponibile su Windows.")
        ps_cmd = (
            "Add-Type -AssemblyName System.Windows.Forms; "
            "$dlg = New-Object System.Windows.Forms.OpenFileDialog; "
            "$dlg.Title = 'Seleziona un modello AI (.gguf)'; "
            "$dlg.Filter = 'Modelli GGUF (*.gguf)|*.gguf'; "
            "if ($dlg.ShowDialog() -eq 'OK') { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dlg.FileName }"
        )
        try:
            proc = await asyncio.to_thread(
                subprocess.run,
                ["powershell", "-NoProfile", "-STA", "-Command", ps_cmd],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
            )
            chosen = (proc.stdout or "").strip()
            if not chosen:
                return JSONResponse({"cancelled": True, "file_path": None})
            return JSONResponse({"cancelled": False, "file_path": chosen})
        except Exception as exc:
            return _api_error(500, "DIALOG_ERROR", f"Impossibile aprire la finestra di selezione file: {exc}")

    # ------------------------------------------------------------------
    # 4.3b Gestione Runtime binario llama-server (CUDA + CPU)
    # ------------------------------------------------------------------
    @app.get("/api/v1/runtime/status")
    async def get_runtime_status() -> dict[str, Any]:
        return runtime_mgr.get_status()

    @app.post("/api/v1/runtime/install")
    async def post_runtime_install(body: RuntimeInstallBody) -> JSONResponse:
        job = runtime_mgr.start_install(include_cuda=body.include_cuda, include_cpu=body.include_cpu)
        return JSONResponse(
            status_code=202,
            content={"job_id": job.job_id, "status": job.status, "message": job.step_message},
        )

    @app.get("/api/v1/runtime/install/{job_id}/stream")
    async def stream_runtime_install(job_id: str) -> StreamingResponse:
        async def event_gen() -> AsyncIterator[str]:
            async for item in runtime_mgr.stream_install_progress(job_id):
                yield _sse_event(item["event"], item["data"])

        return StreamingResponse(event_gen(), media_type="text/event-stream")

    @app.post("/api/v1/models/activate")
    async def post_models_activate(body: ModelActivateBody) -> Response:
        if body.role not in ("actor", "director"):
            return _api_error(400, "VALIDATION_ERROR", "Ruolo modello non valido (usa 'actor' o 'director').")
        activated = db.set_active_model(body.model_id, body.role)
        if not activated:
            return _api_error(404, "NOT_FOUND", "Modello non installato per questo ruolo.")
        inst = await orchestrator.start_role(body.role)
        return JSONResponse(
            {
                "model": activated,
                "instance_status": inst.status,
                "status_message": inst.status_message,
            }
        )

    @app.delete("/api/v1/models/{model_id}")
    async def delete_installed_model(model_id: str) -> Response:
        existing = db.get_installed_model(model_id)
        if not existing:
            return _api_error(404, "NOT_FOUND", "Modello non trovato tra quelli installati.")

        # Se era il modello attivo, ferma prima il processo llama-server per rilasciare il file su Windows
        if existing["is_active"]:
            orchestrator.stop_role(existing["role"])

        try:
            result = models.delete_model(model_id)
        except RuntimeError as exc:
            if "DOWNLOAD_IN_PROGRESS" in str(exc):
                return _api_error(409, "DOWNLOAD_IN_PROGRESS", "Impossibile eliminare mentre il download è in corso.")
            return _api_error(500, "DELETE_ERROR", str(exc))
        except KeyError as exc:
            return _api_error(404, "NOT_FOUND", str(exc))
        except OSError as exc:
            return _api_error(500, "DELETE_ERROR", f"Impossibile eliminare il file del modello: {exc}")

        orchestrator._sync_initial_metadata()
        return JSONResponse(result)

    # ------------------------------------------------------------------
    # 4.4 Personaggi Utente (Personas multiple), Personaggi AI e Scenari
    # ------------------------------------------------------------------
    @app.get("/api/v1/personas")
    async def list_personas() -> list[dict[str, Any]]:
        return db.list_personas()

    @app.post("/api/v1/personas")
    async def create_persona(body: PersonaBody) -> JSONResponse:
        created = db.create_persona(body.model_dump())
        return JSONResponse(status_code=201, content=created)

    @app.put("/api/v1/personas/{persona_id}")
    async def update_persona(persona_id: str, body: PersonaBody) -> Response:
        updated = db.update_persona(persona_id, body.model_dump())
        if not updated:
            return _api_error(404, "NOT_FOUND", "Personaggio utente non trovato.")
        return JSONResponse(updated)

    @app.post("/api/v1/personas/{persona_id}/default")
    async def set_default_persona(persona_id: str) -> Response:
        updated = db.set_default_persona(persona_id)
        if not updated:
            return _api_error(404, "NOT_FOUND", "Personaggio utente non trovato.")
        return JSONResponse(updated)

    @app.delete("/api/v1/personas/{persona_id}")
    async def delete_persona(persona_id: str) -> Response:
        ok, msg = db.delete_persona(persona_id)
        if not ok:
            status = 400 if "almeno un" in msg else 404
            code = "VALIDATION_ERROR" if status == 400 else "NOT_FOUND"
            return _api_error(status, code, msg)
        return JSONResponse({"deleted": True, "id": persona_id})

    @app.get("/api/v1/characters")
    async def list_characters() -> list[dict[str, Any]]:
        return db.list_characters()

    @app.post("/api/v1/characters")
    async def create_character(body: CharacterBody) -> JSONResponse:
        return JSONResponse(status_code=201, content=db.create_character(body.model_dump()))

    @app.put("/api/v1/characters/{char_id}")
    async def update_character(char_id: str, body: CharacterBody) -> Response:
        updated = db.update_character(char_id, body.model_dump())
        if not updated:
            return _api_error(404, "NOT_FOUND", "Personaggio AI non trovato.")
        return JSONResponse(updated)

    @app.delete("/api/v1/characters/{char_id}")
    async def delete_character(char_id: str) -> Response:
        if not db.delete_character(char_id):
            return _api_error(404, "NOT_FOUND", "Personaggio AI non trovato.")
        return JSONResponse({"deleted": True, "id": char_id})

    @app.get("/api/v1/scenarios")
    async def list_scenarios() -> list[dict[str, Any]]:
        return db.list_scenarios()

    @app.post("/api/v1/scenarios")
    async def create_scenario(body: ScenarioBody) -> JSONResponse:
        return JSONResponse(status_code=201, content=db.create_scenario(body.model_dump()))

    @app.put("/api/v1/scenarios/{scen_id}")
    async def update_scenario(scen_id: str, body: ScenarioBody) -> Response:
        updated = db.update_scenario(scen_id, body.model_dump())
        if not updated:
            return _api_error(404, "NOT_FOUND", "Scenario non trovato.")
        return JSONResponse(updated)

    @app.delete("/api/v1/scenarios/{scen_id}")
    async def delete_scenario(scen_id: str) -> Response:
        if not db.delete_scenario(scen_id):
            return _api_error(404, "NOT_FOUND", "Scenario non trovato.")
        return JSONResponse({"deleted": True, "id": scen_id})

    # ------------------------------------------------------------------
    # 4.5 Storie & Regia
    # ------------------------------------------------------------------
    @app.get("/api/v1/stories")
    async def list_stories() -> list[dict[str, Any]]:
        return db.list_stories()

    @app.post("/api/v1/stories")
    async def create_story(body: StoryCreateBody) -> JSONResponse:
        return JSONResponse(status_code=201, content=db.create_story(body.model_dump()))

    @app.get("/api/v1/stories/{story_id}")
    async def get_story(story_id: str) -> Response:
        story = db.get_story(story_id)
        if not story:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse(story)

    @app.delete("/api/v1/stories/{story_id}")
    async def delete_story(story_id: str) -> Response:
        if not db.delete_story(story_id):
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse({"deleted": True, "id": story_id})

    @app.patch("/api/v1/stories/{story_id}/settings")
    async def patch_story_settings(story_id: str, body: StorySettingsPatchBody) -> Response:
        updated = db.update_story_settings(story_id, body.model_dump(exclude_none=True))
        if not updated:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse(updated)

    # ------------------------------------------------------------------
    # 4.6 Chat Narrativa, Streaming SSE, Varianti, Modifica, Rewind
    # ------------------------------------------------------------------
    def _pick_speaker(story: dict[str, Any], target_char_id: str | None) -> dict[str, Any] | None:
        if target_char_id:
            chosen = db.get_character(target_char_id)
            if chosen:
                return chosen
        active_chars = [
            c for cid in story.get("active_character_ids", []) if (c := db.get_character(cid)) is not None
        ]
        if not active_chars:
            all_chars = db.list_characters()
            return all_chars[0] if all_chars else None
        if len(active_chars) == 1:
            return active_chars[0]
        last_ai = next((m for m in reversed(story.get("messages", [])) if m["role"] == "assistant"), None)
        if last_ai:
            alt = next((c for c in active_chars if c["id"] != last_ai["speaker_id"]), None)
            if alt:
                return alt
        return active_chars[0]

    @app.post("/api/v1/stories/{story_id}/messages/stream")
    async def stream_story_message(story_id: str, body: MessageSendBody) -> Response:
        story = db.get_story(story_id)
        if not story:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        if orchestrator.is_generating(story_id):
            return _api_error(409, "GENERATION_IN_PROGRESS", "È già in corso una risposta per questa storia.")
        if not orchestrator.actor.is_process_alive() or orchestrator.actor.status != "ready":
            return _api_error(
                503,
                "ACTOR_NOT_READY",
                "Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI.",
            )

        user_persona = db.get_persona(body.user_persona_id or story["user_persona_id"])
        if not user_persona:
            return _api_error(400, "VALIDATION_ERROR", "Nessun personaggio utente disponibile.")
        speaker = _pick_speaker(story, body.target_character_id)
        if not speaker:
            return _api_error(400, "VALIDATION_ERROR", "Nessun personaggio AI attivo nella storia.")

        db.append_message(
            story_id=story_id,
            role="user",
            speaker_id=user_persona["id"],
            speaker_name=user_persona["name"],
            avatar_initials=user_persona["avatar_initials"],
            avatar_accent=user_persona["avatar_accent"],
            content=body.content,
        )
        updated_story = db.get_story(story_id)
        assert updated_story is not None

        active_chars = [
            c for cid in updated_story["active_character_ids"] if (c := db.get_character(cid)) is not None
        ]
        built = build_actor_prompt(
            story=updated_story,
            speaker=speaker,
            active_characters=active_chars,
            user_persona=user_persona,
            all_user_personas=db.list_personas(),
            scenario=db.get_scenario(updated_story.get("scenario_id")),
            context_budget_tokens=cfg.actor_context_tokens,
        )

        ai_msg = db.append_message(
            story_id=story_id,
            role="assistant",
            speaker_id=speaker["id"],
            speaker_name=speaker["name"],
            avatar_initials=speaker["avatar_initials"],
            avatar_accent=speaker["avatar_accent"],
            content="",
        )

        async def event_gen() -> AsyncIterator[str]:
            yield _sse_event(
                "message_start",
                {
                    "message_id": ai_msg["id"],
                    "speaker_id": speaker["id"],
                    "speaker_name": speaker["name"],
                    "variant_index": 0,
                    "variants_total": 1,
                },
            )
            full_parts: list[str] = []
            started = time.monotonic()
            try:
                async for delta in orchestrator.stream_actor_completion(story_id, built):
                    full_parts.append(delta)
                    yield _sse_event("token", {"delta": delta})
            except Exception as exc:
                yield _sse_event("error", {"code": "STREAM_ERROR", "message": str(exc)})
            finally:
                full_text = "".join(full_parts)
                db.update_message_variant_text(story_id, ai_msg["id"], 0, full_text)
                elapsed = max(0.05, time.monotonic() - started)
                approx_tokens = max(1, len(full_text) // 4)
                yield _sse_event(
                    "message_done",
                    {
                        "message_id": ai_msg["id"],
                        "full_text": full_text,
                        "tokens_generated": approx_tokens,
                        "tokens_per_sec": round(approx_tokens / elapsed, 1),
                    },
                )
                if db.get_director_enabled() and updated_story["settings"].get("director_enabled", True):
                    yield _sse_event("director_status", {"status": "updating"})
                    memory_updated = await orchestrator.run_director_memory_update(story_id)
                    yield _sse_event(
                        "director_status",
                        {
                            "status": "ready",
                            "memory_updated": memory_updated,
                            "activated_lore_ids": built.activated_lore_ids,
                        },
                    )

        return StreamingResponse(event_gen(), media_type="text/event-stream")

    @app.post("/api/v1/stories/{story_id}/messages/{msg_id}/regenerate")
    async def regenerate_story_message(story_id: str, msg_id: str) -> Response:
        story = db.get_story(story_id)
        if not story:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        if orchestrator.is_generating(story_id):
            return _api_error(409, "GENERATION_IN_PROGRESS", "È già in corso una risposta per questa storia.")
        if not orchestrator.actor.is_process_alive() or orchestrator.actor.status != "ready":
            return _api_error(
                503,
                "ACTOR_NOT_READY",
                "Il modello AI Attore non è ancora caricato. Seleziona o scarica un modello dalla schermata Modelli AI.",
            )

        msg_idx = next((i for i, m in enumerate(story["messages"]) if m["id"] == msg_id), -1)
        if msg_idx < 0 or story["messages"][msg_idx]["role"] != "assistant":
            return _api_error(404, "NOT_FOUND", "Messaggio AI da rigenerare non trovato.")

        target_msg = story["messages"][msg_idx]
        speaker = db.get_character(target_msg["speaker_id"]) or _pick_speaker(story, None)
        user_persona = db.get_persona(story["user_persona_id"])
        if not speaker or not user_persona:
            return _api_error(400, "VALIDATION_ERROR", "Impossibile rigenerare: personaggi non configurati.")

        # Costruisce il contesto fino al turno precedente al messaggio rigenerato
        story_slice = dict(story)
        story_slice["messages"] = story["messages"][:msg_idx]
        active_chars = [
            c for cid in story["active_character_ids"] if (c := db.get_character(cid)) is not None
        ]
        built = build_actor_prompt(
            story=story_slice,
            speaker=speaker,
            active_characters=active_chars,
            user_persona=user_persona,
            all_user_personas=db.list_personas(),
            scenario=db.get_scenario(story.get("scenario_id")),
            context_budget_tokens=cfg.actor_context_tokens,
        )

        updated_msg = db.add_message_variant(story_id, msg_id, "")
        assert updated_msg is not None
        variant_idx = updated_msg["active_variant"]

        async def event_gen() -> AsyncIterator[str]:
            yield _sse_event(
                "message_start",
                {
                    "message_id": msg_id,
                    "speaker_id": speaker["id"],
                    "speaker_name": speaker["name"],
                    "variant_index": variant_idx,
                    "variants_total": len(updated_msg["variants"]),
                },
            )
            full_parts: list[str] = []
            started = time.monotonic()
            try:
                async for delta in orchestrator.stream_actor_completion(story_id, built):
                    full_parts.append(delta)
                    yield _sse_event("token", {"delta": delta})
            finally:
                full_text = "".join(full_parts)
                db.update_message_variant_text(story_id, msg_id, variant_idx, full_text)
                elapsed = max(0.05, time.monotonic() - started)
                approx_tokens = max(1, len(full_text) // 4)
                yield _sse_event(
                    "message_done",
                    {
                        "message_id": msg_id,
                        "full_text": full_text,
                        "variant_index": variant_idx,
                        "tokens_generated": approx_tokens,
                        "tokens_per_sec": round(approx_tokens / elapsed, 1),
                    },
                )

        return StreamingResponse(event_gen(), media_type="text/event-stream")

    @app.post("/api/v1/stories/{story_id}/messages/{msg_id}/variants/{index}")
    async def select_message_variant(story_id: str, msg_id: str, index: int) -> Response:
        updated = db.set_message_variant(story_id, msg_id, index)
        if not updated:
            return _api_error(404, "NOT_FOUND", "Variante o messaggio non trovato.")
        return JSONResponse(updated)

    @app.patch("/api/v1/stories/{story_id}/messages/{msg_id}")
    async def edit_story_message(story_id: str, msg_id: str, body: MessageEditBody) -> Response:
        updated = db.edit_message(story_id, msg_id, body.content)
        if not updated:
            return _api_error(404, "NOT_FOUND", "Messaggio non trovato.")
        return JSONResponse(updated)

    @app.post("/api/v1/stories/{story_id}/rewind")
    async def rewind_story(story_id: str, body: StoryRewindBody) -> Response:
        updated = db.rewind_story(story_id, body.to_message_id)
        if not updated:
            return _api_error(404, "NOT_FOUND", "Storia o messaggio di destinazione non trovato.")
        return JSONResponse(updated)

    @app.post("/api/v1/stories/{story_id}/stop")
    async def stop_story_generation(story_id: str) -> dict[str, Any]:
        stopped = orchestrator.request_stop_generation(story_id)
        return {"stopped": stopped}

    # ------------------------------------------------------------------
    # 4.7 Memoria & Lorebook
    # ------------------------------------------------------------------
    @app.get("/api/v1/stories/{story_id}/memory")
    async def get_story_memory(story_id: str) -> Response:
        story = db.get_story(story_id)
        if not story:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse(story["memory"])

    @app.put("/api/v1/stories/{story_id}/memory")
    async def put_story_memory(story_id: str, body: MemoryUpdateBody) -> Response:
        updated = db.update_memory(story_id, body.summary, body.director_notes, body.locked_by_user)
        if not updated:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse(updated)

    @app.get("/api/v1/stories/{story_id}/lorebook")
    async def get_story_lorebook(story_id: str) -> Response:
        if not db.get_story(story_id):
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        return JSONResponse(db.list_lorebook(story_id))

    @app.post("/api/v1/stories/{story_id}/lorebook")
    async def post_story_lorebook(story_id: str, body: LorebookBody) -> Response:
        if not db.get_story(story_id):
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        created = db.create_lorebook_entry(story_id, body.model_dump())
        return JSONResponse(status_code=201, content=created)

    @app.put("/api/v1/stories/{story_id}/lorebook/{entry_id}")
    async def put_story_lorebook(story_id: str, entry_id: str, body: LorebookBody) -> Response:
        updated = db.update_lorebook_entry(story_id, entry_id, body.model_dump())
        if not updated:
            return _api_error(404, "NOT_FOUND", "Voce Lorebook non trovata.")
        return JSONResponse(updated)

    @app.delete("/api/v1/stories/{story_id}/lorebook/{entry_id}")
    async def delete_story_lorebook(story_id: str, entry_id: str) -> Response:
        if not db.delete_lorebook_entry(story_id, entry_id):
            return _api_error(404, "NOT_FOUND", "Voce Lorebook non trovata.")
        return JSONResponse({"deleted": True, "id": entry_id})

    # ------------------------------------------------------------------
    # 4.8 Esportazione Storia (.md | .txt | .html)
    # ------------------------------------------------------------------
    @app.get("/api/v1/stories/{story_id}/export")
    async def get_story_export(
        story_id: str,
        format: str = Query(default="md", pattern="^(md|txt|html)$"),
    ) -> Response:
        story = db.get_story(story_id)
        if not story:
            return _api_error(404, "NOT_FOUND", "Storia non trovata.")
        filename, media_type, content = export_story(story, format)
        return PlainTextResponse(
            content=content,
            media_type=media_type,
            headers={"Content-Disposition": f'attachment; filename="{filename}"'},
        )

    # ------------------------------------------------------------------
    # Servizio statico interfaccia ui/ su /
    # ------------------------------------------------------------------
    if cfg.ui_dir.is_dir():
        app.mount("/", StaticFiles(directory=str(cfg.ui_dir), html=True), name="ui")

    return app
