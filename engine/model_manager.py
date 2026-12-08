"""Gestore Modelli AI (.gguf): catalogo consigliato italiano, importazione locale e download reale."""

from __future__ import annotations

import asyncio
import shutil
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, AsyncIterator

import httpx

from engine.database import Database


GGUF_MAGIC = b"GGUF"


RECOMMENDED_CATALOG: list[dict[str, Any]] = [
    {
        "id": "nemomix-unleashed-12b-q5km",
        "role": "actor",
        "name": "NemoMix Unleashed 12B — Roleplay Uncensored (Q5_K_M)",
        "badge": "Consigliato (Bilanciato)",
        "size_gb": 8.13,
        "mem_estimated_mb": 9938,
        "filename": "NemoMix-Unleashed-12B-Q5_K_M.gguf",
        "download_url": "https://huggingface.co/bartowski/NemoMix-Unleashed-12B-GGUF/resolve/main/NemoMix-Unleashed-12B-Q5_K_M.gguf",
        "description": "Modello roleplay uncensored su base Mistral Nemo: italiano naturale, ottimo ritmo narrativo e zero rifiuti in Modalità Esplicita (ampio margine nei 16 GB VRAM).",
    },
    {
        "id": "cydonia-24b-v41-q4ks",
        "role": "actor",
        "name": "Cydonia 24B v4.1 — Prosa Letteraria Uncensored (Q4_K_S)",
        "badge": "Qualità letteraria alta",
        "size_gb": 12.62,
        "mem_estimated_mb": 14904,
        "filename": "TheDrummer_Cydonia-24B-v4.1-Q4_K_S.gguf",
        "download_url": "https://huggingface.co/bartowski/TheDrummer_Cydonia-24B-v4.1-GGUF/resolve/main/TheDrummer_Cydonia-24B-v4.1-Q4_K_S.gguf",
        "description": "Modello letterario uncensored su base Mistral Small 24B: prosa ricca, sfumature psicologiche profonde e zero censure, calibrato per i 16 GB VRAM.",
    },
    {
        "id": "gemma3-12b-abliterated-q5km",
        "role": "actor",
        "name": "Gemma 3 12B Abliterated — Dialoghi Uncensored (Q5_K_M)",
        "badge": "Scorrevole",
        "size_gb": 7.87,
        "mem_estimated_mb": 9647,
        "filename": "mlabonne_gemma-3-12b-it-abliterated-Q5_K_M.gguf",
        "download_url": "https://huggingface.co/bartowski/mlabonne_gemma-3-12b-it-abliterated-GGUF/resolve/main/mlabonne_gemma-3-12b-it-abliterated-Q5_K_M.gguf",
        "description": "Versione abliterated (senza censure) di Gemma 3 12B: molto espressivo nei dialoghi in italiano e nelle scene intimiste o passionali.",
    },
    {
        "id": "qwen25-3b-abliterated-regista-q4km",
        "role": "director",
        "name": "Qwen 2.5 3B Abliterated — Regista Uncensored (Q4_K_M)",
        "badge": "Consigliato Regista",
        "size_gb": 1.8,
        "mem_estimated_mb": 2537,
        "filename": "Qwen2.5-3B-Instruct-abliterated.Q4_K_M.gguf",
        "download_url": "https://huggingface.co/mradermacher/Qwen2.5-3B-Instruct-abliterated-GGUF/resolve/main/Qwen2.5-3B-Instruct-abliterated.Q4_K_M.gguf",
        "description": "Regista uncensored leggero in RAM e veloce su CPU Ryzen 5800X: aggiorna memoria e Lorebook anche con scene esplicite senza toccare la GPU.",
    },
    {
        "id": "dolphin3-llama32-3b-regista-q4km",
        "role": "director",
        "name": "Dolphin 3.0 Llama 3.2 3B — Regista Uncensored (Q4_K_M)",
        "badge": "Alternativa leggera",
        "size_gb": 1.88,
        "mem_estimated_mb": 2629,
        "filename": "Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf",
        "download_url": "https://huggingface.co/bartowski/Dolphin3.0-Llama3.2-3B-GGUF/resolve/main/Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf",
        "description": "Modello Dolphin uncensored compatto in RAM: alternativa rapida per continuità narrativa e appunti di regia senza filtri.",
    },
]


