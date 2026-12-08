"""Test del sistema di rilevamento nuove versioni (GitHub Releases) e sicurezza updater."""

from __future__ import annotations

from pathlib import Path
import platform
import subprocess
import zipfile
from typing import Any

import httpx
import pytest
from fastapi.testclient import TestClient

from engine.config import EngineConfig
from engine.desktop_shell import DesktopWindowBridge, compute_resized_rect
from engine.server import create_app
from engine.updater import (
    UpdateManager,
    compute_sha256,
    extract_allowlisted_update_zip,
    inspect_update_zip,
    is_newer_version,
    parse_local_changelog,
    parse_semver,
    parse_sha256_text,
    prepare_update_helper,
)


def test_semver_comparison_rules() -> None:
    assert parse_semver("v1.0.0") > parse_semver("1.0.0-rc.1")
    assert is_newer_version("1.0.0", "1.0.0-rc.1") is True
    assert is_newer_version("v1.0.1", "1.0.0") is True
    assert is_newer_version("v1.2.0", "1.1.9") is True
    assert is_newer_version("1.0.0-rc.1", "1.0.0-preview") is True
    assert is_newer_version("1.0.0-beta.2", "1.0.0-alpha.9") is True
    assert is_newer_version("1.0.0", "1.0.0") is False
    assert is_newer_version("0.9.9", "1.0.0") is False
    assert is_newer_version("invalid", "1.0.0") is False


def test_local_changelog_parsing(tmp_path: Path) -> None:
    cl = tmp_path / "CHANGELOG.md"
    cl.write_text(
        "# Changelog\n\n"
        "## [1.1.0] - 10.12.2026\n"
        "### Aggiunto\n"
        "- Nuova funzionalità A\n"
        "- Miglioramento B\n\n"
        "## [1.0.0] - 08.12.2026\n"
        "### Aggiunto\n"
        "- Prima versione stabile\n",
        encoding="utf-8",
    )
    entries = parse_local_changelog(cl)
    assert len(entries) == 2
    assert entries[0]["version"] == "1.1.0"
    assert entries[0]["highlights"] == ["Nuova funzionalità A", "Miglioramento B"]
    assert entries[1]["version"] == "1.0.0"


def test_updater_detects_newer_release_and_blocks_external_urls(
    tmp_path: Path, monkeypatch: Any
) -> None:
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    (tmp_path / "CHANGELOG.md").write_text("## [1.0.0] - 08.12.2026\n- Release iniziale\n", encoding="utf-8")

    fake_releases = [
        {
            "tag_name": "v1.2.0",
            "name": "AI Chara-Play v1.2.0",
            "draft": False,
            "prerelease": False,
            "published_at": "2026-12-20T10:00:00Z",
            "html_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/tag/v1.2.0",
            "body": "- Nuovo tema\n- Ottimizzazioni Regista",
            "assets": [
                {
                    "name": "evil.zip",
                    "size": 1024,
                    "browser_download_url": "https://evil.example.com/payload.zip",
                },
                {
                    "name": "traversal.zip",
                    "size": 1024,
                    "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/../../attacker/repo/releases/download/v1/bad.zip",
                },
                {
                    "name": "AI-Chara-Play-v1.2.0.zip",
                    "size": 15 * 1024 * 1024,
                    "browser_download_url": "https://github.com/Blackstar90210/AI-Chara-Play/releases/download/v1.2.0/AI-Chara-Play-v1.2.0.zip",
                },
            ],
        }
    ]

    class FakeAsyncClient:
        def __init__(self, *args: Any, **kwargs: Any) -> None:
            pass

        async def __aenter__(self) -> "FakeAsyncClient":
            return self

        async def __aexit__(self, *args: Any) -> None:
            return None

        async def get(self, url: str, headers: dict[str, str] | None = None) -> httpx.Response:
            return httpx.Response(200, json=fake_releases, request=httpx.Request("GET", url))

    monkeypatch.setattr("engine.updater.httpx.AsyncClient", FakeAsyncClient)

    app = create_app(config=cfg)
    with TestClient(app, client=("127.0.0.1", 50000)) as client:
        st_before = client.get("/api/v1/updates/status").json()
        assert st_before["status"] == "never_checked"
        assert len(st_before["local_history"]) == 1

        checked = client.post("/api/v1/updates/check").json()
        assert checked["status"] == "update_available"
        assert checked["update_available"] is True
        assert checked["latest_version"] == "1.2.0"
        assert checked["latest_release"]["download_name"] == "AI-Chara-Play-v1.2.0.zip"
        assert checked["latest_release"]["download_url"].startswith(
            "https://github.com/Blackstar90210/AI-Chara-Play/"
        )

        # Stato persistito nel DB locale (zero chiamate esterne al bootstrap successivo)
        boot = client.get("/api/v1/bootstrap").json()
        assert boot["updates"]["update_available"] is True
        assert boot["updates"]["latest_version"] == "1.2.0"


