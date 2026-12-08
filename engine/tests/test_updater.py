"""Test del sistema di rilevamento nuove versioni (GitHub Releases) e sicurezza updater."""

from __future__ import annotations

from pathlib import Path
from typing import Any

import httpx
from fastapi.testclient import TestClient

from engine.config import EngineConfig
from engine.server import create_app
from engine.updater import UpdateManager, is_newer_version, parse_local_changelog, parse_semver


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
        resp = lan_client.post("/api/v1/updates/check")
        assert resp.status_code == 403
        assert resp.json()["error"]["code"] == "LOCALHOST_ONLY"
