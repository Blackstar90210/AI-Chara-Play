"""Esportazione delle storie in Markdown (.md), Testo (.txt) e HTML stampabile (.html)."""

from __future__ import annotations

import html
import re
from typing import Any


STYLE_LABELS: dict[str, str] = {
    "classico": "Classico / Ottocentesco",
    "gotico": "Gotico",
    "noir": "Noir",
    "fantasy_epico": "Fantasy Epico",
    "intimista": "Intimista",
    "contemporaneo": "Contemporaneo",
    "personalizzato": "Personalizzato",
}


def _slugify(title: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", (title or "").lower()).strip("-")
    return slug or "storia"


def export_story(story: dict[str, Any], fmt: str) -> tuple[str, str, str]:
    """Restituisce (filename, media_type, content)."""
    fmt = (fmt or "md").lower()
    title = str(story.get("title") or "Storia")
    settings = story.get("settings") or {}
    style_key = str(settings.get("literary_style") or "gotico")
    style_label = STYLE_LABELS.get(style_key, style_key)
    explicit_on = bool(settings.get("explicit_mode"))
    slug = _slugify(title)
    messages = story.get("messages") or []

    if fmt == "txt":
        lines = [
            title.upper(),
            f"Stile: {style_label} | Esplicito: {'ON' if explicit_on else 'OFF'}",
            "=" * 60,
            "",
        ]
        for msg in messages:
            text = (msg.get("variants") or [""])[int(msg.get("active_variant", 0))]
            lines.append(f"[{msg.get('speaker_name', 'Personaggio')} — {msg.get('timestamp', '')}]")
            lines.append(text)
            lines.append("")
        return f"{slug}.txt", "text/plain; charset=utf-8", "\n".join(lines)

    if fmt == "html":
        blocks: list[str] = []
        for msg in messages:
            raw_text = (msg.get("variants") or [""])[int(msg.get("active_variant", 0))]
            safe_text = html.escape(raw_text)
            safe_text = re.sub(r"\*([^*]+)\*", r"<em>\1</em>", safe_text)
            blocks.append(
                f'<article class="turn"><h3>{html.escape(str(msg.get("speaker_name", "")))}</h3>'
                f"<p>{safe_text}</p></article>"
            )
        doc = f"""<!DOCTYPE html>
<html lang="it">
<head>
<meta charset="utf-8">
<title>{html.escape(title)} — AI Chara-Play</title>
<style>
  body {{ font-family: Georgia, serif; max-width: 720px; margin: 40px auto; padding: 0 20px; color: #222; line-height: 1.75; }}
  h1 {{ border-bottom: 1px solid #ccc; padding-bottom: 10px; }}
  .meta {{ color: #666; font-family: sans-serif; font-size: 13px; margin-bottom: 28px; }}
  .turn {{ margin-bottom: 22px; }}
  .turn h3 {{ font-family: sans-serif; font-size: 14px; margin: 0 0 6px; color: #6e4e1f; }}
  .turn p {{ margin: 0; white-space: pre-wrap; }}
  em {{ color: #555; }}
</style>
</head>
<body>
  <h1>{html.escape(title)}</h1>
  <div class="meta">Stile letterario: {html.escape(style_label)} · Modalità Esplicita: {'Attiva' if explicit_on else 'Disattiva'} · Esportato da AI Chara-Play</div>
  {"".join(blocks)}
</body>
</html>"""
        return f"{slug}.html", "text/html; charset=utf-8", doc

    # Default: Markdown
    md = [
        f"# {title}",
        "",
        f"> **Stile letterario:** {style_label}  ",
        f"> **Modalità Esplicita:** {'ON' if explicit_on else 'OFF'}",
        "",
        "---",
        "",
    ]
    for msg in messages:
        text = (msg.get("variants") or [""])[int(msg.get("active_variant", 0))]
        md.append(f"### {msg.get('speaker_name', 'Personaggio')}")
        md.append("")
        md.append(text)
        md.append("")
    return f"{slug}.md", "text/markdown; charset=utf-8", "\n".join(md)