def test_updater_handles_private_repo_gracefully(tmp_path: Path, monkeypatch: Any) -> None:
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )

    class Fake404Client:
        def __init__(self, *args: Any, **kwargs: Any) -> None:
            pass

        async def __aenter__(self) -> "Fake404Client":
            return self

        async def __aexit__(self, *args: Any) -> None:
            return None

        async def get(self, url: str, headers: dict[str, str] | None = None) -> httpx.Response:
            return httpx.Response(404, json={"message": "Not Found"}, request=httpx.Request("GET", url))

    monkeypatch.setattr("engine.updater.httpx.AsyncClient", Fake404Client)

    app = create_app(config=cfg)
    with TestClient(app, client=("127.0.0.1", 50000)) as client:
        res = client.post("/api/v1/updates/check").json()
        assert res["status"] == "private_or_unavailable"
        assert res["update_available"] is False
        assert "privata" in res["message"].lower()


def test_updater_check_endpoint_is_localhost_only(tmp_path: Path) -> None:
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    app = create_app(config=cfg)
    app.state.lan_auth.set_enabled(True)
    with TestClient(app, client=("192.168.1.55", 50000)) as lan_client:
        for path, payload in (
            ("/api/v1/updates/check", {}),
            ("/api/v1/updates/browse", {}),
            ("/api/v1/updates/inspect-zip", {"file_path": "C:/fake.zip"}),
            ("/api/v1/updates/apply-local", {"file_path": "C:/fake.zip"}),
            ("/api/v1/updates/download-github", {}),
            ("/api/v1/updates/apply-github", {"job_id": "upd_123"}),
        ):
            resp = lan_client.post(path, json=payload)
            assert resp.status_code == 403, f"Endpoint {path} non bloccato su LAN"
            assert resp.json()["error"]["code"] == "LOCALHOST_ONLY"


def _build_valid_update_zip(
    zip_path: Path,
    *,
    version: str = "1.2.0",
    extra_entries: dict[str, str] | None = None,
) -> Path:
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("AI-Chara-Play/engine/__init__.py", f'APP_NAME = "AI Chara-Play"\nAPP_VERSION = "{version}"\n')
        zf.writestr("AI-Chara-Play/engine/server.py", "# updated server\n")
        zf.writestr("AI-Chara-Play/ui/index.html", f"<!DOCTYPE html><title>v{version}</title>\n")
        zf.writestr("AI-Chara-Play/CHANGELOG.md", f"## [{version}] - 09.12.2026\n- Update test\n")
        zf.writestr("AI-Chara-Play/Avvia_AI_Chara-Play.bat", "@echo off\r\n")
        for rel, content in (extra_entries or {}).items():
            zf.writestr(rel, content)
    return zip_path


