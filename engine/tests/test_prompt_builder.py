"""Test su paletti di regia, anti-impersonazione, Esplicito ON/OFF, Lorebook e budget token."""

from pathlib import Path

from engine.database import Database
from engine.prompt_builder import build_actor_prompt, build_director_prompt


def test_actor_prompt_paletti_explicit_and_lore(tmp_path: Path) -> None:
    db = Database(tmp_path / "prompt.db", seed_demo=True)
    story = db.get_story("story_venezia_01")
    assert story is not None
    speaker = db.get_character("char_elena")
    assert speaker is not None
    active_chars = [db.get_character(cid) for cid in story["active_character_ids"]]
    active_chars = [c for c in active_chars if c is not None]
    user_persona = db.get_persona(story["user_persona_id"])
    assert user_persona is not None

    # Modalità Esplicita OFF
    built_sfw = build_actor_prompt(
        story=story,
        speaker=speaker,
        active_characters=active_chars,
        user_persona=user_persona,
        all_user_personas=db.list_personas(),
        scenario=db.get_scenario(story["scenario_id"]),
    )
    sys_sfw = built_sfw.messages[0]["content"]
    assert "MODALITÀ ESPLICITA: DISATTIVA" in sys_sfw
    assert "ANTI-IMPERSONAZIONE" in sys_sfw
    assert "Matteo Ferri" in sys_sfw
    assert "Giulia Visconti" in sys_sfw
    # Entrambe le voci Lorebook (diario citato + fermaglio always_active) devono attivarsi
    assert "lore_01" in built_sfw.activated_lore_ids
    assert "lore_02" in built_sfw.activated_lore_ids

    # Modalità Esplicita ON + Stile Personalizzato
    story_nsfw = db.update_story_settings(
        "story_venezia_01",
        {
            "explicit_mode": True,
            "literary_style": "personalizzato",
            "custom_style_prompt": "Prosa asciutta e magnetica da romanzo italiano.",
        },
    )
    assert story_nsfw is not None
    built_nsfw = build_actor_prompt(
        story=story_nsfw,
        speaker=speaker,
        active_characters=active_chars,
        user_persona=user_persona,
        all_user_personas=db.list_personas(),
        scenario=db.get_scenario(story_nsfw["scenario_id"]),
    )
    sys_nsfw = built_nsfw.messages[0]["content"]
    assert "MODALITÀ ESPLICITA: ATTIVA" in sys_nsfw
    assert "Prosa asciutta e magnetica" in sys_nsfw


def test_actor_prompt_respects_token_budget(tmp_path: Path) -> None:
    db = Database(tmp_path / "budget.db", seed_demo=True)
    sid = "story_venezia_01"
    for i in range(40):
        db.append_message(
            sid,
            "user" if i % 2 == 0 else "assistant",
            "persona_viaggiatore",
            "Matteo",
            "MF",
            "#888",
            f"Turno lungo numero {i}: " + ("parole narrative in italiano " * 35),
        )
    story = db.get_story(sid)
    assert story is not None
    speaker = db.get_character("char_elena")
    assert speaker is not None
    persona = db.get_persona(story["user_persona_id"])
    assert persona is not None

    budget = 2600
    built = build_actor_prompt(
        story=story,
        speaker=speaker,
        active_characters=[speaker],
        user_persona=persona,
        all_user_personas=db.list_personas(),
        scenario=None,
        context_budget_tokens=budget,
    )
    # Deve aver tagliato i turni vecchi mantenendo comunque il system prompt e i turni recenti
    assert len(built.messages) < len(story["messages"])
    assert "Turno lungo numero 39" in built.messages[-1]["content"]
    assert built.estimated_input_tokens <= budget


def test_director_prompt_structure(tmp_path: Path) -> None:
    db = Database(tmp_path / "dir.db", seed_demo=True)
    story = db.get_story("story_venezia_01")
    assert story is not None
    msgs = build_director_prompt(story)
    assert len(msgs) == 2
    assert msgs[0]["role"] == "system"
    assert "JSON" in msgs[0]["content"]
    assert "Diario di San Samuele" in msgs[1]["content"]
