"""Motore deterministico di paletti, stili letterari, Lorebook e budget di token (italiano)."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any


STYLE_INSTRUCTIONS: dict[str, str] = {
    "classico": (
        "Stile letterario Classico / Ottocentesco: prosa elegante e scorrevole, "
        "lessico curato e naturale, ritmo posato, attenzione alle atmosfere e alle sfumature psicologiche."
    ),
    "gotico": (
        "Stile letterario Gotico: luci fioche, ombre, tensione sottile, dettagli sensoriali "
        "evocativi e senso di mistero senza cadere nel melodramma artificiale."
    ),
    "noir": (
        "Stile letterario Noir: frasi asciutte e incisive, dialoghi taglienti, realismo disincantato, "
        "sospetto costante e atmosfera notturna."
    ),
    "fantasy_epico": (
        "Stile letterario Fantasy Epico: tono solenne ma leggibile, senso della storia e del mondo, "
        "immagini evocative e dialoghi dignitosi."
    ),
    "intimista": (
        "Stile letterario Intimista: focus ravvicinato su sguardi, silenzi, esitazioni, respiro e "
        "risonanza emotiva autentica tra i personaggi."
    ),
    "contemporaneo": (
        "Stile letterario Contemporaneo: italiano vivo, moderno e diretto, dialoghi spontanei "
        "e azioni essenziali senza arcaismi."
    ),
}

LENGTH_PRESETS: dict[str, tuple[str, int]] = {
    "short": ("Scrivi una risposta breve e scattante (1–2 paragrafi concisi).", 220),
    "medium": ("Scrivi una risposta equilibrata (2–4 paragrafi curati, alternando azioni e dialogo).", 460),
    "long": ("Scrivi una risposta estesa e letteraria (4–6 paragrafi ricchi di dettagli e dialogo).", 780),
}

CREATIVITY_PRESETS: dict[str, tuple[float, float]] = {
    "precise": (0.62, 0.88),
    "balanced": (0.80, 0.92),
    "vivid": (0.96, 0.96),
}


@dataclass(frozen=True)
class BuiltPrompt:
    messages: list[dict[str, str]]
    max_tokens: int
    temperature: float
    top_p: float
    activated_lore_ids: list[str]
    estimated_input_tokens: int


def estimate_tokens(text: str) -> int:
    """Stima conservativa dei token per testo italiano (~3.6 caratteri/token)."""
    if not text:
        return 0
    return max(1, int(len(text) / 3.6) + 1)


def select_active_lore(
    lorebook: list[dict[str, Any]],
    recent_messages: list[dict[str, Any]],
    scan_last_n: int = 6,
) -> list[dict[str, Any]]:
    """Seleziona le voci Lorebook abilitate (sempre attive o attivate da parole chiave)."""
    recent_text = " ".join(
        (m["variants"][m["active_variant"]] if m.get("variants") else "")
        for m in recent_messages[-scan_last_n:]
    ).lower()

    selected: list[dict[str, Any]] = []
    for entry in lorebook:
        if not entry.get("enabled", True):
            continue
        if entry.get("always_active"):
            selected.append(entry)
            continue
        keywords = entry.get("keywords") or []
        if any(str(k).strip().lower() in recent_text for k in keywords if str(k).strip()):
            selected.append(entry)
    return selected


def build_actor_prompt(
    story: dict[str, Any],
    speaker: dict[str, Any],
    active_characters: list[dict[str, Any]],
    user_persona: dict[str, Any],
    all_user_personas: list[dict[str, Any]],
    scenario: dict[str, Any] | None,
    context_budget_tokens: int = 8192,
) -> BuiltPrompt:
    """Compone il prompt deterministico per l'AI Attore rispettando paletti e budget token."""
    settings = story.get("settings") or {}
    explicit_mode = bool(settings.get("explicit_mode", False))
    literary_style = str(settings.get("literary_style", "gotico"))
    custom_style = str(settings.get("custom_style_prompt", "")).strip()
    pov = str(settings.get("pov", "third_person"))
    response_length = str(settings.get("response_length", "medium"))
    creativity = str(settings.get("creativity", "balanced"))

    length_hint, max_tokens = LENGTH_PRESETS.get(response_length, LENGTH_PRESETS["medium"])
    temperature, top_p = CREATIVITY_PRESETS.get(creativity, CREATIVITY_PRESETS["balanced"])

    # 1. Regole fondanti e lingua italiana
    sections: list[str] = [
        "Sei l'AI Attore di una sessione di roleplay narrativo in lingua italiana.",
        "Scrivi SEMPRE in italiano naturale, curato e grammaticalmente impeccabile.",
        "Usa *corsivo tra asterischi* per azioni, gesti e descrizioni, e «virgolette caporali» per i dialoghi.",
    ]

    # 2. Regola anti-impersonazione utente (supporta più identità dell'utente!)
    protected_names = sorted(
        {str(p["name"]).strip() for p in all_user_personas if p.get("name")}
        | {str(user_persona.get("name", "")).strip()}
    )
    protected_names = [n for n in protected_names if n]
    sections.append(
        "REGOLA INVIOLABILE ANTI-IMPERSONAZIONE: Non scrivere MAI azioni, pensieri, decisioni o battute "
        f"del personaggio dell'utente ({', '.join(protected_names)}). "
        "Descrivi soltanto il/i tuo/i personaggio/i AI e lascia sempre all'utente il controllo del proprio personaggio."
    )

    # 3. Modalità Esplicita ON / OFF
    if explicit_mode:
        sections.append(
            "MODALITÀ ESPLICITA: ATTIVA (adulti consenzienti). "
            "Puoi narrare scene sensuali o sessualmente esplicite in modo diretto, realistico e letterariamente curato, "
            "mantenendo sempre il consenso tra adulti, la coerenza psicologica dei personaggi e la qualità della prosa italiana."
        )
    else:
        sections.append(
            "MODALITÀ ESPLICITA: DISATTIVA. "
            "Mantieni un registro narrativo, drammatico o romantico senza descrizioni sessualmente esplicite."
        )

    # 4. Stile Letterario, POV e lunghezza
    if literary_style == "personalizzato" and custom_style:
        sections.append(f"STILE LETTERARIO PERSONALIZZATO: {custom_style}")
    else:
        sections.append(STYLE_INSTRUCTIONS.get(literary_style, STYLE_INSTRUCTIONS["gotico"]))

    pov_hint = (
        "Usa la prima persona singolare dal punto di vista del personaggio AI che risponde."
        if pov == "first_person"
        else "Usa la terza persona narrativa in stile romanzo."
    )
    sections.append(f"{pov_hint} {length_hint}")

    # 5. Scheda del personaggio che risponde + eventuali altri personaggi in scena
    sections.append(
        "PERSONAGGIO CHE INTERPRETI ORA:\n"
        f"- Nome: {speaker.get('name', 'Personaggio')}\n"
        f"- Ruolo: {speaker.get('subtitle', '')}\n"
        f"- Aspetto: {speaker.get('appearance', '')}\n"
        f"- Personalità: {speaker.get('personality', '')}\n"
        f"- Modo di parlare: {speaker.get('speech_style', '')}\n"
        f"- Confini e paletti: {speaker.get('boundaries', '')}"
    )

    others = [c for c in active_characters if c.get("id") != speaker.get("id")]
    if others:
        others_txt = "\n".join(
            f"- {c.get('name')}: {c.get('subtitle', '')} ({c.get('personality', '')[:140]})"
            for c in others
        )
        sections.append(
            "ALTRI PERSONAGGI AI PRESENTI IN SCENA (puoi riferirti a loro o farli interagire brevemente se naturale):\n"
            + others_txt
        )

    # 6. Scheda del Personaggio Utente attivo
    sections.append(
        "PERSONAGGIO DELL'UTENTE CON CUI STAI INTERAGENDO:\n"
        f"- Nome: {user_persona.get('name', 'Utente')}\n"
        f"- Ruolo: {user_persona.get('role_summary', '')}\n"
        f"- Aspetto: {user_persona.get('appearance', '')}"
    )

    # 7. Scenario
    if scenario:
        sections.append(
            "SCENARIO E ATMOSFERA:\n"
            f"- Luogo: {scenario.get('setting', '')}\n"
            f"- Atmosfera: {scenario.get('atmosphere', '')}\n"
            f"- Premessa: {scenario.get('opening_premise', '')}"
        )

    # 8. Memoria & Appunti del Regista
    memory = story.get("memory") or {}
    if memory.get("summary") or memory.get("director_notes"):
        sections.append(
            "MEMORIA DELLA STORIA E APPUNTI DI REGIA:\n"
            f"- Riassunto: {memory.get('summary', '')}\n"
            f"- Indicazioni di regia: {memory.get('director_notes', '')}"
        )

    # 9. Lorebook attivato
    story_messages = story.get("messages") or []
    active_lore = select_active_lore(story.get("lorebook") or [], story_messages)
    if active_lore:
        lore_lines = "\n".join(f"- {e['title']}: {e['content']}" for e in active_lore)
        sections.append("DETTAGLI LOREBOOK ATTIVI:\n" + lore_lines)

    system_prompt = "\n\n".join(sections)

    # 10. Gestione budget token per la cronologia chat
    reserved_for_reply = max_tokens + 256
    available_for_history = max(600, context_budget_tokens - estimate_tokens(system_prompt) - reserved_for_reply)

    history_msgs: list[dict[str, str]] = []
    used_tokens = 0
    for msg in reversed(story_messages):
        variants = msg.get("variants") or []
        idx = int(msg.get("active_variant", 0))
        text = variants[idx] if 0 <= idx < len(variants) else ""
        if not text:
            continue
        speaker_prefix = f"[{msg.get('speaker_name', 'Personaggio')}]: "
        formatted = speaker_prefix + text
        tok = estimate_tokens(formatted) + 6
        if used_tokens + tok > available_for_history and history_msgs:
            break
        used_tokens += tok
        role = "user" if msg.get("role") == "user" else "assistant"
        history_msgs.append({"role": role, "content": formatted})

    history_msgs.reverse()

    final_messages = [{"role": "system", "content": system_prompt}, *history_msgs]
    total_estimated = estimate_tokens(system_prompt) + used_tokens

    return BuiltPrompt(
        messages=final_messages,
        max_tokens=max_tokens,
        temperature=temperature,
        top_p=top_p,
        activated_lore_ids=[e["id"] for e in active_lore],
        estimated_input_tokens=total_estimated,
    )