def test_inspect_and_extract_zip_allowlist_and_security(tmp_path: Path) -> None:
    good_zip = _build_valid_update_zip(
        tmp_path / "AI-Chara-Play-v1.2.0.zip",
        version="1.2.0",
        extra_entries={
            "AI-Chara-Play/data/ai_chara_play.db": "DEVE_ESSERE_IGNORATO",
            "AI-Chara-Play/models/bad.gguf": "DEVE_ESSERE_IGNORATO",
            "AI-Chara-Play/runtime/llama-server.exe": "DEVE_ESSERE_IGNORATO",
            "AI-Chara-Play/.env": "SECRET=BAD",
            "AI-Chara-Play/evil.bat": "@echo evil",
        },
    )
    summary = inspect_update_zip(good_zip, current_version="1.1.0")
    assert summary["valid"] is True
    assert summary["version"] == "1.2.0"
    assert summary["comparison"] == "newer"
    assert len(summary["sha256"]) == 64
    assert parse_sha256_text(f"{summary['sha256']}  AI-Chara-Play-v1.2.0.zip") == summary["sha256"]
    assert compute_sha256(good_zip) == summary["sha256"]

    stage_dir = tmp_path / "stage"
    extract_allowlisted_update_zip(good_zip, stage_dir)
    assert (stage_dir / "engine" / "__init__.py").is_file()
    assert (stage_dir / "ui" / "index.html").is_file()
    assert (stage_dir / "Avvia_AI_Chara-Play.bat").is_file()
    # Nessun file fuori allowlist deve essere estratto
    assert not (stage_dir / "data").exists()
    assert not (stage_dir / "models").exists()
    assert not (stage_dir / "runtime").exists()
    assert not (stage_dir / ".env").exists()
    assert not (stage_dir / "evil.bat").exists()


def test_inspect_zip_blocks_zip_slip_and_invalid_packages(tmp_path: Path) -> None:
    slip_zip = tmp_path / "slip.zip"
    with zipfile.ZipFile(slip_zip, "w") as zf:
        zf.writestr("AI-Chara-Play/../../evil.txt", "boom")
        zf.writestr("AI-Chara-Play/engine/__init__.py", 'APP_VERSION = "1.2.0"\n')
        zf.writestr("AI-Chara-Play/engine/server.py", "# x\n")
        zf.writestr("AI-Chara-Play/ui/index.html", "<html/>")

    with pytest.raises(ValueError, match="path traversal"):
        inspect_update_zip(slip_zip)

    missing_core_zip = tmp_path / "not_app.zip"
    with zipfile.ZipFile(missing_core_zip, "w") as zf:
        zf.writestr("readme.txt", "ciao")

    with pytest.raises(ValueError, match="non sembra un pacchetto valido"):
        inspect_update_zip(missing_core_zip)


def test_inspect_zip_api_endpoint_on_localhost(tmp_path: Path) -> None:
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    pkg = _build_valid_update_zip(tmp_path / "AI-Chara-Play-v1.3.0.zip", version="1.3.0")
    app = create_app(config=cfg)
    with TestClient(app, client=("127.0.0.1", 50000)) as client:
        resp = client.post("/api/v1/updates/inspect-zip", json={"file_path": str(pkg)})
        assert resp.status_code == 200
        data = resp.json()
        assert data["version"] == "1.3.0"
        assert data["valid"] is True


def test_powershell_updater_preserves_user_data_end_to_end(tmp_path: Path) -> None:
    if platform.system() != "Windows":
        pytest.skip("Test PowerShell updater specifico per Windows")

    fake_app = tmp_path / "fake_install"
    (fake_app / "engine").mkdir(parents=True)
    (fake_app / "ui").mkdir(parents=True)
    (fake_app / "data").mkdir(parents=True)
    (fake_app / "models").mkdir(parents=True)
    (fake_app / "runtime").mkdir(parents=True)

    (fake_app / "engine" / "__init__.py").write_text('APP_VERSION = "1.0.0"\n', encoding="utf-8")
    (fake_app / "ui" / "index.html").write_text("<title>v1.0.0</title>", encoding="utf-8")
    (fake_app / "data" / "ai_chara_play.db").write_text("STORIA_PREZIOSA_UTENTE", encoding="utf-8")
    (fake_app / "models" / "mio_modello.gguf").write_text("GGUF_MOCK", encoding="utf-8")
    (fake_app / "runtime" / "llama-server.exe").write_text("BIN_MOCK", encoding="utf-8")

    pkg = _build_valid_update_zip(
        tmp_path / "AI-Chara-Play-v1.2.0.zip",
        version="1.2.0",
        extra_entries={"AI-Chara-Play/data/ai_chara_play.db": "SOVRASCRITTURA_VIETATA"},
    )
    work_dir = tmp_path / "work"
    stage_dir = work_dir / "stage"
    extract_allowlisted_update_zip(pkg, stage_dir)

    script_path, manifest_path = prepare_update_helper(
        app_root=fake_app,
        stage_dir=stage_dir,
        work_dir=work_dir,
        current_pid=0,
        relaunch=False,
    )
    proc = subprocess.run(
        ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script_path), "-ManifestPath", str(manifest_path)],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0, f"apply_update.ps1 fallito: {proc.stderr}"
    assert 'APP_VERSION = "1.2.0"' in (fake_app / "engine" / "__init__.py").read_text(encoding="utf-8")
    assert "v1.2.0" in (fake_app / "ui" / "index.html").read_text(encoding="utf-8")
    # Verifica inviolabilità totale delle cartelle personali
    assert (fake_app / "data" / "ai_chara_play.db").read_text(encoding="utf-8") == "STORIA_PREZIOSA_UTENTE"
    assert (fake_app / "models" / "mio_modello.gguf").read_text(encoding="utf-8") == "GGUF_MOCK"
    assert (fake_app / "runtime" / "llama-server.exe").read_text(encoding="utf-8") == "BIN_MOCK"


