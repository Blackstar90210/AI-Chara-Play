"""Punto di avvio del server locale AI Chara-Play (`python -m engine.run`)."""

from __future__ import annotations

import argparse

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
    args = parser.parse_args()

    cfg = EngineConfig(app_host="0.0.0.0" if args.lan else "127.0.0.1", app_port=args.port)
    app = create_app(config=cfg)

    print("============================================================")
    print(" AI Chara-Play — Motore Locale Avviato")
    print(f" PC Locale : http://127.0.0.1:{cfg.app_port}/")
    if args.lan:
        print(f" Rete LAN  : pronto su http://{detect_lan_ip()}:{cfg.app_port}/ (bloccato finché non lo attivi da Collega Smartphone)")
    else:
        print(" Rete LAN  : disattivata (solo questo PC)")
    print("============================================================")

    uvicorn.run(app, host=cfg.app_host, port=cfg.app_port, log_level="warning")


if __name__ == "__main__":
    main()
