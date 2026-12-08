"""Orchestratore Doppia AI su llama.cpp (Attore 100% VRAM GPU + Regista 100% RAM CPU)."""

from __future__ import annotations

import asyncio
import atexit
import json
import platform
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any, AsyncIterator

import httpx

from engine.config import EngineConfig, find_llama_server_binary
from engine.database import Database
from engine.prompt_builder import BuiltPrompt, build_director_prompt


@dataclass
class ManagedLlamaInstance:
    """Stato di un singolo processo llama-server (Attore oppure Regista)."""

    role: str  # "actor" | "director"
    host: str
    port: int
    process: subprocess.Popen[Any] | None = None
    model_id: str | None = None
    model_name: str | None = None
    model_path: str | None = None
    mem_estimated_mb: int = 0
    status: str = "stopped"  # stopped | starting | ready | missing_runtime | missing_model | error | disabled
    status_message: str = ""
    last_update_ms: int = 0

    @property
    def base_url(self) -> str:
        return f"http://{self.host}:{self.port}"

    def is_process_alive(self) -> bool:
        return self.process is not None and self.process.poll() is None


def build_llama_command(
    binary_path: Path,
    model_path: Path,
    role: str,
    host: str,
    port: int,
    ctx_size: int,
    cpu_threads: int,
) -> list[str]:
    """Costruisce la riga di comando esatta garantendo separazione netta VRAM vs RAM."""
    cmd = [
        str(binary_path),
        "--model",
        str(model_path),
        "--host",
        host,
        "--port",
        str(port),
        "--ctx-size",
        str(ctx_size),
    ]
    if role == "actor":
        # 100% VRAM su GPU CUDA (RTX 5070 Ti 16 GB)
        cmd.extend(["--n-gpu-layers", "999", "--flash-attn", "auto"])
    else:
        # 100% CPU + RAM (0 layer su GPU per non toccare la VRAM dell'Attore)
        cmd.extend(["--n-gpu-layers", "0", "--threads", str(cpu_threads)])
    return cmd