def test_desktop_bridge_blocks_non_repo_external_urls() -> None:
    bridge = DesktopWindowBridge()
    assert not hasattr(bridge, "attach")
    assert bridge.open_external_url("https://evil.example.com/phish") is False
    assert bridge.open_external_url("https://github.com/Blackstar90210/AI-Chara-Play/../../other") is False
    assert bridge.open_external_url("https://github.com/Blackstar90210/AI-Chara-Play/%2e%2e/%2e%2e/other") is False
    assert bridge.open_external_url("https://user@github.com/Blackstar90210/AI-Chara-Play/releases") is False
    assert bridge.open_external_url("file:///C:/Windows/System32/cmd.exe") is False


def test_desktop_resize_math_and_taskbar_safe_maximize(monkeypatch: Any) -> None:
    # 1. Verifica calcolo ridimensionamento su tutte le direzioni + limite minimo
    start = (100, 100, 1460, 960)  # 1360x860
    assert compute_resized_rect(start, dx=100, dy=50, direction="se", min_width=960, min_height=640) == (100, 100, 1560, 1010)
    assert compute_resized_rect(start, dx=-600, dy=-500, direction="se", min_width=960, min_height=640) == (100, 100, 1060, 740)
    assert compute_resized_rect(start, dx=700, dy=500, direction="nw", min_width=960, min_height=640) == (500, 320, 1460, 960)
    assert compute_resized_rect(start, dx=-50, dy=0, direction="w", min_width=960, min_height=640) == (50, 100, 1460, 960)
    assert compute_resized_rect(start, dx=0, dy=-40, direction="n", min_width=960, min_height=640) == (100, 60, 1460, 960)

    # 2. Verifica allowlist direzioni e maximize/restore sull'area utile (esclusa taskbar)
    applied_rects: list[tuple[int, int, int, int]] = []
    work_area = (0, 0, 3440, 1392)  # Monitor 3440x1440 con taskbar da 48px esclusa
    normal_rect = (200, 120, 1560, 980)

    monkeypatch.setattr("engine.desktop_shell._get_window_hwnd", lambda _w: 123456)
    monkeypatch.setattr("engine.desktop_shell._win32_get_monitor_work_area", lambda _h: work_area)
    monkeypatch.setattr("engine.desktop_shell._win32_get_window_rect", lambda _h: normal_rect)
    monkeypatch.setattr("engine.desktop_shell._win32_get_cursor_pos", lambda: (1560, 980))
    monkeypatch.setattr("engine.desktop_shell._win32_get_dpi_scale", lambda _h: 1.0)
    monkeypatch.setattr(
        "engine.desktop_shell._win32_set_window_rect",
        lambda _h, rect, activate=False: applied_rects.append(rect) or True,
    )

    bridge = DesktopWindowBridge()
    bridge._window = object()

    assert bridge.begin_resize("invalid_dir") is False
    assert bridge.begin_resize("se") is True
    assert bridge.end_resize() is True

    # Maximize usa rcWork (non copre la barra delle applicazioni)
    res_max = bridge.toggle_maximize()
    assert res_max == {"maximized": True}
    assert applied_rects[-1] == work_area
    # Durante maximize il resize da bordi è disabilitato
    assert bridge.begin_resize("se") is False

    # Restore ripristina il rettangolo precedente
    res_rest = bridge.toggle_maximize()
    assert res_rest == {"maximized": False}
    assert applied_rects[-1] == normal_rect

    # 3. Regressione critica: non deve mai mutare il singleton globale ctypes.windll.user32 usato da pywebview
    if platform.system() == "Windows":
        import ctypes
        assert ctypes.windll.user32.SetWindowPos.argtypes is None