def build_director_prompt(story: dict[str, Any], max_recent_turns: int = 8) -> list[dict[str, str]]:
    """Compone il prompt leggero in italiano per l'AI Regista (CPU/RAM) in background."""
    memory = story.get("memory") or {}
    recent = (story.get("messages") or [])[-max_recent_turns:]
    transcript = "\n".join(
        f"- {m.get('speaker_name', 'Personaggio')}: {(m.get('variants') or [''])[int(m.get('active_variant', 0))]}"
        for m in recent
    )

    system_msg = (
        "Sei l'AI Regista di una storia di roleplay in italiano. "
        "Il tuo unico compito è aggiornare in modo conciso e fedele il riassunto degli eventi e gli appunti di regia. "
        "Non inventare fatti non accaduti. Rispondi SOLO in JSON valido con due campi stringa: "
        '{"summary": "...", "director_notes": "..."}'
    )
    user_msg = (
        f"Riassunto attuale:\n{memory.get('summary', '')}\n\n"
        f"Appunti di regia attuali:\n{memory.get('director_notes', '')}\n\n"
        f"Ultimi scambi della storia:\n{transcript}\n\n"
        "Restituisci il JSON aggiornato in italiano (massimo 5 frasi per summary, massimo 2 frasi per director_notes)."
    )
    return [
        {"role": "system", "content": system_msg},
        {"role": "user", "content": user_msg},
    ]
