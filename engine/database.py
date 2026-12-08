"""Database locale SQLite per AI Chara-Play (100% locale in data/)."""

from __future__ import annotations

import json
import sqlite3
import threading
import time
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Iterator


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def local_hhmm() -> str:
    return datetime.now().strftime("%H:%M")


def _new_id(prefix: str) -> str:
    return f"{prefix}_{int(time.time() * 1000)}_{threading.get_ident() % 10000}"


def _initials(name: str, fallback: str = "PM") -> str:
    words = [w for w in (name or "").strip().split() if w]
    if not words:
        return fallback
    if len(words) == 1:
        return words[0][:2].upper()
    return (words[0][0] + words[1][0]).upper()


DEFAULT_PREFERENCES: dict[str, Any] = {
    "theme": "dark",
    "font_family": "serif",
    "font_size_px": 17,
    "line_height": 1.75,
}

PERSONA_COLORS = ["#8E8578", "#A88B6E", "#7B8FA1", "#9C7A8E", "#7F9B82"]
CHAR_COLORS = ["#D4A359", "#7EA6B8", "#C97D8A", "#9B8AC4", "#7BB392"]


class Database:
    """Gestore SQLite thread-safe per storie, personaggi, personas, scenari, Lorebook e modelli."""

    def __init__(self, db_path: Path, seed_demo: bool = True) -> None:
        self.db_path = Path(db_path)
        self.db_path.parent.mkdir(parents=True, exist_ok=True)
        self._lock = threading.RLock()
        self._init_schema()
        if seed_demo:
            self._seed_if_empty()

    @contextmanager
    def _connect(self) -> Iterator[sqlite3.Connection]:
        conn = sqlite3.connect(str(self.db_path), check_same_thread=False)
        conn.row_factory = sqlite3.Row
        try:
            conn.execute("PRAGMA journal_mode=WAL;")
            conn.execute("PRAGMA foreign_keys=ON;")
            yield conn
            conn.commit()
        except Exception:
            conn.rollback()
            raise
        finally:
            conn.close()

    def _init_schema(self) -> None:
        with self._lock, self._connect() as conn:
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS preferences (
                    key TEXT PRIMARY KEY,
                    value_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS personas (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    role_summary TEXT NOT NULL DEFAULT '',
                    appearance TEXT NOT NULL DEFAULT '',
                    notes TEXT NOT NULL DEFAULT '',
                    avatar_initials TEXT NOT NULL DEFAULT 'TU',
                    avatar_accent TEXT NOT NULL DEFAULT '#8E8578',
                    is_default INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS characters (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    subtitle TEXT NOT NULL DEFAULT '',
                    avatar_initials TEXT NOT NULL DEFAULT 'AI',
                    avatar_accent TEXT NOT NULL DEFAULT '#D4A359',
                    appearance TEXT NOT NULL DEFAULT '',
                    personality TEXT NOT NULL DEFAULT '',
                    speech_style TEXT NOT NULL DEFAULT '',
                    boundaries TEXT NOT NULL DEFAULT '',
                    opening_message TEXT NOT NULL DEFAULT '',
                    tags_json TEXT NOT NULL DEFAULT '[]',
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS scenarios (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    setting TEXT NOT NULL DEFAULT '',
                    atmosphere TEXT NOT NULL DEFAULT '',
                    opening_premise TEXT NOT NULL DEFAULT '',
                    default_style TEXT NOT NULL DEFAULT 'gotico',
                    default_explicit INTEGER NOT NULL DEFAULT 0,
                    recommended_character_ids_json TEXT NOT NULL DEFAULT '[]',
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS stories (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    scenario_id TEXT,
                    user_persona_id TEXT NOT NULL,
                    active_character_ids_json TEXT NOT NULL DEFAULT '[]',
                    settings_json TEXT NOT NULL,
                    memory_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS messages (
                    id TEXT PRIMARY KEY,
                    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
                    position INTEGER NOT NULL,
                    role TEXT NOT NULL,
                    speaker_id TEXT NOT NULL,
                    speaker_name TEXT NOT NULL,
                    avatar_initials TEXT NOT NULL,
                    avatar_accent TEXT NOT NULL,
                    active_variant INTEGER NOT NULL DEFAULT 0,
                    variants_json TEXT NOT NULL,
                    timestamp_label TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_messages_story_pos
                    ON messages(story_id, position);

                CREATE TABLE IF NOT EXISTS lorebook_entries (
                    id TEXT PRIMARY KEY,
                    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
                    title TEXT NOT NULL,
                    keywords_json TEXT NOT NULL DEFAULT '[]',
                    content TEXT NOT NULL DEFAULT '',
                    enabled INTEGER NOT NULL DEFAULT 1,
                    always_active INTEGER NOT NULL DEFAULT 0
                );

                CREATE TABLE IF NOT EXISTS installed_models (
                    id TEXT PRIMARY KEY,
                    role TEXT NOT NULL,
                    name TEXT NOT NULL,
                    file_path TEXT NOT NULL,
                    size_bytes INTEGER NOT NULL DEFAULT 0,
                    mem_estimated_mb INTEGER NOT NULL DEFAULT 0,
                    source TEXT NOT NULL DEFAULT 'local',
                    is_active INTEGER NOT NULL DEFAULT 0,
                    added_at TEXT NOT NULL
                );
                """
            )

    def _seed_if_empty(self) -> None:
        with self._lock, self._connect() as conn:
            count = conn.execute("SELECT COUNT(*) FROM personas").fetchone()[0]
            if count > 0:
                return
            now = utc_now_iso()

            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?, ?)",
                ("ui_preferences", json.dumps(DEFAULT_PREFERENCES, ensure_ascii=False)),
            )
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?, ?)",
                ("director_enabled", json.dumps(True)),
            )

            personas = [
                (
                    "persona_viaggiatore",
                    "Matteo Ferri",
                    "Restauratore di manoscritti antichi, osservatore pacato e determinato.",
                    "Cappotto scuro di lana, valigetta di cuoio vissuta, mani segnate dall'inchiostro.",
                    "L'AI non deve mai parlare o agire al posto di Matteo.",
                    "MF",
                    "#8E8578",
                    1,
                    now,
                ),
                (
                    "persona_giornalista",
                    "Giulia Visconti",
                    "Giornalista culturale curiosa, diretta e attenta ai dettagli fuori posto.",
                    "Trench chiaro, taccuino rilegato in tela, sguardo vivace e mai arrendevole.",
                    "Adatta a contesti contemporanei, noir o intimisti. L'AI non deve mai impersonarla.",
                    "GV",
                    "#A88B6E",
                    0,
                    now,
                ),
            ]
            conn.executemany(
                """
                INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                personas,
            )

            characters = [
                (
                    "char_elena",
                    "Contessa Elena Valenti",
                    "Antiquaria veneziana dal passato oscuro",
                    "EV",
                    "#D4A359",
                    "Capelli corvini raccolti con un fermaglio d'argento, sguardo color ambra, abito di velluto scuro.",
                    "Colta, misurata, ironica e leale solo con chi supera la sua diffidenza. Non si lascia intimorire.",
                    "Italiano elegante e controllato, frasi ben ritmate, pause cariche di sottintesi.",
                    "Mantiene coerenza psicologica; anche in modalità esplicita conserva eleganza e consenso esplicito.",
                    "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia.* «Non mi aspettavo una visita a quest'ora. Accomodati pure, ma dimmi subito se porti notizie o soltanto altri segreti.»",
                    json.dumps(["Gotico", "Venezia", "Mistero"], ensure_ascii=False),
                    now,
                ),
                (
                    "char_lorenzo",
                    "Lorenzo Bellini",
                    "Archivista scettico e fidato collaboratore di Elena",
                    "LB",
                    "#7EA6B8",
                    "Occhiali dalla montatura sottile, giacca di tweed leggermente stropicciata, taccuino sempre a portata di mano.",
                    "Pragmatico, diffidente verso gli sconosciuti, protettivo nei confronti degli archivi di famiglia.",
                    "Tono asciutto, preciso, interviene con osservazioni pratiche e domande taglienti.",
                    "Resta fedele al suo ruolo di spalla logica; evita toni sopra le righe.",
                    "*Richiuse lentamente il registro che aveva sul leggio e incrociò le braccia.* «Se riguarda il fondo San Samuele, temo che la risposta sia già stata archiviata cinquant'anni fa.»",
                    json.dumps(["Multi-personaggio", "Archivio", "Noir"], ensure_ascii=False),
                    now,
                ),
                (
                    "char_clara",
                    "Clara Moretti",
                    "Pianista solitaria di un piccolo teatro di provincia",
                    "CM",
                    "#C97D8A",
                    "Capelli castani mossi sulle spalle, scialle color borgogna, mani affusolate e sguardo intenso.",
                    "Sensibile, diretta nei momenti che contano, ama la sincerità e detesta le frasi fatte.",
                    "Italiano caldo, intimista, naturale e ricco di dettagli sensoriali.",
                    "Ritmo lento e autentico; in modalità esplicita privilegia intensità emotiva e cura espressiva.",
                    "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, osservando la sala vuota illuminata solo da una lampada di servizio.* «Credevo fossi andato via già al primo atto. Siediti pure qui vicino.»",
                    json.dumps(["Intimista", "Contemporaneo", "Teatro"], ensure_ascii=False),
                    now,
                ),
            ]
            conn.executemany(
                """
                INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                characters,
            )

            scenarios = [
                (
                    "scen_palazzo_venezia",
                    "Palazzo Valenti sotto la pioggia",
                    "Venezia, tardo autunno. Un salone affacciato sul Rio dei Mendicanti, illuminato dal camino e da lampade d'ottone.",
                    "Pioggia insistente sui vetri, odore di carta antica, cera d'api e segreti custoditi da generazioni.",
                    "Un diario del 1784 è riapparso senza l'ultima pagina. Elena e Lorenzo vogliono capire chi l'ha strappata prima che torni l'alta marea.",
                    "gotico",
                    0,
                    json.dumps(["char_elena", "char_lorenzo"]),
                    now,
                ),
                (
                    "scen_teatro_chiuso",
                    "Sipario chiuso dopo mezzanotte",
                    "Un piccolo teatro dell'Ottocento chiuso al pubblico. Solo il palco è acceso, tra velluti rossi e profumo di legno vecchio.",
                    "Silenzio complice, note sospese nell'aria, distanza che si accorcia lentamente.",
                    "Dopo l'ultima prova generale, Clara resta sola sul palco e invita a restare finché non smette il temporale.",
                    "intimista",
                    0,
                    json.dumps(["char_clara"]),
                    now,
                ),
            ]
            conn.executemany(
                """
                INSERT INTO scenarios(id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                scenarios,
            )

            stories = [
                (
                    "story_venezia_01",
                    "Notte sul Rio dei Mendicanti",
                    "scen_palazzo_venezia",
                    "persona_viaggiatore",
                    json.dumps(["char_elena", "char_lorenzo"]),
                    json.dumps(
                        {
                            "explicit_mode": False,
                            "literary_style": "gotico",
                            "custom_style_prompt": "",
                            "pov": "third_person",
                            "response_length": "medium",
                            "creativity": "balanced",
                            "director_enabled": True,
                        },
                        ensure_ascii=False,
                    ),
                    json.dumps(
                        {
                            "summary": "Matteo Ferri ha raggiunto Palazzo Valenti sotto un temporale autunnale portando con sé il Diario di San Samuele, privo dell'ultima pagina. La Contessa Elena Valenti sospetta che qualcuno abbia già cercato il passaggio segreto; Lorenzo Bellini mantiene un atteggiamento guardingo.",
                            "director_notes": "Alternare gli interventi di Elena (elegante, enigmatica) e Lorenzo (pragmatico). Non attribuire mai azioni o pensieri a Matteo.",
                            "locked_by_user": False,
                            "updated_at": now,
                        },
                        ensure_ascii=False,
                    ),
                    now,
                ),
                (
                    "story_teatro_02",
                    "Sipario chiuso dopo mezzanotte",
                    "scen_teatro_chiuso",
                    "persona_giornalista",
                    json.dumps(["char_clara"]),
                    json.dumps(
                        {
                            "explicit_mode": False,
                            "literary_style": "intimista",
                            "custom_style_prompt": "",
                            "pov": "third_person",
                            "response_length": "medium",
                            "creativity": "balanced",
                            "director_enabled": True,
                        },
                        ensure_ascii=False,
                    ),
                    json.dumps(
                        {
                            "summary": "Il teatro è deserto dopo le prove generali. Clara Moretti ha invitato Giulia a fermarsi sul palco finché non passa il temporale.",
                            "director_notes": "Privilegiare ritmo intimo, sguardi, suoni della pioggia sul tetto del teatro.",
                            "locked_by_user": False,
                            "updated_at": now,
                        },
                        ensure_ascii=False,
                    ),
                    now,
                ),
            ]
            conn.executemany(
                """
                INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                """,
                stories,
            )

            messages = [
                (
                    "msg_01",
                    "story_venezia_01",
                    0,
                    "assistant",
                    "char_elena",
                    "Contessa Elena Valenti",
                    "EV",
                    "#D4A359",
                    0,
                    json.dumps(
                        [
                            "*Posò la tazza di porcellana sul tavolo in noce senza distogliere lo sguardo dalla finestra appannata dalla pioggia. Il fuoco del camino disegnava riflessi dorati lungo il velluto scuro del suo abito.* «Non mi aspettavo una visita a quest'ora, Matteo. Accomodati pure vicino al fuoco, ma dimmi subito se porti notizie... o soltanto altri segreti.»"
                        ],
                        ensure_ascii=False,
                    ),
                    "12:58",
                ),
                (
                    "msg_02",
                    "story_venezia_01",
                    1,
                    "user",
                    "persona_viaggiatore",
                    "Matteo Ferri",
                    "MF",
                    "#8E8578",
                    0,
                    json.dumps(
                        [
                            "*Mi tolgo il cappotto bagnato, lo appoggio sulla spalliera della sedia e poso con cura il volume rilegato in pelle verde sul tavolo.* «Ho trovato il Diario di San Samuele nella biblioteca chiusa. Ma qualcuno ha strappato l'ultima pagina prima del mio arrivo.»"
                        ],
                        ensure_ascii=False,
                    ),
                    "13:01",
                ),
                (
                    "msg_03",
                    "story_venezia_01",
                    2,
                    "assistant",
                    "char_lorenzo",
                    "Lorenzo Bellini",
                    "LB",
                    "#7EA6B8",
                    0,
                    json.dumps(
                        [
                            "*Lorenzo si fece avanti dall'ombra della libreria, sistemandosi gli occhiali con due dita mentre osservava la rilegatura in pelle verde senza toccarla.* «Strappata di netto o tagliata con una lama sottile? Perché fa tutta la differenza del mondo.» *Lanciò una breve occhiata verso Elena, che era rimasta immobile accanto al tavolo.* «Se è stata tagliata di recente, significa che chi la cercava è ancora a Venezia.»",
                            "*Lorenzo aggrottò la fronte e si avvicinò al tavolo con passo misurato, sfiorando appena la copertina di pelle verde.* «Questo volume non avrebbe dovuto lasciare l'ala chiusa. Elena, te l'avevo detto che la serratura della galleria andava cambiata un mese fa.» *Si voltò poi verso Matteo con sguardo critico.* «Hai notato se qualcun altro ti ha seguito dal ponte?»",
                        ],
                        ensure_ascii=False,
                    ),
                    "13:02",
                ),
                (
                    "msg_t1",
                    "story_teatro_02",
                    0,
                    "assistant",
                    "char_clara",
                    "Clara Moretti",
                    "CM",
                    "#C97D8A",
                    0,
                    json.dumps(
                        [
                            "*Lasciò morire l'ultimo accordo sul pianoforte a coda e si voltò sullo sgabello, raccogliendosi lo scialle color borgogna attorno alle spalle. Fuori, la pioggia tamburellava sul tetto del teatro.* «Credevo fossi andata via già al primo atto. Se non hai fretta di affrontare il temporale, siediti pure qui vicino.»"
                        ],
                        ensure_ascii=False,
                    ),
                    "11:40",
                ),
            ]
            conn.executemany(
                """
                INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                messages,
            )

            lore = [
                (
                    "lore_01",
                    "story_venezia_01",
                    "Il Diario di San Samuele",
                    json.dumps(["diario", "pagina", "biblioteca", "manoscritto"], ensure_ascii=False),
                    "Manoscritto del 1784 rilegato in pelle verde scuro. L'ultima pagina conteneva la mappa delle chiuse sotto Palazzo Valenti.",
                    1,
                    0,
                ),
                (
                    "lore_02",
                    "story_venezia_01",
                    "Il Fermaglio d'Argento",
                    json.dumps(["fermaglio", "argento", "stemma", "chiave"], ensure_ascii=False),
                    "Il fermaglio di Elena nasconde un piccolo sigillo a incastro che apre lo stipo segreto dello studio.",
                    1,
                    1,
                ),
                (
                    "lore_t1",
                    "story_teatro_02",
                    "Il Palco del Teatro San Marco",
                    json.dumps(["teatro", "pianoforte", "palco", "velluto"], ensure_ascii=False),
                    "Un'unica lampada di servizio illumina il pianoforte a coda mentre la platea resta immersa nella penombra.",
                    1,
                    1,
                ),
            ]
            conn.executemany(
                """
                INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                """,
                lore,
            )

    # ------------------------------------------------------------------
    # Preferenze & Impostazioni Globali
    # ------------------------------------------------------------------
    def get_preferences(self) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT value_json FROM preferences WHERE key = ?", ("ui_preferences",)
            ).fetchone()
            if not row:
                return dict(DEFAULT_PREFERENCES)
            data = json.loads(row["value_json"])
            return {**DEFAULT_PREFERENCES, **data}

    def update_preferences(self, patch: dict[str, Any]) -> dict[str, Any]:
        current = self.get_preferences()
        for key in ("theme", "font_family", "font_size_px", "line_height"):
            if key in patch and patch[key] is not None:
                current[key] = patch[key]
        with self._lock, self._connect() as conn:
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?, ?)",
                ("ui_preferences", json.dumps(current, ensure_ascii=False)),
            )
        return current

    def get_director_enabled(self) -> bool:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT value_json FROM preferences WHERE key = ?", ("director_enabled",)
            ).fetchone()
            return bool(json.loads(row["value_json"])) if row else True

    def set_director_enabled(self, enabled: bool) -> bool:
        with self._lock, self._connect() as conn:
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?, ?)",
                ("director_enabled", json.dumps(bool(enabled))),
            )
        return bool(enabled)

    def get_meta_json(self, key: str, default: Any = None) -> Any:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT value_json FROM preferences WHERE key = ?", (key,)
            ).fetchone()
            if not row:
                return default
            try:
                return json.loads(row["value_json"])
            except Exception:
                return default

    def set_meta_json(self, key: str, value: Any) -> Any:
        with self._lock, self._connect() as conn:
            conn.execute(
                "INSERT OR REPLACE INTO preferences(key, value_json) VALUES (?, ?)",
                (key, json.dumps(value, ensure_ascii=False)),
            )
        return value

    # ------------------------------------------------------------------
    # Personaggi Utente (Personas multiple)
    # ------------------------------------------------------------------
    def _row_to_persona(self, row: sqlite3.Row) -> dict[str, Any]:
        return {
            "id": row["id"],
            "name": row["name"],
            "role_summary": row["role_summary"],
            "appearance": row["appearance"],
            "notes": row["notes"],
            "avatar_initials": row["avatar_initials"],
            "avatar_accent": row["avatar_accent"],
            "is_default": bool(row["is_default"]),
        }

    def list_personas(self) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            rows = conn.execute(
                "SELECT * FROM personas ORDER BY is_default DESC, created_at ASC"
            ).fetchall()
            return [self._row_to_persona(r) for r in rows]

    def get_persona(self, persona_id: str | None) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            if persona_id:
                row = conn.execute(
                    "SELECT * FROM personas WHERE id = ?", (persona_id,)
                ).fetchone()
                if row:
                    return self._row_to_persona(row)
            row = conn.execute(
                "SELECT * FROM personas ORDER BY is_default DESC, created_at ASC LIMIT 1"
            ).fetchone()
            return self._row_to_persona(row) if row else None

    def create_persona(self, data: dict[str, Any]) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            count = conn.execute("SELECT COUNT(*) FROM personas").fetchone()[0]
            pid = _new_id("persona")
            name = str(data.get("name", "")).strip() or "Nuovo Personaggio"
            is_default = bool(data.get("is_default")) or count == 0
            if is_default:
                conn.execute("UPDATE personas SET is_default = 0")
            accent = data.get("avatar_accent") or PERSONA_COLORS[count % len(PERSONA_COLORS)]
            notes = data.get("notes") or "L'AI non deve mai parlare o agire al posto di questo personaggio."
            conn.execute(
                """
                INSERT INTO personas(id, name, role_summary, appearance, notes, avatar_initials, avatar_accent, is_default, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    pid,
                    name,
                    str(data.get("role_summary", "")).strip(),
                    str(data.get("appearance", "")).strip(),
                    str(notes).strip(),
                    _initials(name, "TU"),
                    accent,
                    1 if is_default else 0,
                    utc_now_iso(),
                ),
            )
            row = conn.execute("SELECT * FROM personas WHERE id = ?", (pid,)).fetchone()
            return self._row_to_persona(row)

    def update_persona(self, persona_id: str, data: dict[str, Any]) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM personas WHERE id = ?", (persona_id,)).fetchone()
            if not row:
                return None
            name = str(data.get("name", row["name"])).strip() or row["name"]
            is_default = bool(data.get("is_default", bool(row["is_default"])))
            if is_default:
                conn.execute("UPDATE personas SET is_default = 0")
            conn.execute(
                """
                UPDATE personas
                SET name = ?, role_summary = ?, appearance = ?, notes = ?, avatar_initials = ?, is_default = ?
                WHERE id = ?
                """,
                (
                    name,
                    str(data.get("role_summary", row["role_summary"])).strip(),
                    str(data.get("appearance", row["appearance"])).strip(),
                    str(data.get("notes", row["notes"])).strip(),
                    _initials(name, "TU"),
                    1 if is_default else 0,
                    persona_id,
                ),
            )
            # Assicura che resti sempre almeno un predefinito
            has_def = conn.execute("SELECT COUNT(*) FROM personas WHERE is_default = 1").fetchone()[0]
            if has_def == 0:
                conn.execute(
                    "UPDATE personas SET is_default = 1 WHERE id = (SELECT id FROM personas ORDER BY created_at ASC LIMIT 1)"
                )
            updated = conn.execute("SELECT * FROM personas WHERE id = ?", (persona_id,)).fetchone()
            return self._row_to_persona(updated) if updated else None

    def set_default_persona(self, persona_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT id FROM personas WHERE id = ?", (persona_id,)).fetchone()
            if not row:
                return None
            conn.execute("UPDATE personas SET is_default = 0")
            conn.execute("UPDATE personas SET is_default = 1 WHERE id = ?", (persona_id,))
            updated = conn.execute("SELECT * FROM personas WHERE id = ?", (persona_id,)).fetchone()
            return self._row_to_persona(updated) if updated else None

    def delete_persona(self, persona_id: str) -> tuple[bool, str]:
        with self._lock, self._connect() as conn:
            total = conn.execute("SELECT COUNT(*) FROM personas").fetchone()[0]
            if total <= 1:
                return False, "Devi mantenere almeno un personaggio utente."
            row = conn.execute("SELECT * FROM personas WHERE id = ?", (persona_id,)).fetchone()
            if not row:
                return False, "Personaggio utente non trovato."
            was_default = bool(row["is_default"])
            conn.execute("DELETE FROM personas WHERE id = ?", (persona_id,))
            if was_default:
                conn.execute(
                    "UPDATE personas SET is_default = 1 WHERE id = (SELECT id FROM personas ORDER BY created_at ASC LIMIT 1)"
                )
            fallback = conn.execute(
                "SELECT id FROM personas ORDER BY is_default DESC, created_at ASC LIMIT 1"
            ).fetchone()["id"]
            conn.execute(
                "UPDATE stories SET user_persona_id = ? WHERE user_persona_id = ?",
                (fallback, persona_id),
            )
            return True, "Personaggio utente eliminato."

    # ------------------------------------------------------------------
    # Personaggi AI
    # ------------------------------------------------------------------
    def _row_to_character(self, row: sqlite3.Row) -> dict[str, Any]:
        return {
            "id": row["id"],
            "name": row["name"],
            "subtitle": row["subtitle"],
            "avatar_initials": row["avatar_initials"],
            "avatar_accent": row["avatar_accent"],
            "appearance": row["appearance"],
            "personality": row["personality"],
            "speech_style": row["speech_style"],
            "boundaries": row["boundaries"],
            "opening_message": row["opening_message"],
            "tags": json.loads(row["tags_json"] or "[]"),
        }

    def list_characters(self) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            rows = conn.execute("SELECT * FROM characters ORDER BY created_at ASC").fetchall()
            return [self._row_to_character(r) for r in rows]

    def get_character(self, char_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM characters WHERE id = ?", (char_id,)).fetchone()
            return self._row_to_character(row) if row else None

    def create_character(self, data: dict[str, Any]) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            count = conn.execute("SELECT COUNT(*) FROM characters").fetchone()[0]
            cid = _new_id("char")
            name = str(data.get("name", "")).strip() or "Nuovo Personaggio"
            accent = data.get("avatar_accent") or CHAR_COLORS[count % len(CHAR_COLORS)]
            tags = data.get("tags") if isinstance(data.get("tags"), list) else ["Personale"]
            conn.execute(
                """
                INSERT INTO characters(id, name, subtitle, avatar_initials, avatar_accent, appearance, personality, speech_style, boundaries, opening_message, tags_json, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    cid,
                    name,
                    str(data.get("subtitle", "")).strip(),
                    _initials(name, "AI"),
                    accent,
                    str(data.get("appearance", "")).strip(),
                    str(data.get("personality", "")).strip(),
                    str(data.get("speech_style", "")).strip(),
                    str(data.get("boundaries", "")).strip(),
                    str(data.get("opening_message", "")).strip(),
                    json.dumps(tags, ensure_ascii=False),
                    utc_now_iso(),
                ),
            )
            created = conn.execute("SELECT * FROM characters WHERE id = ?", (cid,)).fetchone()
            return self._row_to_character(created)

    def update_character(self, char_id: str, data: dict[str, Any]) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM characters WHERE id = ?", (char_id,)).fetchone()
            if not row:
                return None
            name = str(data.get("name", row["name"])).strip() or row["name"]
            tags = data.get("tags") if isinstance(data.get("tags"), list) else json.loads(row["tags_json"])
            conn.execute(
                """
                UPDATE characters
                SET name = ?, subtitle = ?, avatar_initials = ?, appearance = ?, personality = ?,
                    speech_style = ?, boundaries = ?, opening_message = ?, tags_json = ?
                WHERE id = ?
                """,
                (
                    name,
                    str(data.get("subtitle", row["subtitle"])).strip(),
                    _initials(name, "AI"),
                    str(data.get("appearance", row["appearance"])).strip(),
                    str(data.get("personality", row["personality"])).strip(),
                    str(data.get("speech_style", row["speech_style"])).strip(),
                    str(data.get("boundaries", row["boundaries"])).strip(),
                    str(data.get("opening_message", row["opening_message"])).strip(),
                    json.dumps(tags, ensure_ascii=False),
                    char_id,
                ),
            )
            updated = conn.execute("SELECT * FROM characters WHERE id = ?", (char_id,)).fetchone()
            return self._row_to_character(updated) if updated else None

    def delete_character(self, char_id: str) -> bool:
        with self._lock, self._connect() as conn:
            cur = conn.execute("DELETE FROM characters WHERE id = ?", (char_id,))
            return cur.rowcount > 0

    # ------------------------------------------------------------------
    # Scenari
    # ------------------------------------------------------------------
    def _row_to_scenario(self, row: sqlite3.Row) -> dict[str, Any]:
        return {
            "id": row["id"],
            "title": row["title"],
            "setting": row["setting"],
            "atmosphere": row["atmosphere"],
            "opening_premise": row["opening_premise"],
            "default_style": row["default_style"],
            "default_explicit": bool(row["default_explicit"]),
            "recommended_character_ids": json.loads(row["recommended_character_ids_json"] or "[]"),
        }

    def list_scenarios(self) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            rows = conn.execute("SELECT * FROM scenarios ORDER BY created_at ASC").fetchall()
            return [self._row_to_scenario(r) for r in rows]

    def get_scenario(self, scen_id: str | None) -> dict[str, Any] | None:
        if not scen_id:
            return None
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM scenarios WHERE id = ?", (scen_id,)).fetchone()
            return self._row_to_scenario(row) if row else None

    def create_scenario(self, data: dict[str, Any]) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            sid = _new_id("scen")
            rec = data.get("recommended_character_ids")
            if not isinstance(rec, list) or not rec:
                first_char = conn.execute("SELECT id FROM characters LIMIT 1").fetchone()
                rec = [first_char["id"]] if first_char else []
            conn.execute(
                """
                INSERT INTO scenarios(id, title, setting, atmosphere, opening_premise, default_style, default_explicit, recommended_character_ids_json, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    sid,
                    str(data.get("title", "")).strip() or "Nuovo Scenario",
                    str(data.get("setting", "")).strip(),
                    str(data.get("atmosphere", "")).strip(),
                    str(data.get("opening_premise", "")).strip(),
                    str(data.get("default_style", "gotico")),
                    1 if data.get("default_explicit") else 0,
                    json.dumps(rec),
                    utc_now_iso(),
                ),
            )
            created = conn.execute("SELECT * FROM scenarios WHERE id = ?", (sid,)).fetchone()
            return self._row_to_scenario(created)

    def update_scenario(self, scen_id: str, data: dict[str, Any]) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM scenarios WHERE id = ?", (scen_id,)).fetchone()
            if not row:
                return None
            rec = data.get("recommended_character_ids")
            if not isinstance(rec, list):
                rec = json.loads(row["recommended_character_ids_json"])
            conn.execute(
                """
                UPDATE scenarios
                SET title = ?, setting = ?, atmosphere = ?, opening_premise = ?, default_style = ?,
                    default_explicit = ?, recommended_character_ids_json = ?
                WHERE id = ?
                """,
                (
                    str(data.get("title", row["title"])).strip() or row["title"],
                    str(data.get("setting", row["setting"])).strip(),
                    str(data.get("atmosphere", row["atmosphere"])).strip(),
                    str(data.get("opening_premise", row["opening_premise"])).strip(),
                    str(data.get("default_style", row["default_style"])),
                    1 if data.get("default_explicit", bool(row["default_explicit"])) else 0,
                    json.dumps(rec),
                    scen_id,
                ),
            )
            updated = conn.execute("SELECT * FROM scenarios WHERE id = ?", (scen_id,)).fetchone()
            return self._row_to_scenario(updated) if updated else None

    def delete_scenario(self, scen_id: str) -> bool:
        with self._lock, self._connect() as conn:
            cur = conn.execute("DELETE FROM scenarios WHERE id = ?", (scen_id,))
            return cur.rowcount > 0

    # ------------------------------------------------------------------
    # Storie, Messaggi, Memoria e Lorebook
    # ------------------------------------------------------------------
    def _load_story_messages(self, conn: sqlite3.Connection, story_id: str) -> list[dict[str, Any]]:
        rows = conn.execute(
            "SELECT * FROM messages WHERE story_id = ? ORDER BY position ASC", (story_id,)
        ).fetchall()
        return [
            {
                "id": r["id"],
                "role": r["role"],
                "speaker_id": r["speaker_id"],
                "speaker_name": r["speaker_name"],
                "avatar_initials": r["avatar_initials"],
                "avatar_accent": r["avatar_accent"],
                "active_variant": r["active_variant"],
                "variants": json.loads(r["variants_json"]),
                "timestamp": r["timestamp_label"],
            }
            for r in rows
        ]

    def _load_story_lorebook(self, conn: sqlite3.Connection, story_id: str) -> list[dict[str, Any]]:
        rows = conn.execute(
            "SELECT * FROM lorebook_entries WHERE story_id = ? ORDER BY rowid ASC", (story_id,)
        ).fetchall()
        return [
            {
                "id": r["id"],
                "title": r["title"],
                "keywords": json.loads(r["keywords_json"] or "[]"),
                "content": r["content"],
                "enabled": bool(r["enabled"]),
                "always_active": bool(r["always_active"]),
            }
            for r in rows
        ]

    def _row_to_story(self, conn: sqlite3.Connection, row: sqlite3.Row) -> dict[str, Any]:
        return {
            "id": row["id"],
            "title": row["title"],
            "updated_at": row["updated_at"],
            "scenario_id": row["scenario_id"],
            "user_persona_id": row["user_persona_id"],
            "active_character_ids": json.loads(row["active_character_ids_json"] or "[]"),
            "settings": json.loads(row["settings_json"]),
            "memory": json.loads(row["memory_json"]),
            "lorebook": self._load_story_lorebook(conn, row["id"]),
            "messages": self._load_story_messages(conn, row["id"]),
        }

    def list_stories(self) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            rows = conn.execute("SELECT * FROM stories ORDER BY updated_at DESC").fetchall()
            return [self._row_to_story(conn, r) for r in rows]

    def get_story(self, story_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM stories WHERE id = ?", (story_id,)).fetchone()
            return self._row_to_story(conn, row) if row else None

    def create_story(self, data: dict[str, Any]) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            scen = self.get_scenario(data.get("scenario_id"))
            persona = self.get_persona(data.get("user_persona_id"))
            if not persona:
                persona = self.create_persona({"name": "Protagonista", "is_default": True})

            char_ids = data.get("active_character_ids") or data.get("character_ids")
            if not isinstance(char_ids, list) or not char_ids:
                if scen and scen.get("recommended_character_ids"):
                    char_ids = list(scen["recommended_character_ids"])
                else:
                    chars = self.list_characters()
                    char_ids = [chars[0]["id"]] if chars else []

            now = utc_now_iso()
            sid = _new_id("story")
            title = str(data.get("title", "")).strip() or (scen["title"] if scen else "Nuova Storia")
            settings = {
                "explicit_mode": bool(scen["default_explicit"]) if scen else False,
                "literary_style": scen["default_style"] if scen else "gotico",
                "custom_style_prompt": "",
                "pov": "third_person",
                "response_length": "medium",
                "creativity": "balanced",
                "director_enabled": self.get_director_enabled(),
            }
            memory = {
                "summary": scen["opening_premise"] if scen else "La storia è appena iniziata.",
                "director_notes": "Seguire con precisione la voce dei personaggi e rispettare sempre i paletti impostati.",
                "locked_by_user": False,
                "updated_at": now,
            }

            conn.execute(
                """
                INSERT INTO stories(id, title, scenario_id, user_persona_id, active_character_ids_json, settings_json, memory_json, updated_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    sid,
                    title,
                    scen["id"] if scen else None,
                    persona["id"],
                    json.dumps(char_ids),
                    json.dumps(settings, ensure_ascii=False),
                    json.dumps(memory, ensure_ascii=False),
                    now,
                ),
            )

            if char_ids:
                first_char = self.get_character(char_ids[0])
                if first_char:
                    opening = first_char["opening_message"] or "*Ti osserva in silenzio, in attesa che inizi il dialogo.*"
                    conn.execute(
                        """
                        INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                        """,
                        (
                            _new_id("msg"),
                            sid,
                            0,
                            "assistant",
                            first_char["id"],
                            first_char["name"],
                            first_char["avatar_initials"],
                            first_char["avatar_accent"],
                            0,
                            json.dumps([opening], ensure_ascii=False),
                            local_hhmm(),
                        ),
                    )
            created_row = conn.execute("SELECT * FROM stories WHERE id = ?", (sid,)).fetchone()
            return self._row_to_story(conn, created_row)

    def delete_story(self, story_id: str) -> bool:
        with self._lock, self._connect() as conn:
            cur = conn.execute("DELETE FROM stories WHERE id = ?", (story_id,))
            return cur.rowcount > 0

    def update_story_settings(self, story_id: str, patch: dict[str, Any]) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT * FROM stories WHERE id = ?", (story_id,)).fetchone()
            if not row:
                return None
            settings = json.loads(row["settings_json"])
            active_char_ids = json.loads(row["active_character_ids_json"])
            user_persona_id = row["user_persona_id"]
            title = row["title"]

            for key in (
                "explicit_mode",
                "literary_style",
                "custom_style_prompt",
                "pov",
                "response_length",
                "creativity",
                "director_enabled",
            ):
                if key in patch and patch[key] is not None:
                    settings[key] = patch[key]

            if "active_character_ids" in patch and isinstance(patch["active_character_ids"], list):
                if patch["active_character_ids"]:
                    active_char_ids = patch["active_character_ids"]

            if "user_persona_id" in patch and patch["user_persona_id"]:
                if self.get_persona(patch["user_persona_id"]):
                    user_persona_id = patch["user_persona_id"]

            if "title" in patch and str(patch["title"]).strip():
                title = str(patch["title"]).strip()

            conn.execute(
                """
                UPDATE stories
                SET title = ?, user_persona_id = ?, active_character_ids_json = ?, settings_json = ?, updated_at = ?
                WHERE id = ?
                """,
                (
                    title,
                    user_persona_id,
                    json.dumps(active_char_ids),
                    json.dumps(settings, ensure_ascii=False),
                    utc_now_iso(),
                    story_id,
                ),
            )
            updated_row = conn.execute("SELECT * FROM stories WHERE id = ?", (story_id,)).fetchone()
            return self._row_to_story(conn, updated_row) if updated_row else None

    def append_message(
        self,
        story_id: str,
        role: str,
        speaker_id: str,
        speaker_name: str,
        avatar_initials: str,
        avatar_accent: str,
        content: str,
    ) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            max_pos = conn.execute(
                "SELECT COALESCE(MAX(position), -1) FROM messages WHERE story_id = ?",
                (story_id,),
            ).fetchone()[0]
            msg_id = _new_id("msg")
            ts = local_hhmm()
            conn.execute(
                """
                INSERT INTO messages(id, story_id, position, role, speaker_id, speaker_name, avatar_initials, avatar_accent, active_variant, variants_json, timestamp_label)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    msg_id,
                    story_id,
                    max_pos + 1,
                    role,
                    speaker_id,
                    speaker_name,
                    avatar_initials,
                    avatar_accent,
                    0,
                    json.dumps([content], ensure_ascii=False),
                    ts,
                ),
            )
            conn.execute(
                "UPDATE stories SET updated_at = ? WHERE id = ?", (utc_now_iso(), story_id)
            )
            return {
                "id": msg_id,
                "role": role,
                "speaker_id": speaker_id,
                "speaker_name": speaker_name,
                "avatar_initials": avatar_initials,
                "avatar_accent": avatar_accent,
                "active_variant": 0,
                "variants": [content],
                "timestamp": ts,
            }

    def add_message_variant(self, story_id: str, msg_id: str, content: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM messages WHERE id = ? AND story_id = ?", (msg_id, story_id)
            ).fetchone()
            if not row:
                return None
            variants = json.loads(row["variants_json"])
            variants.append(content)
            new_idx = len(variants) - 1
            conn.execute(
                "UPDATE messages SET variants_json = ?, active_variant = ? WHERE id = ?",
                (json.dumps(variants, ensure_ascii=False), new_idx, msg_id),
            )
            conn.execute(
                "UPDATE stories SET updated_at = ? WHERE id = ?", (utc_now_iso(), story_id)
            )
            return {
                "id": row["id"],
                "role": row["role"],
                "speaker_id": row["speaker_id"],
                "speaker_name": row["speaker_name"],
                "avatar_initials": row["avatar_initials"],
                "avatar_accent": row["avatar_accent"],
                "active_variant": new_idx,
                "variants": variants,
                "timestamp": row["timestamp_label"],
            }

    def update_message_variant_text(
        self, story_id: str, msg_id: str, variant_index: int, content: str
    ) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM messages WHERE id = ? AND story_id = ?", (msg_id, story_id)
            ).fetchone()
            if not row:
                return None
            variants = json.loads(row["variants_json"])
            if variant_index < 0 or variant_index >= len(variants):
                return None
            variants[variant_index] = content
            conn.execute(
                "UPDATE messages SET variants_json = ? WHERE id = ?",
                (json.dumps(variants, ensure_ascii=False), msg_id),
            )
            conn.execute(
                "UPDATE stories SET updated_at = ? WHERE id = ?", (utc_now_iso(), story_id)
            )
            return {
                "id": row["id"],
                "role": row["role"],
                "speaker_id": row["speaker_id"],
                "speaker_name": row["speaker_name"],
                "avatar_initials": row["avatar_initials"],
                "avatar_accent": row["avatar_accent"],
                "active_variant": row["active_variant"],
                "variants": variants,
                "timestamp": row["timestamp_label"],
            }

    def edit_message(self, story_id: str, msg_id: str, new_content: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT active_variant FROM messages WHERE id = ? AND story_id = ?",
                (msg_id, story_id),
            ).fetchone()
            if not row:
                return None
            return self.update_message_variant_text(
                story_id, msg_id, row["active_variant"], new_content
            )

    def set_message_variant(self, story_id: str, msg_id: str, variant_index: int) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM messages WHERE id = ? AND story_id = ?", (msg_id, story_id)
            ).fetchone()
            if not row:
                return None
            variants = json.loads(row["variants_json"])
            if variant_index < 0 or variant_index >= len(variants):
                return None
            conn.execute(
                "UPDATE messages SET active_variant = ? WHERE id = ?", (variant_index, msg_id)
            )
            return {
                "id": row["id"],
                "role": row["role"],
                "speaker_id": row["speaker_id"],
                "speaker_name": row["speaker_name"],
                "avatar_initials": row["avatar_initials"],
                "avatar_accent": row["avatar_accent"],
                "active_variant": variant_index,
                "variants": variants,
                "timestamp": row["timestamp_label"],
            }

    def rewind_story(self, story_id: str, to_message_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT position FROM messages WHERE id = ? AND story_id = ?",
                (to_message_id, story_id),
            ).fetchone()
            if not row:
                return None
            conn.execute(
                "DELETE FROM messages WHERE story_id = ? AND position > ?",
                (story_id, row["position"]),
            )
            conn.execute(
                "UPDATE stories SET updated_at = ? WHERE id = ?", (utc_now_iso(), story_id)
            )
            updated_row = conn.execute("SELECT * FROM stories WHERE id = ?", (story_id,)).fetchone()
            return self._row_to_story(conn, updated_row) if updated_row else None

    def update_memory(
        self,
        story_id: str,
        summary: str,
        director_notes: str,
        locked_by_user: bool | None = None,
    ) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute("SELECT memory_json FROM stories WHERE id = ?", (story_id,)).fetchone()
            if not row:
                return None
            mem = json.loads(row["memory_json"])
            mem["summary"] = summary
            mem["director_notes"] = director_notes
            if locked_by_user is not None:
                mem["locked_by_user"] = bool(locked_by_user)
            mem["updated_at"] = utc_now_iso()
            conn.execute(
                "UPDATE stories SET memory_json = ?, updated_at = ? WHERE id = ?",
                (json.dumps(mem, ensure_ascii=False), utc_now_iso(), story_id),
            )
            return mem

    # Lorebook CRUD
    def list_lorebook(self, story_id: str) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            return self._load_story_lorebook(conn, story_id)

    def create_lorebook_entry(self, story_id: str, data: dict[str, Any]) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            eid = _new_id("lore")
            keywords = data.get("keywords") if isinstance(data.get("keywords"), list) else []
            conn.execute(
                """
                INSERT INTO lorebook_entries(id, story_id, title, keywords_json, content, enabled, always_active)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    eid,
                    story_id,
                    str(data.get("title", "")).strip() or "Nuova voce",
                    json.dumps(keywords, ensure_ascii=False),
                    str(data.get("content", "")).strip(),
                    1 if data.get("enabled", True) else 0,
                    1 if data.get("always_active", False) else 0,
                ),
            )
            return {
                "id": eid,
                "title": str(data.get("title", "")).strip() or "Nuova voce",
                "keywords": keywords,
                "content": str(data.get("content", "")).strip(),
                "enabled": bool(data.get("enabled", True)),
                "always_active": bool(data.get("always_active", False)),
            }

    def update_lorebook_entry(
        self, story_id: str, entry_id: str, data: dict[str, Any]
    ) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM lorebook_entries WHERE id = ? AND story_id = ?",
                (entry_id, story_id),
            ).fetchone()
            if not row:
                return None
            keywords = data.get("keywords") if isinstance(data.get("keywords"), list) else json.loads(row["keywords_json"])
            title = str(data.get("title", row["title"])).strip() or row["title"]
            content = str(data.get("content", row["content"])).strip()
            enabled = bool(data.get("enabled", bool(row["enabled"])))
            always_active = bool(data.get("always_active", bool(row["always_active"])))
            conn.execute(
                """
                UPDATE lorebook_entries
                SET title = ?, keywords_json = ?, content = ?, enabled = ?, always_active = ?
                WHERE id = ? AND story_id = ?
                """,
                (
                    title,
                    json.dumps(keywords, ensure_ascii=False),
                    content,
                    1 if enabled else 0,
                    1 if always_active else 0,
                    entry_id,
                    story_id,
                ),
            )
            return {
                "id": entry_id,
                "title": title,
                "keywords": keywords,
                "content": content,
                "enabled": enabled,
                "always_active": always_active,
            }

    def delete_lorebook_entry(self, story_id: str, entry_id: str) -> bool:
        with self._lock, self._connect() as conn:
            cur = conn.execute(
                "DELETE FROM lorebook_entries WHERE id = ? AND story_id = ?",
                (entry_id, story_id),
            )
            return cur.rowcount > 0

    # ------------------------------------------------------------------
    # Registro Modelli GGUF Installati / Attivi
    # ------------------------------------------------------------------
    def list_installed_models(self) -> list[dict[str, Any]]:
        with self._lock, self._connect() as conn:
            rows = conn.execute("SELECT * FROM installed_models ORDER BY added_at ASC").fetchall()
            return [
                {
                    "id": r["id"],
                    "role": r["role"],
                    "name": r["name"],
                    "file_path": r["file_path"],
                    "size_bytes": r["size_bytes"],
                    "mem_estimated_mb": r["mem_estimated_mb"],
                    "source": r["source"],
                    "is_active": bool(r["is_active"]),
                }
                for r in rows
            ]

    def upsert_installed_model(
        self,
        model_id: str,
        role: str,
        name: str,
        file_path: str,
        size_bytes: int,
        mem_estimated_mb: int,
        source: str = "local",
    ) -> dict[str, Any]:
        with self._lock, self._connect() as conn:
            existing = conn.execute(
                "SELECT is_active FROM installed_models WHERE id = ?", (model_id,)
            ).fetchone()
            is_active = existing["is_active"] if existing else 0
            conn.execute(
                """
                INSERT OR REPLACE INTO installed_models(id, role, name, file_path, size_bytes, mem_estimated_mb, source, is_active, added_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    model_id,
                    role,
                    name,
                    file_path,
                    size_bytes,
                    mem_estimated_mb,
                    source,
                    is_active,
                    utc_now_iso(),
                ),
            )
            return {
                "id": model_id,
                "role": role,
                "name": name,
                "file_path": file_path,
                "size_bytes": size_bytes,
                "mem_estimated_mb": mem_estimated_mb,
                "source": source,
                "is_active": bool(is_active),
            }

    def set_active_model(self, model_id: str, role: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM installed_models WHERE id = ? AND role = ?", (model_id, role)
            ).fetchone()
            if not row:
                return None
            conn.execute("UPDATE installed_models SET is_active = 0 WHERE role = ?", (role,))
            conn.execute("UPDATE installed_models SET is_active = 1 WHERE id = ?", (model_id,))
            return {
                "id": row["id"],
                "role": row["role"],
                "name": row["name"],
                "file_path": row["file_path"],
                "size_bytes": row["size_bytes"],
                "mem_estimated_mb": row["mem_estimated_mb"],
                "source": row["source"],
                "is_active": True,
            }

    def get_installed_model(self, model_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM installed_models WHERE id = ?", (model_id,)
            ).fetchone()
            if not row:
                return None
            return {
                "id": row["id"],
                "role": row["role"],
                "name": row["name"],
                "file_path": row["file_path"],
                "size_bytes": row["size_bytes"],
                "mem_estimated_mb": row["mem_estimated_mb"],
                "source": row["source"],
                "is_active": bool(row["is_active"]),
            }

    def delete_installed_model(self, model_id: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM installed_models WHERE id = ?", (model_id,)
            ).fetchone()
            if not row:
                return None
            conn.execute("DELETE FROM installed_models WHERE id = ?", (model_id,))
            return {
                "id": row["id"],
                "role": row["role"],
                "name": row["name"],
                "file_path": row["file_path"],
                "size_bytes": row["size_bytes"],
                "mem_estimated_mb": row["mem_estimated_mb"],
                "source": row["source"],
                "is_active": bool(row["is_active"]),
            }

    def get_active_model(self, role: str) -> dict[str, Any] | None:
        with self._lock, self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM installed_models WHERE role = ? AND is_active = 1 LIMIT 1",
                (role,),
            ).fetchone()
            if not row:
                return None
            return {
                "id": row["id"],
                "role": row["role"],
                "name": row["name"],
                "file_path": row["file_path"],
                "size_bytes": row["size_bytes"],
                "mem_estimated_mb": row["mem_estimated_mb"],
                "source": row["source"],
                "is_active": True,
            }