def test_desktop_fallback_never_opens_default_browser_and_single_instance_focus(
    tmp_path: Path, monkeypatch: Any
) -> None:
    from engine import desktop_shell

    # 1. Il fallback non deve MAI chiamare webbrowser.open (es. Brave/Chrome)
    opened_default_browser: list[str] = []
    shown_dialogs: list[str] = []
    monkeypatch.setattr("engine.desktop_shell.webbrowser.open", lambda url: opened_default_browser.append(url) or True)
    monkeypatch.setattr("engine.desktop_shell._find_msedge_executable", lambda: None)
    monkeypatch.setattr("engine.desktop_shell._show_desktop_error_dialog", lambda msg: shown_dialogs.append(msg))

    ok = desktop_shell._open_browser_fallback("http://127.0.0.1:8765/")
    assert ok is False
    assert opened_default_browser == []
    assert len(shown_dialogs) == 1

    # 2. Se msedge.exe è trovato, usa esclusivamente --app=url
    launched_edge: list[list[str]] = []
    monkeypatch.setattr("engine.desktop_shell._find_msedge_executable", lambda: r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
    monkeypatch.setattr("engine.desktop_shell.subprocess.Popen", lambda cmd, **_kw: launched_edge.append(cmd))
    assert desktop_shell._open_browser_fallback("http://127.0.0.1:8765/") is True
    assert launched_edge == [[r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "--app=http://127.0.0.1:8765/"]]
    assert opened_default_browser == []

    # 3. Istanza unica: se AI Chara-Play è già attivo, porta in primo piano la finestra esistente ed esce con 0
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
        app_port=18765,
    )
    app = create_app(config=cfg)
    focused_called: list[bool] = []
    monkeypatch.setattr("engine.desktop_shell._is_port_open", lambda _h, _p: True)
    monkeypatch.setattr("engine.desktop_shell._is_ai_chara_play_running", lambda _h, _p: True)
    monkeypatch.setattr("engine.desktop_shell._focus_existing_desktop_window", lambda: focused_called.append(True) or True)
    assert desktop_shell.run_desktop_app(app, cfg) == 0
    assert focused_called == [True]
    assert opened_default_browser == []


def test_security_dns_rebinding_host_and_sec_fetch_site_blocked(tmp_path: Path) -> None:
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    app = create_app(config=cfg)
    with TestClient(app, client=("127.0.0.1", 50000)) as client:
        # DNS Rebinding: Host esterno risolto su 127.0.0.1 deve essere bloccato
        resp_host = client.get("/api/v1/system/status", headers={"Host": "evil.attacker.example:8765"})
        assert resp_host.status_code == 403
        assert resp_host.json()["error"]["code"] == "INVALID_HOST"

        # Richiesta cross-site via Sec-Fetch-Site bloccata
        resp_sfs = client.post(
            "/api/v1/updates/check",
            headers={"Host": "127.0.0.1:8765", "Sec-Fetch-Site": "cross-site"},
        )
        assert resp_sfs.status_code == 403
        assert resp_sfs.json()["error"]["code"] == "CROSS_ORIGIN_BLOCKED"