class DualAIOrchestrator:
    """Avvia, monitora e arresta pulitamente i due processi llama-server (Attore + Regista)."""

    def __init__(self, config: EngineConfig, db: Database) -> None:
        self.config = config
        self.db = db
        self.actor = ManagedLlamaInstance(
            role="actor", host=config.actor_host, port=config.actor_port
        )
        self.director = ManagedLlamaInstance(
            role="director", host=config.director_host, port=config.director_port
        )
        self._cancel_events: dict[str, asyncio.Event] = {}
        self._director_updating: bool = False
        self._sync_initial_metadata()
        atexit.register(self.shutdown_sync)

    def _sync_initial_metadata(self) -> None:
        """Allinea lo stato descrittivo con i modelli salvati nel DB e i binari in runtime/."""
        for inst in (self.actor, self.director):
            if inst.role == "director" and not self.db.get_director_enabled():
                inst.status = "disabled"
                inst.status_message = "AI Regista disattivata dall'utente."
                continue

            active = self.db.get_active_model(inst.role)
            binary = find_llama_server_binary(self.config.runtime_dir, inst.role)
            if active and Path(active["file_path"]).is_file():
                inst.model_id = active["id"]
                inst.model_name = active["name"]
                inst.model_path = active["file_path"]
                inst.mem_estimated_mb = active["mem_estimated_mb"]
                if not binary:
                    inst.status = "missing_runtime"
                    inst.status_message = (
                        "Motore llama-server non ancora presente in runtime/. "
                        "Inserisci i binari llama.cpp per avviare il modello."
                    )
                elif not inst.is_process_alive():
                    inst.status = "stopped"
                    inst.status_message = "Modello pronto per l'avvio."
            else:
                inst.model_id = None
                inst.model_name = None
                inst.model_path = None
                inst.mem_estimated_mb = 0
                inst.status = "missing_model" if binary else "missing_runtime"
                inst.status_message = (
                    "Nessun modello selezionato. Scarica o importa un file .gguf da Modelli AI."
                    if binary
                    else "Nessun modello installato e motore llama-server non ancora presente in runtime/."
                )

    def get_instance(self, role: str) -> ManagedLlamaInstance:
        return self.actor if role == "actor" else self.director

    async def start_role(self, role: str) -> ManagedLlamaInstance:
        """Avvia o riavvia il processo llama-server per il ruolo scelto ('actor' o 'director')."""
        inst = self.get_instance(role)
        if role == "director" and not self.db.get_director_enabled():
            self.stop_role("director")
            inst.status = "disabled"
            inst.status_message = "AI Regista disattivata dall'utente."
            return inst

        active = self.db.get_active_model(role)
        if not active or not Path(active["file_path"]).is_file():
            self.stop_role(role)
            inst.status = "missing_model"
            inst.status_message = "Nessun modello .gguf attivo per questo ruolo."
            return inst

        binary = find_llama_server_binary(self.config.runtime_dir, role)
        if not binary:
            self.stop_role(role)
            inst.model_id = active["id"]
            inst.model_name = active["name"]
            inst.model_path = active["file_path"]
            inst.mem_estimated_mb = active["mem_estimated_mb"]
            inst.status = "missing_runtime"
            inst.status_message = "Binario llama-server non trovato nella cartella runtime/."
            return inst

        # Se è già attivo con lo stesso modello, non ricaricare nulla
        if inst.is_process_alive() and inst.model_path == active["file_path"] and inst.status == "ready":
            return inst

        self.stop_role(role)

        ctx = (
            self.config.actor_context_tokens
            if role == "actor"
            else self.config.director_context_tokens
        )
        cmd = build_llama_command(
            binary_path=binary,
            model_path=Path(active["file_path"]),
            role=role,
            host=inst.host,
            port=inst.port,
            ctx_size=ctx,
            cpu_threads=self.config.director_cpu_threads,
        )

        creationflags = 0
        if platform.system() == "Windows":
            creationflags = subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW

        try:
            inst.status = "starting"
            inst.model_id = active["id"]
            inst.model_name = active["name"]
            inst.model_path = active["file_path"]
            inst.mem_estimated_mb = active["mem_estimated_mb"]
            inst.process = subprocess.Popen(
                cmd,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=creationflags,
            )
        except OSError as exc:
            inst.status = "error"
            inst.status_message = f"Impossibile avviare llama-server: {exc}"
            inst.process = None
            return inst

        ready = await self._wait_until_healthy(inst, timeout_seconds=45.0)
        if ready:
            inst.status = "ready"
            inst.status_message = "Pronto"
        else:
            self.stop_role(role)
            inst.status = "error"
            inst.status_message = "Il modello non ha risposto in tempo durante il caricamento."
        return inst

    async def _wait_until_healthy(self, inst: ManagedLlamaInstance, timeout_seconds: float) -> bool:
        deadline = time.monotonic() + timeout_seconds
        async with httpx.AsyncClient(timeout=2.0) as client:
            while time.monotonic() < deadline:
                if not inst.is_process_alive():
                    return False
                try:
                    resp = await client.get(f"{inst.base_url}/health")
                    if resp.status_code == 200:
                        return True
                except Exception:
                    pass
                await asyncio.sleep(0.5)
        return False

    def stop_role(self, role: str) -> None:
        """Arresto pulito del processo figlio senza lasciare processi orfani."""
        inst = self.get_instance(role)
        proc = inst.process
        inst.process = None
        if proc is not None and proc.poll() is None:
            try:
                proc.terminate()
                proc.wait(timeout=4.0)
            except Exception:
                try:
                    proc.kill()
                    proc.wait(timeout=2.0)
                except Exception:
                    pass
        if inst.status not in ("disabled", "missing_runtime", "missing_model"):
            inst.status = "stopped"

    def shutdown_sync(self) -> None:
        """Chiusura garantita di entrambi i processi figli all'uscita dell'app."""
        self.stop_role("actor")
        self.stop_role("director")

    def request_stop_generation(self, story_id: str) -> bool:
        ev = self._cancel_events.get(story_id)
        if ev:
            ev.set()
            return True
        return False

    def is_generating(self, story_id: str) -> bool:
        return story_id in self._cancel_events

    async def stream_actor_completion(
        self, story_id: str, built_prompt: BuiltPrompt
    ) -> AsyncIterator[str]:
        """Riceve i token in streaming SSE dal processo llama-server Attore (GPU)."""
        if not self.actor.is_process_alive() or self.actor.status != "ready":
            raise RuntimeError("ACTOR_NOT_READY")

        cancel_event = asyncio.Event()
        self._cancel_events[story_id] = cancel_event

        payload = {
            "messages": built_prompt.messages,
            "max_tokens": built_prompt.max_tokens,
            "temperature": built_prompt.temperature,
            "top_p": built_prompt.top_p,
            "stream": True,
        }

        try:
            async with httpx.AsyncClient(timeout=None) as client:
                async with client.stream(
                    "POST", f"{self.actor.base_url}/v1/chat/completions", json=payload
                ) as resp:
                    resp.raise_for_status()
                    async for raw_line in resp.aiter_lines():
                        if cancel_event.is_set():
                            break
                        line = raw_line.strip()
                        if not line or not line.startswith("data:"):
                            continue
                        data_str = line[5:].strip()
                        if data_str == "[DONE]":
                            break
                        try:
                            chunk = json.loads(data_str)
                            delta = chunk["choices"][0]["delta"].get("content")
                            if delta:
                                yield delta
                        except Exception:
                            continue
        finally:
            self._cancel_events.pop(story_id, None)

    async def run_director_memory_update(self, story_id: str) -> bool:
        """Aggiorna memoria e appunti di regia in background usando l'AI Regista (CPU/RAM)."""
        if not self.db.get_director_enabled():
            return False
        story = self.db.get_story(story_id)
        if not story:
            return False
        if not story["settings"].get("director_enabled", True):
            return False
        if story["memory"].get("locked_by_user", False):
            return False
        if not self.director.is_process_alive() or self.director.status != "ready":
            return False

        self._director_updating = True
        started = time.monotonic()
        try:
            messages = build_director_prompt(story)
            payload = {
                "messages": messages,
                "max_tokens": 320,
                "temperature": 0.25,
                "stream": False,
            }
            async with httpx.AsyncClient(timeout=25.0) as client:
                resp = await client.post(
                    f"{self.director.base_url}/v1/chat/completions", json=payload
                )
                resp.raise_for_status()
                raw_content = resp.json()["choices"][0]["message"]["content"].strip()

            start_idx = raw_content.find("{")
            end_idx = raw_content.rfind("}")
            if start_idx >= 0 and end_idx > start_idx:
                parsed = json.loads(raw_content[start_idx : end_idx + 1])
                new_summary = str(parsed.get("summary") or story["memory"]["summary"]).strip()
                new_notes = str(parsed.get("director_notes") or story["memory"]["director_notes"]).strip()
                self.db.update_memory(story_id, new_summary, new_notes)
                self.director.last_update_ms = int((time.monotonic() - started) * 1000)
                return True
        except Exception:
            return False
        finally:
            self._director_updating = False
        return False

    def get_status_dict(self) -> dict[str, Any]:
        """Restituisce lo stato completo di Attore e Regista per /api/v1/system/status."""
        if not self.actor.is_process_alive() and self.actor.status == "ready":
            self._sync_initial_metadata()
        if not self.director.is_process_alive() and self.director.status == "ready":
            self._sync_initial_metadata()

        dir_enabled = self.db.get_director_enabled()
        dir_status = (
            "disabled"
            if not dir_enabled
            else ("updating" if self._director_updating else ("idle" if self.director.status == "ready" else self.director.status))
        )

        return {
            "actor": {
                "status": self.actor.status,
                "status_message": self.actor.status_message,
                "model_id": self.actor.model_id,
                "model_name": self.actor.model_name or "Nessun modello attivo",
                "device": "Scheda Video (CUDA / VRAM)",
                "vram_estimated_mb": self.actor.mem_estimated_mb,
                "context_tokens": self.config.actor_context_tokens,
            },
            "director": {
                "enabled": dir_enabled,
                "status": dir_status,
                "status_message": self.director.status_message,
                "model_id": self.director.model_id,
                "model_name": self.director.model_name or "Nessun modello attivo",
                "device": "Memoria PC (RAM + CPU)",
                "ram_estimated_mb": self.director.mem_estimated_mb if dir_enabled else 0,
                "last_update_ms": self.director.last_update_ms,
            },
        }
