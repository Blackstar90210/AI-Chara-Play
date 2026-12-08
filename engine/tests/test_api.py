"""Test end-to-end sulle API REST, sicurezza LAN/PIN, multi-persona ed esportazione."""

from pathlib import Path

from fastapi.testclient import TestClient

from engine.config import EngineConfig
from engine.model_manager import GGUF_MAGIC
from engine.server import create_app


def _make_app(tmp_path: Path):
    cfg = EngineConfig(
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    return create_app(config=cfg, seed_demo=True)


def _make_client(tmp_path: Path, ip: str = "127.0.0.1") -> TestClient:
    return TestClient(_make_app(tmp_path), client=(ip, 50000))


def test_system_status_and_director_toggle(tmp_path: Path) -> None:
    with _make_client(tmp_path) as client:
        res = client.get("/api/v1/system/status")
        assert res.status_code == 200
        data = res.json()
        assert data["mode"] == "live"
        assert "actor" in data and "director" in data
        assert data["director"]["enabled"] is True

        res_off = client.patch("/api/v1/system/director", json={"enabled": False})
        assert res_off.status_code == 200
        assert res_off.json()["enabled"] is False
        assert res_off.json()["status"] == "disabled"


def test_personas_characters_stories_and_export(tmp_path: Path) -> None:
    with _make_client(tmp_path) as client:
        # Multi-persona utente
        p_res = client.post(
            "/api/v1/personas",
            json={"name": "Davide Neri", "role_summary": "Scrittore", "is_default": True},
        )
        assert p_res.status_code == 201
        persona_id = p_res.json()["id"]

        # Crea storia con quel personaggio utente
        s_res = client.post(
            "/api/v1/stories",
            json={"title": "Notte <Sicura>", "user_persona_id": persona_id},
        )
        assert s_res.status_code == 201
        story = s_res.json()
        assert story["user_persona_id"] == persona_id

        # Attiva Esplicito ON + cambia stile
        patch_res = client.patch(
            f"/api/v1/stories/{story['id']}/settings",
            json={"explicit_mode": True, "literary_style": "noir"},
        )
        assert patch_res.status_code == 200
        assert patch_res.json()["settings"]["explicit_mode"] is True

        # Streaming senza modello attivo -> 503 ACTOR_NOT_READY in italiano
        stream_res = client.post(
            f"/api/v1/stories/{story['id']}/messages/stream",
            json={"content": "Provo a inviare un turno."},
        )
        assert stream_res.status_code == 503
        assert stream_res.json()["error"]["code"] == "ACTOR_NOT_READY"

        # Esportazione HTML deve fare escaping contro XSS
        exp_html = client.get(f"/api/v1/stories/{story['id']}/export?format=html")
        assert exp_html.status_code == 200
        assert "Notte &lt;Sicura&gt;" in exp_html.text
        assert "Notte <Sicura>" not in exp_html.text

        # Esportazione Markdown e TXT
        assert client.get(f"/api/v1/stories/{story['id']}/export?format=md").status_code == 200
        assert client.get(f"/api/v1/stories/{story['id']}/export?format=txt").status_code == 200


def test_remote_pin_security_and_rate_limit(tmp_path: Path) -> None:
    app = _make_app(tmp_path)
    with TestClient(app, client=("127.0.0.1", 50000)) as pc_client:
        # Localhost può leggere config PIN e attivare la LAN
        cfg_res = pc_client.get("/api/v1/remote/config")
        assert cfg_res.status_code == 200
        assert cfg_res.json()["enabled"] is False

        # Prima di attivare la LAN, lo smartphone su Wi-Fi riceve 403 LAN_DISABLED
        phone_client = TestClient(app, client=("192.168.1.99", 50001))
        assert phone_client.get("/api/v1/stories").status_code == 403

        # Attiva la LAN dal PC
        tog = pc_client.post("/api/v1/remote/toggle", json={"enabled": True})
        assert tog.status_code == 200
        pin_clean = tog.json()["pin_display"].replace("-", "")

        # IP pubblico esterno SEMPRE bloccato (mai esposto su Internet)
        public_client = TestClient(app, client=("8.8.8.8", 50002))
        assert public_client.get("/api/v1/stories").status_code == 403

        # Smartphone su LAN non può leggere /remote/config (solo localhost!) e richiede PIN su /stories
        assert phone_client.get("/api/v1/remote/config").status_code == 403
        assert phone_client.get("/api/v1/stories").status_code == 401

        # Sblocco corretto con PIN -> cookie HttpOnly emesso -> /stories ora autorizzato!
        ok_auth = phone_client.post("/api/v1/remote/auth", json={"pin": pin_clean})
        assert ok_auth.status_code == 200
        assert phone_client.get("/api/v1/stories").status_code == 200

        # Un secondo dispositivo LAN che sbaglia 5 volte il PIN viene bloccato (429 PIN_RATE_LIMITED)
        attacker_lan = TestClient(app, client=("192.168.1.120", 50003))
        for _ in range(4):
            bad = attacker_lan.post("/api/v1/remote/auth", json={"pin": "000000"})
            assert bad.status_code == 401
        blocked = attacker_lan.post("/api/v1/remote/auth", json={"pin": "000000"})
        assert blocked.status_code == 429
        assert blocked.json()["error"]["code"] == "PIN_RATE_LIMITED"

        # Rigenera PIN personalizzato dal PC -> revoca sessione smartphone precedente!
        regen = pc_client.post("/api/v1/remote/pin/regenerate", json={"custom_pin": "654321"})
        assert regen.status_code == 200
        assert regen.json()["pin_display"] == "654-321"
        assert phone_client.get("/api/v1/stories").status_code == 401


def test_models_catalog_and_import_endpoint(tmp_path: Path) -> None:
    with _make_client(tmp_path) as client:
        cat = client.get("/api/v1/models/catalog")
        assert cat.status_code == 200
        assert len(cat.json()) >= 5

        gguf = tmp_path / "locale.gguf"
        gguf.write_bytes(GGUF_MAGIC + b"\x03\x00\x00\x00" + b"\x00" * 1024)
        imp = client.post(
            "/api/v1/models/import",
            json={"file_path": str(gguf), "role": "actor", "display_name": "Locale Test"},
        )
        assert imp.status_code == 201
        model_id = imp.json()["id"]

        # Attivazione senza binario llama-server -> stato pulito missing_runtime (nessun crash)
        act = client.post("/api/v1/models/activate", json={"model_id": model_id, "role": "actor"})
        assert act.status_code == 200
        assert act.json()["instance_status"] in ("missing_runtime", "ready", "stopped")


def test_real_sse_streaming_and_director_update(tmp_path: Path) -> None:
    """Verifica streaming SSE reale + aggiornamento memoria Regista su server HTTP locale di test."""
    import json
    import threading
    from http.server import BaseHTTPRequestHandler, HTTPServer

    class FakeLlamaHandler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: object) -> None:
            return

        def do_POST(self) -> None:
            length = int(self.headers.get("Content-Length", "0"))
            body = json.loads(self.rfile.read(length).decode("utf-8"))
            if body.get("stream"):
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                for token in ("*Sorrise piano.* ", "«Ben tornato ", "a Venezia.»"):
                    chunk = json.dumps({"choices": [{"delta": {"content": token}}]})
                    self.wfile.write(f"data: {chunk}\n\n".encode("utf-8"))
                    self.wfile.flush()
                self.wfile.write(b"data: [DONE]\n\n")
                self.wfile.flush()
            else:
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                reply = {
                    "choices": [
                        {
                            "message": {
                                "content": json.dumps(
                                    {
                                        "summary": "Riassunto aggiornato dal Regista.",
                                        "director_notes": "Tono misterioso confermato.",
                                    }
                                )
                            }
                        }
                    ]
                }
                self.wfile.write(json.dumps(reply).encode("utf-8"))

    server = HTTPServer(("127.0.0.1", 0), FakeLlamaHandler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    try:
        app = _make_app(tmp_path)
        orch = app.state.orchestrator
        orch.actor.port = port
        orch.actor.status = "ready"
        orch.actor.is_process_alive = lambda: True  # type: ignore[method-assign]
        orch.director.port = port
        orch.director.status = "ready"
        orch.director.is_process_alive = lambda: True  # type: ignore[method-assign]

        with TestClient(app, client=("127.0.0.1", 50000)) as client:
            res = client.post(
                "/api/v1/stories/story_venezia_01/messages/stream",
                json={"content": "Sono appena arrivato.", "user_persona_id": "persona_giornalista"},
            )
            assert res.status_code == 200
            body_text = res.text
            assert "event: message_start" in body_text
            assert "event: token" in body_text
            assert "event: message_done" in body_text
            assert "event: director_status" in body_text
            assert "Ben tornato a Venezia." in body_text

            story = client.get("/api/v1/stories/story_venezia_01").json()
            assert story["messages"][-2]["speaker_id"] == "persona_giornalista"
            assert story["messages"][-1]["variants"][0] == "*Sorrise piano.* «Ben tornato a Venezia.»"
            assert story["memory"]["summary"] == "Riassunto aggiornato dal Regista."
    finally:
        server.shutdown()
        server.server_close()


def test_bootstrap_and_ui_serving(tmp_path: Path) -> None:
    app = _make_app(tmp_path)
    with TestClient(app, client=("127.0.0.1", 50000)) as pc_client:
        # Interfaccia statica servita correttamente su /
        idx = pc_client.get("/")
        assert idx.status_code == 200
        assert "AI Chara-Play" in idx.text

        # Bootstrap localhost include dati SQLite + QR SVG reale (senza PIN dentro il QR)
        boot = pc_client.get("/api/v1/bootstrap")
        assert boot.status_code == 200
        data = boot.json()
        assert data["is_localhost"] is True
        assert data["system"]["mode"] == "live"
        assert len(data["personas"]) >= 2
        assert len(data["stories"]) >= 2
        assert data["remote"] is not None
        assert "<svg" in data["remote"]["qr_svg"]
        pin_clean = data["remote"]["pin_display"].replace("-", "")
        assert pin_clean not in data["remote"]["qr_svg"]

        # Abilita LAN, sblocca smartphone e verifica che bootstrap LAN NON esponga mai remote/PIN
        pc_client.post("/api/v1/remote/toggle", json={"enabled": True})
        phone = TestClient(app, client=("192.168.1.55", 50010))
        assert phone.get("/api/v1/bootstrap").status_code == 401
        assert phone.post("/api/v1/remote/auth", json={"pin": pin_clean}).status_code == 200
        phone_boot = phone.get("/api/v1/bootstrap")
        assert phone_boot.status_code == 200
        assert phone_boot.json()["is_localhost"] is False
        assert phone_boot.json()["remote"] is None
