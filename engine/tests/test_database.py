"""Test automatici sul database SQLite locale (engine/database.py)."""

from pathlib import Path

from engine.database import Database


def test_seed_and_multi_user_personas(tmp_path: Path) -> None:
    db = Database(tmp_path / "test.db", seed_demo=True)

    personas = db.list_personas()
    assert len(personas) == 2
    assert any(p["is_default"] for p in personas)

    # Crea una terza identità utente e impostala come predefinita
    p3 = db.create_persona({"name": "Marco Valeri", "role_summary": "Esploratore", "is_default": True})
    assert p3["is_default"] is True
    assert db.get_persona(None)["id"] == p3["id"]

    # Crea una storia con p3 e poi elimina p3 -> la storia passa al predefinito superstite
    story = db.create_story({"title": "Storia di prova", "user_persona_id": p3["id"]})
    assert story["user_persona_id"] == p3["id"]

    ok, _ = db.delete_persona(p3["id"])
    assert ok is True
    reloaded = db.get_story(story["id"])
    assert reloaded is not None
    assert reloaded["user_persona_id"] != p3["id"]

    # Elimina fino all'ultima rimasta e verifica protezione
    remaining = db.list_personas()
    assert len(remaining) == 2
    assert db.delete_persona(remaining[1]["id"])[0] is True
    last_id = db.list_personas()[0]["id"]
    ok_last, msg_last = db.delete_persona(last_id)
    assert ok_last is False
    assert "almeno un" in msg_last


def test_messages_variants_edit_and_rewind(tmp_path: Path) -> None:
    db = Database(tmp_path / "chat.db", seed_demo=True)
    story = db.list_stories()[0]
    sid = story["id"]
    initial_count = len(story["messages"])

    m_user = db.append_message(sid, "user", "persona_viaggiatore", "Matteo", "MF", "#888", "Ciao!")
    m_ai = db.append_message(sid, "assistant", "char_elena", "Elena", "EV", "#D4A359", "Prima risposta.")

    # Aggiungi variante e cambia variante attiva
    m_var = db.add_message_variant(sid, m_ai["id"], "Seconda risposta.")
    assert m_var is not None
    assert len(m_var["variants"]) == 2
    assert m_var["active_variant"] == 1

    m_back = db.set_message_variant(sid, m_ai["id"], 0)
    assert m_back is not None and m_back["active_variant"] == 0

    # Modifica messaggio
    m_edited = db.edit_message(sid, m_user["id"], "Ciao, tutto bene?")
    assert m_edited is not None
    assert m_edited["variants"][0] == "Ciao, tutto bene?"

    # Rewind al messaggio dell'utente (rimuove la risposta AI successiva)
    rewound = db.rewind_story(sid, m_user["id"])
    assert rewound is not None
    assert len(rewound["messages"]) == initial_count + 1
    assert rewound["messages"][-1]["id"] == m_user["id"]