def is_valid_gguf_file(path: Path) -> bool:
    """Verifica rapida che il file esista, termini in .gguf e inizi con i 4 byte 'GGUF'."""
    if not path.is_file() or path.suffix.lower() != ".gguf":
        return False
    try:
        with path.open("rb") as fh:
            return fh.read(4) == GGUF_MAGIC
    except OSError:
        return False


def estimate_memory_mb_from_bytes(size_bytes: int, role: str) -> int:
    """Stima conservativa della VRAM/RAM necessaria (peso file + KV cache base)."""
    base_mb = int(size_bytes / (1024 * 1024))
    overhead = 950 if role == "actor" else 550
    return max(512, int(base_mb * 1.08) + overhead)


@dataclass
class DownloadJob:
    job_id: str
    model_id: str
    total_bytes: int
    downloaded_bytes: int = 0
    percent: int = 0
    speed_mb_s: float = 0.0
    status: str = "downloading"  # downloading | completed | error | cancelled
    error_message: str = ""
    _task: asyncio.Task[None] | None = field(default=None, repr=False)


class ModelManager:
    """Gestisce catalogo consigliato, importazione locale .gguf e download controllati."""

    def __init__(self, models_dir: Path, db: Database) -> None:
        self.models_dir = Path(models_dir)
        self.models_dir.mkdir(parents=True, exist_ok=True)
        self.db = db
        self.jobs: dict[str, DownloadJob] = {}
        self._catalog_by_id = {m["id"]: m for m in RECOMMENDED_CATALOG}

    def scan_models_directory(self) -> None:
        """Registra automaticamente eventuali file .gguf già presenti nella cartella models/."""
        catalog_by_filename = {m["filename"].lower(): m for m in RECOMMENDED_CATALOG}
        known_paths = {
            Path(m["file_path"]).resolve()
            for m in self.db.list_installed_models()
            if m.get("file_path")
        }
        for path in self.models_dir.glob("*.gguf"):
            resolved = path.resolve()
            if resolved in known_paths or not is_valid_gguf_file(resolved):
                continue
            size_bytes = resolved.stat().st_size
            matched = catalog_by_filename.get(resolved.name.lower())
            if matched:
                self.db.upsert_installed_model(
                    model_id=matched["id"],
                    role=matched["role"],
                    name=matched["name"],
                    file_path=str(resolved),
                    size_bytes=size_bytes,
                    mem_estimated_mb=matched["mem_estimated_mb"],
                    source="catalog",
                )
            else:
                role = "director" if size_bytes < 3_500_000_000 else "actor"
                self.db.upsert_installed_model(
                    model_id=f"local_{resolved.stem.lower()}",
                    role=role,
                    name=resolved.stem,
                    file_path=str(resolved),
                    size_bytes=size_bytes,
                    mem_estimated_mb=estimate_memory_mb_from_bytes(size_bytes, role),
                    source="local",
                )

    def get_catalog_view(self) -> list[dict[str, Any]]:
        """Restituisce il catalogo consigliato + eventuali modelli locali importati con lo stato reale."""
        self.scan_models_directory()
        installed = {m["id"]: m for m in self.db.list_installed_models() if Path(m["file_path"]).is_file()}
        active_downloads = {
            j.model_id: j for j in self.jobs.values() if j.status == "downloading"
        }

        result: list[dict[str, Any]] = []
        seen_ids: set[str] = set()

        for entry in RECOMMENDED_CATALOG:
            mid = entry["id"]
            seen_ids.add(mid)
            inst = installed.get(mid)
            dl = active_downloads.get(mid)
            if dl:
                status = "downloading"
            elif inst and inst["is_active"]:
                status = "active"
            elif inst:
                status = "installed"
            else:
                status = "not_installed"

            item = {
                "id": mid,
                "role": entry["role"],
                "name": entry["name"],
                "badge": entry["badge"],
                "size_gb": entry["size_gb"],
                "mem_estimated_mb": entry["mem_estimated_mb"],
                "description": entry["description"],
                "status": status,
                "file_path": inst["file_path"] if inst else None,
                "source": inst["source"] if inst else "catalog",
                "in_models_dir": self._is_inside_models_dir(Path(inst["file_path"])) if inst else False,
            }
            if dl:
                item["download_progress"] = dl.percent
                item["job_id"] = dl.job_id
            result.append(item)

        for mid, inst in installed.items():
            if mid in seen_ids:
                continue
            result.append(
                {
                    "id": mid,
                    "role": inst["role"],
                    "name": inst["name"],
                    "badge": "Importato dal PC",
                    "size_gb": round(inst["size_bytes"] / (1024**3), 2),
                    "mem_estimated_mb": inst["mem_estimated_mb"],
                    "description": "File .gguf locale registrato dal tuo computer.",
                    "status": "active" if inst["is_active"] else "installed",
                    "file_path": inst["file_path"],
                    "source": inst["source"],
                    "in_models_dir": self._is_inside_models_dir(Path(inst["file_path"])),
                }
            )
        return result

    def _is_inside_models_dir(self, file_path: Path) -> bool:
        try:
            resolved_dir = self.models_dir.resolve()
            resolved_file = file_path.resolve()
            return resolved_dir in resolved_file.parents
        except OSError:
            return False

    def delete_model(self, model_id: str) -> dict[str, Any]:
        """Elimina un modello installato: cancella il file solo se si trova dentro models/."""
        for job in self.jobs.values():
            if job.model_id == model_id and job.status == "downloading":
                raise RuntimeError("DOWNLOAD_IN_PROGRESS")

        existing = self.db.get_installed_model(model_id)
        if not existing:
            raise KeyError("Modello non trovato tra quelli installati.")

        file_path = Path(existing["file_path"])
        file_deleted = False
        if self._is_inside_models_dir(file_path) and file_path.is_file():
            file_path.unlink()
            file_deleted = True

        self.db.delete_installed_model(model_id)
        msg = (
            f"Modello «{existing['name']}» eliminato dal disco (spazio liberato)."
            if file_deleted
            else f"Modello «{existing['name']}» rimosso dall'elenco (il file originale sul PC non è stato cancellato)."
        )
        return {
            "deleted": True,
            "id": model_id,
            "role": existing["role"],
            "file_deleted": file_deleted,
            "message": msg,
        }

    def import_local_model(
        self, file_path: str, role: str, display_name: str | None = None
    ) -> dict[str, Any]:
        """Valida e registra un file .gguf presente localmente sul PC."""
        if role not in ("actor", "director"):
            raise ValueError("Il ruolo del modello deve essere 'actor' oppure 'director'.")
        path = Path(file_path).expanduser().resolve()
        if not path.is_file():
            raise FileNotFoundError(f"Il file selezionato non esiste: {path}")
        if not is_valid_gguf_file(path):
            raise ValueError("Il file scelto non è un modello .gguf valido (intestazione GGUF non trovata).")

        size_bytes = path.stat().st_size
        name = (display_name or "").strip() or path.stem
        model_id = f"local_{int(time.time() * 1000)}"
        return self.db.upsert_installed_model(
            model_id=model_id,
            role=role,
            name=name,
            file_path=str(path),
            size_bytes=size_bytes,
            mem_estimated_mb=estimate_memory_mb_from_bytes(size_bytes, role),
            source="local",
        )

    def start_download(self, model_id: str) -> DownloadJob:
        """Avvia il download reale in background di un modello del catalogo con controllo spazio disco."""
        entry = self._catalog_by_id.get(model_id)
        if not entry:
            raise KeyError("Modello non presente nel catalogo consigliato.")

        for existing in self.jobs.values():
            if existing.model_id == model_id and existing.status == "downloading":
                return existing

        expected_bytes = int(entry["size_gb"] * (1024**3))
        free_bytes = shutil.disk_usage(self.models_dir).free
        if free_bytes < expected_bytes + 512 * 1024 * 1024:
            raise OSError("INSUFFICIENT_DISK_SPACE")

        job_id = f"dl_{int(time.time() * 1000)}"
        job = DownloadJob(job_id=job_id, model_id=model_id, total_bytes=expected_bytes)
        self.jobs[job_id] = job
        job._task = asyncio.create_task(self._download_worker(job, entry))
        return job

    async def _download_worker(self, job: DownloadJob, entry: dict[str, Any]) -> None:
        dest = self.models_dir / entry["filename"]
        part = self.models_dir / (entry["filename"] + ".part")
        started_at = time.monotonic()

        try:
            async with httpx.AsyncClient(follow_redirects=True, timeout=None) as client:
                async with client.stream("GET", entry["download_url"]) as resp:
                    resp.raise_for_status()
                    content_length = int(resp.headers.get("content-length") or 0)
                    if content_length > 0:
                        job.total_bytes = content_length

                    with part.open("wb") as fh:
                        async for chunk in resp.aiter_bytes(chunk_size=1024 * 1024):
                            if job.status == "cancelled":
                                break
                            fh.write(chunk)
                            job.downloaded_bytes += len(chunk)
                            elapsed = max(0.1, time.monotonic() - started_at)
                            job.speed_mb_s = round((job.downloaded_bytes / (1024 * 1024)) / elapsed, 1)
                            if job.total_bytes > 0:
                                job.percent = min(99, int((job.downloaded_bytes / job.total_bytes) * 100))

            if job.status == "cancelled":
                part.unlink(missing_ok=True)
                return

            part.replace(dest)
            if not is_valid_gguf_file(dest):
                dest.unlink(missing_ok=True)
                job.status = "error"
                job.error_message = "Il file scaricato non è un modello GGUF valido."
                return

            self.db.upsert_installed_model(
                model_id=entry["id"],
                role=entry["role"],
                name=entry["name"],
                file_path=str(dest.resolve()),
                size_bytes=dest.stat().st_size,
                mem_estimated_mb=entry["mem_estimated_mb"],
                source="catalog",
            )
            job.percent = 100
            job.status = "completed"
        except Exception as exc:
            part.unlink(missing_ok=True)
            job.status = "error"
            job.error_message = f"Download non riuscito: {exc}"

    async def stream_download_progress(self, job_id: str) -> AsyncIterator[dict[str, Any]]:
        """Genera eventi di avanzamento per SSE fino al completamento o errore."""
        job = self.jobs.get(job_id)
        if not job:
            yield {"event": "error", "data": {"message": "Download non trovato."}}
            return

        while True:
            payload = {
                "job_id": job.job_id,
                "model_id": job.model_id,
                "percent": job.percent,
                "downloaded_mb": round(job.downloaded_bytes / (1024 * 1024), 1),
                "total_mb": round(job.total_bytes / (1024 * 1024), 1),
                "speed_mb_s": job.speed_mb_s,
                "status": job.status,
            }
            if job.status == "completed":
                yield {"event": "completed", "data": payload}
                return
            if job.status in ("error", "cancelled"):
                payload["message"] = job.error_message or "Download annullato."
                yield {"event": "error", "data": payload}
                return
            yield {"event": "progress", "data": payload}
            await asyncio.sleep(0.35)
