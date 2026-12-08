"""Punto di avvio del server locale AI Chara-Play (`python -m engine.run`)."""

from __future__ import annotations

import argparse
import sys

import uvicorn

from engine.config import EngineConfig, detect_lan_ip
from engine.server import create_app


def main() -> None:
    parser = argparse.ArgumentParser(description="Avvia il motore locale AI Chara-Play.")
    parser.add_argument(
        "--lan",
        action="store_true",
        help="Ascolta anche sulla rete Wi-Fi locale (protetto da PIN per gli smartphone).",
    )
    parser.add_argument(
        "--port",
        type=int,
        default=8765,
        help="Porta locale del server (predefinita: 8765).",
    )
    parser.add_argument(
        "--desktop",
        action="store_true",
        help="Avvia AI Chara-Play nella finestra desktop nativa senza cornice (pywebview / WebView2).",
    )
    args = parser.parse_args()

    cfg = EngineConfig(app_host="0.0.0.0" if args.lan else "127.0.0.1", app_port=args.port)
    app = create_app(config=cfg)

    if args.desktop:
        from engine.desktop_shell import run_desktop_app

        raise SystemExit(run_desktop_app(app, cfg))

    print("============================================================")
    print(" AI Chara-Play — Motore Locale Avviato")
    print(f" PC Locale : http://127.0.0.1:{cfg.app_port}/")
    if args.lan:
        print(f" Rete LAN  : pronto su http://{detect_lan_ip()}:{cfg.app_port}/ (bloccato finché non lo attivi da Collega Smartphone)")
    else:
        print(" Rete LAN  : disattivata (solo questo PC)")
    print("============================================================")

    server = uvicorn.Server(
        uvicorn.Config(app, host=cfg.app_host, port=cfg.app_port, log_level="warning")
    )

    def _request_shutdown() -> None:
        server.should_exit = True

    app.state.request_shutdown = _request_shutdown
    app.state.desktop_shell = False
    try:
        server.run()
    except KeyboardInterrupt:
        sys.exit(0)


if __name__ == "__main__":
    main()
