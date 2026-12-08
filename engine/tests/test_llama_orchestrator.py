"""Test sull'orchestratore Doppia AI: separazione VRAM/RAM e chiusura pulita processi figli."""

import subprocess
import sys
from pathlib import Path

from engine.config import EngineConfig
from engine.database import Database
from engine.llama_orchestrator import DualAIOrchestrator, build_llama_command


def test_build_llama_command_separates_vram_and_ram(tmp_path: Path) -> None:
    binary = tmp_path / "llama-server.exe"
    model = tmp_path / "modello.gguf"

    actor_cmd = build_llama_command(binary, model, "actor", "127.0.0.1", 8771, 8192, 8)
    assert "--n-gpu-layers" in actor_cmd
    assert actor_cmd[actor_cmd.index("--n-gpu-layers") + 1] == "999"
    assert actor_cmd[actor_cmd.index("--port") + 1] == "8771"

    director_cmd = build_llama_command(binary, model, "director", "127.0.0.1", 8772, 4096, 6)
    assert "--n-gpu-layers" in director_cmd
    assert director_cmd[director_cmd.index("--n-gpu-layers") + 1] == "0"
    assert director_cmd[director_cmd.index("--threads") + 1] == "6"
    assert director_cmd[director_cmd.index("--port") + 1] == "8772"


def test_orchestrator_clean_process_shutdown(tmp_path: Path) -> None:
    cfg = EngineConfig(
        data_dir=tmp_path / "data",
        models_dir=tmp_path / "models",
        runtime_dir=tmp_path / "runtime",
    )
    cfg.ensure_directories()
    db = Database(cfg.db_path, seed_demo=False)
    orch = DualAIOrchestrator(cfg, db)

    # Avvia due processi figli reali inerti (sleep Python) e verifica che shutdown_sync li chiuda pulitamente
    proc_actor = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"])
    proc_director = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"])
    orch.actor.process = proc_actor
    orch.actor.status = "ready"
    orch.director.process = proc_director
    orch.director.status = "ready"

    assert proc_actor.poll() is None
    assert proc_director.poll() is None

    orch.shutdown_sync()

    assert proc_actor.poll() is not None
    assert proc_director.poll() is not None
    assert orch.actor.process is None
    assert orch.director.process is None