def test_apply_github_endpoint_and_ntfs_ads_rejection(tmp_path: Path, monkeypatch: Any) -> None:
    # 1. Rifiuta NTFS Alternate Data Stream ':' nello ZIP
    ads_zip = tmp_path / "ads.zip"
    with zipfile.ZipFile(ads_zip, "w") as zf:
        zf.writestr("AI-Chara-Play/engine/__init__.py:stream", 'APP_VERSION = "1.2.0"\n')
        zf.writestr("AI-Chara-Play/engine/server.py", "# x\n")
        zf.writestr("AI-Chara-Play/ui/index.html", "<html/>")
    with pytest.raises(ValueError, match="':'"):
        inspect_update_zip(ads_zip)

    # 2. Test integrazione POST /api/v1/updates/apply-github (incluso Path import e no NameError)
    cfg = EngineConfig(
        root_dir=tmp_path,
        ui_dir=Path(__file__).resolve().parents[2] / "ui",
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    app = create_app(config=cfg)
    launched_calls: list[dict[str, Any]] = []

    def fake_launch(*, work_dir: Path, stage_dir: Path, relaunch: bool = True, dry_run: bool = False) -> dict[str, Any]:
        launched_calls.append({"work_dir": str(work_dir), "stage_dir": str(stage_dir), "relaunch": relaunch})
        return {"script_path": "fake.ps1", "manifest_path": "fake.json"}

    monkeypatch.setattr(app.state.updater, "launch_staged_update", fake_launch)
    app.state.request_shutdown = lambda: None

    from engine.updater import UpdateDownloadJob

    work_dir = tmp_path / "gh_work"
    stage_dir = work_dir / "stage"
    stage_dir.mkdir(parents=True)
    job = UpdateDownloadJob(
        job_id="upd_testok",
        tag="v1.2.0",
        version="1.2.0",
        status="ready",
        sha256_verified=True,
        work_dir=str(work_dir),
        stage_dir=str(stage_dir),
    )
    app.state.updater._jobs["upd_testok"] = job

    with TestClient(app, client=("127.0.0.1", 50000)) as client:
        resp = client.post("/api/v1/updates/apply-github", json={"job_id": "upd_testok"})
        assert resp.status_code == 202
        body = resp.json()
        assert body["status"] == "applying"
        assert body["target_version"] == "1.2.0"
        assert body["sha256_verified"] is True
        assert len(launched_calls) == 1

        # Seconda chiamata concorrente deve essere bloccata con 409
        resp_dup = client.post("/api/v1/updates/apply-github", json={"job_id": "upd_testok"})
        assert resp_dup.status_code == 409
        assert resp_dup.json()["error"]["code"] == "UPDATE_IN_PROGRESS"


def test_powershell_updater_handles_spaces_and_brackets_in_path(tmp_path: Path) -> None:
    if platform.system() != "Windows":
        pytest.skip("Test PowerShell updater specifico per Windows")

    # Percorso con spazi e parentesi quadre (testa -LiteralPath e assenza cmd.exe splitting)
    fake_app = tmp_path / "AI Chara-Play [Test 1]"
    (fake_app / "engine").mkdir(parents=True)
    (fake_app / "ui").mkdir(parents=True)
    (fake_app / "data").mkdir(parents=True)
    (fake_app / "engine" / "__init__.py").write_text('APP_VERSION = "1.0.0"\n', encoding="utf-8")
    (fake_app / "ui" / "index.html").write_text("<title>v1.0.0</title>", encoding="utf-8")
    (fake_app / "data" / "ai_chara_play.db").write_text("DB_UTENTE_OK", encoding="utf-8")

    pkg = _build_valid_update_zip(tmp_path / "pkg.zip", version="1.2.1")
    work_dir = tmp_path / "work [1]"
    stage_dir = work_dir / "stage"
    extract_allowlisted_update_zip(pkg, stage_dir)

    script_path, manifest_path = prepare_update_helper(
        app_root=fake_app,
        stage_dir=stage_dir,
        work_dir=work_dir,
        current_pid=0,
        relaunch=False,
    )
    proc = subprocess.run(
        ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script_path), "-ManifestPath", str(manifest_path)],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0, f"apply_update.ps1 fallito su path con spazi/quadre: {proc.stderr}"
    assert 'APP_VERSION = "1.2.1"' in (fake_app / "engine" / "__init__.py").read_text(encoding="utf-8")
    assert (fake_app / "data" / "ai_chara_play.db").read_text(encoding="utf-8") == "DB_UTENTE_OK"
