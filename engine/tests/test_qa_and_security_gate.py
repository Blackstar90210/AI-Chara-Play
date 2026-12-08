"""Suite di collaudo Gate Sicurezza (Maria Grazia) + Gate QA (Pietro) — Fase 4."""

from pathlib import Path
import zipfile
import pytest
from fastapi.testclient import TestClient

from engine.config import EngineConfig
from engine.prompt_builder import STYLE_INSTRUCTIONS, build_actor_prompt
from engine.runtime_manager import safe_extract_zip, select_windows_release_assets
from engine.server import create_app


def _make_app(tmp_path: Path):
    cfg = EngineConfig(
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    return create_app(config=cfg, seed_demo=True)


def test_security_csrf_csp_static_lock_and_avatar_validation(tmp_path: Path) -> None:
    app = _make_app(tmp_path)
    with TestClient(app, client=("127.0.0.1", 50000)) as pc:
        # 1. Security headers + CSP presenti su /
        idx = pc.get("/")
        assert idx.status_code == 200
        assert idx.headers.get("x-content-type-options") == "nosniff"
        assert idx.headers.get("x-frame-options") == "DENY"
        assert "default-src 'self'" in idx.headers.get("content-security-policy", "")

        # 2. Protezione anti-CSRF cross-origin su 127.0.0.1
        csrf = pc.post(
            "/api/v1/remote/toggle",
            json={"enabled": True},
            headers={"Origin": "https://evil-site.example", "Host": "127.0.0.1:8765"},
        )
        assert csrf.status_code == 403
        assert csrf.json()["error"]["code"] == "CROSS_ORIGIN_BLOCKED"

        # 3. Validazione rigorosa avatar_accent (rifiuta iniezione CSS)
        bad_color = pc.post(
            "/api/v1/personas",
            json={"name": "Test", "avatar_accent": "#ffffff; background:url(https://evil.test)"},
        )
        assert bad_color.status_code == 422

        # 4. Smartphone LAN bloccato ANCHE su / finché LAN è spenta
        phone = TestClient(app, client=("192.168.1.77", 50020))
        assert phone.get("/").status_code == 403

        # 5. Accendi LAN -> / ok su LAN, ma endpoint sensibili (runtime/install, models/browse, DELETE models) restano solo localhost
        tog = pc.post("/api/v1/remote/toggle", json={"enabled": True})
        pin = tog.json()["pin_display"].replace("-", "")
        assert phone.get("/").status_code == 200
        assert phone.post("/api/v1/remote/auth", json={"pin": pin}).status_code == 200
        assert phone.post("/api/v1/runtime/install", json={}).status_code == 403
        assert phone.post("/api/v1/models/browse").status_code == 403
        assert phone.delete("/api/v1/models/any_id").status_code == 403

        # 6. Logout dallo smartphone revoca subito la sessione
        assert phone.post("/api/v1/remote/logout").status_code == 200
        assert phone.get("/api/v1/stories").status_code == 401

        # 7. IP pubblico esterno SEMPRE bloccato anche su / con LAN accesa
        pub = TestClient(app, client=("203.0.113.10", 50030))
        assert pub.get("/").status_code == 403
        assert pub.get("/api/v1/stories").status_code == 403


def test_security_zip_slip_blocked(tmp_path: Path) -> None:
    evil_zip = tmp_path / "evil.zip"
    with zipfile.ZipFile(evil_zip, "w") as zf:
        zf.writestr("../../fuori_cartella.txt", "contenuto malevolo")

    dest = tmp_path / "extract_here"
    with pytest.raises(ValueError):
        safe_extract_zip(evil_zip, dest)
    assert not (tmp_path / "fuori_cartella.txt").exists()


def test_qa_runtime_release_selection_and_status(tmp_path: Path) -> None:
    fake_releases = [
        {"tag_name": "v1.1.1", "assets": []},
        {
            "tag_name": "b13077",
            "assets": [
                {"name": "cudart-llama-bin-win-cuda-12.4-x64.zip", "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b13077/cudart-llama-bin-win-cuda-12.4-x64.zip"},
                {"name": "llama-b13077-bin-win-cpu-x64.zip", "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b13077/llama-b13077-bin-win-cpu-x64.zip"},
                {"name": "llama-b13077-bin-win-cuda-12.4-x64.zip", "browser_download_url": "https://github.com/ggml-org/llama.cpp/releases/download/b13077/llama-b13077-bin-win-cuda-12.4-x64.zip"},
            ],
        },
    ]
    picked = select_windows_release_assets(fake_releases)
    assert picked is not None
    assert picked["tag"] == "b13077"
    assert picked["cpu"]["name"].endswith("-bin-win-cpu-x64.zip")
    assert picked["cuda"]["name"].startswith("llama-") and "cuda-12.4-x64.zip" in picked["cuda"]["name"]
    assert picked["cudart"]["name"].startswith("cudart-")

    app = _make_app(tmp_path)
    with TestClient(app, client=("127.0.0.1", 50000)) as pc:
        rt = pc.get("/api/v1/runtime/status")
        assert rt.status_code == 200
        assert rt.json()["status"] in ("missing", "partial", "ready")


def test_qa_long_session_30_turns_styles_and_multi_persona(tmp_path: Path) -> None:
    """Collaudo Pietro: 30 turni, tutti gli stili, multi-persona utente, Esplicito ON/OFF e budget token."""
    app = _make_app(tmp_path)
    db = app.state.db
    sid = "story_venezia_01"

    # Simula 30 turni alternando due identità dell'utente e due personaggi AI
    for turn in range(30):
        if turn % 2 == 0:
            pid = "persona_viaggiatore" if turn % 4 == 0 else "persona_giornalista"
            pname = "Matteo Ferri" if pid == "persona_viaggiatore" else "Giulia Visconti"
            db.append_message(
                sid, "user", pid, pname, "UT", "#8E8578",
                f"*Turno {turn}: osservo il diario e la biblioteca.* «Cosa nasconde il passaggio segreto?»"
            )
        else:
            cid = "char_elena" if turn % 4 == 1 else "char_lorenzo"
            cname = "Contessa Elena Valenti" if cid == "char_elena" else "Lorenzo Bellini"
            db.append_message(
                sid, "assistant", cid, cname, "AI", "#D4A359",
                f"*Risposta narrativa turno {turn} in italiano curato.* «Restiamo vigili mentre piove su Venezia.»"
            )

    story = db.get_story(sid)
    assert story is not None
    assert len(story["messages"]) >= 33

    # Verifica tutti i 6 stili preimpostati + esplicito ON/OFF
    speaker = db.get_character("char_elena")
    assert speaker is not None
    active_chars = [db.get_character("char_elena"), db.get_character("char_lorenzo")]
    active_chars = [c for c in active_chars if c is not None]
    user_p = db.get_persona("persona_giornalista")
    assert user_p is not None

    for style_key in STYLE_INSTRUCTIONS:
        db.update_story_settings(sid, {"literary_style": style_key, "explicit_mode": (style_key == "intimista")})
        s_now = db.get_story(sid)
        assert s_now is not None
        built = build_actor_prompt(
            story=s_now,
            speaker=speaker,
            active_characters=active_chars,
            user_persona=user_p,
            all_user_personas=db.list_personas(),
            scenario=db.get_scenario(s_now["scenario_id"]),
            context_budget_tokens=4096,
        )
        sys_txt = built.messages[0]["content"]
        assert "Matteo Ferri" in sys_txt and "Giulia Visconti" in sys_txt
        assert built.estimated_input_tokens <= 4096
        if style_key == "intimista":
            assert "MODALITÀ ESPLICITA: ATTIVA" in sys_txt
        else:
            assert "MODALITÀ ESPLICITA: DISATTIVA" in sys_txt


def test_qa_select_and_delete_downloaded_vs_imported_models(tmp_path: Path) -> None:
    """Verifica selezione tra modelli installati ed eliminazione sicura (dentro vs fuori models/)."""
    from engine.model_manager import GGUF_MAGIC

    app = _make_app(tmp_path)
    models_dir = app.state.config.models_dir

    # 1. File scaricato dentro models/
    in_models = models_dir / "NemoMix-Unleashed-12B-Q5_K_M.gguf"
    in_models.write_bytes(GGUF_MAGIC + b"\x03\x00\x00\x00" + b"\x00" * 2048)

    # 2. File personale importato da fuori models/
    external_file = tmp_path / "mio_modello_esterno.gguf"
    external_file.write_bytes(GGUF_MAGIC + b"\x03\x00\x00\x00" + b"\x00" * 2048)

    with TestClient(app, client=("127.0.0.1", 50000)) as pc:
        cat = pc.get("/api/v1/models/catalog").json()
        nemo = next(m for m in cat if m["id"] == "nemomix-unleashed-12b-q5km")
        assert nemo["status"] == "installed"
        assert nemo["in_models_dir"] is True

        imp = pc.post(
            "/api/v1/models/import",
            json={"file_path": str(external_file), "role": "actor", "display_name": "Esterno Personale"},
        )
        assert imp.status_code == 201
        ext_id = imp.json()["id"]

        # Seleziona prima NemoMix, poi cambia su Esterno Personale
        assert pc.post("/api/v1/models/activate", json={"model_id": "nemomix-unleashed-12b-q5km", "role": "actor"}).status_code == 200
        assert pc.post("/api/v1/models/activate", json={"model_id": ext_id, "role": "actor"}).status_code == 200

        # Elimina NemoMix (dentro models/) -> file cancellato dal disco + torna not_installed
        del_in = pc.delete("/api/v1/models/nemomix-unleashed-12b-q5km")
        assert del_in.status_code == 200
        assert del_in.json()["file_deleted"] is True
        assert not in_models.exists()

        # Elimina Esterno Personale (fuori models/) -> rimosso dal registro MA file originale intatto!
        del_ext = pc.delete(f"/api/v1/models/{ext_id}")
        assert del_ext.status_code == 200
        assert del_ext.json()["file_deleted"] is False
        assert external_file.exists()

        # Catalogo aggiornato: nessuno dei due risulta più installato
        cat_after = pc.get("/api/v1/models/catalog").json()
        assert next(m for m in cat_after if m["id"] == "nemomix-unleashed-12b-q5km")["status"] == "not_installed"
        assert not any(m["id"] == ext_id for m in cat_after)
