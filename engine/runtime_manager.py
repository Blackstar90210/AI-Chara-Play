"""Gestore del motore binario llama.cpp (llama-server CUDA per VRAM + CPU per RAM)."""

from __future__ import annotations

import asyncio
import shutil
import time
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, AsyncIterator

import httpx

from engine.config import find_llama_server_binary


LLAMA_RELEASES_API = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=15"


def select_windows_release_assets(releases: list[dict[str, Any]]) -> dict[str, Any] | None:
    """Seleziona l'ultima release ufficiale llama.cpp con binari Windows x64 (CUDA + CPU)."""
    for rel in releases:
        assets = rel.get("assets") or []
        by_name = {str(a.get("name", "")): a for a in assets if a.get("browser_download_url")}
        cpu_asset = next(
            (a for name, a in by_name.items() if name.lower().endswith("-bin-win-cpu-x64.zip")),
            None,
        )
        # Preferisce CUDA 12.4 (ampia compatibilità RTX 30/40/50), escludendo sempre i pacchetti cudart-*
        cuda_asset = next(
            (
                a
                for name, a in by_name.items()
                if "-bin-win-cuda-12.4-x64.zip" in name.lower()
                and not name.lower().startswith("cudart-")
            ),
            None,
        )
        if not cuda_asset:
            cuda_asset = next(
                (
                    a
                    for name, a in by_name.items()
                    if "-bin-win-cuda-" in name.lower()
                    and name.lower().endswith("-x64.zip")
                    and not name.lower().startswith("cudart-")
                ),
                None,
            )

        cudart_asset = None
        if cuda_asset:
            cuda_name = str(cuda_asset["name"]).lower()
            if "cuda-12.4" in cuda_name:
                cudart_asset = next(
                    (a for name, a in by_name.items() if "cudart-" in name.lower() and "cuda-12.4-x64.zip" in name.lower()),
                    None,
                )
            if not cudart_asset:
                cudart_asset = next(
                    (a for name, a in by_name.items() if "cudart-" in name.lower() and "-x64.zip" in name.lower()),
                    None,
                )

        if cpu_asset or cuda_asset:
            return {
                "tag": rel.get("tag_name") or "latest",
                "cpu": cpu_asset,
                "cuda": cuda_asset,
                "cudart": cudart_asset,
            }
    return None


def safe_extract_zip(zip_path: Path, dest_dir: Path) -> list[Path]:
    """Estrae uno ZIP in sicurezza bloccando qualsiasi percorso fuori da dest_dir (anti zip-slip)."""
    dest_root = dest_dir.resolve()
    dest_root.mkdir(parents=True, exist_ok=True)
    extracted: list[Path] = []

    with zipfile.ZipFile(zip_path, "r") as zf:
        for member in zf.infolist():
            if member.is_dir():
                continue
            member_path = Path(member.filename)
            if member_path.is_absolute() or ".." in member_path.parts:
                raise ValueError(f"Percorso non sicuro rilevato nell'archivio: {member.filename}")
            target = (dest_root / member_path).resolve()
            if dest_root not in target.parents and target != dest_root:
                raise ValueError(f"Tentativo di estrazione fuori cartella bloccato: {member.filename}")
            target.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(member, "r") as src, target.open("wb") as dst:
                shutil.copyfileobj(src, dst)
            extracted.append(target)
    return extracted


@dataclass
class RuntimeInstallJob:
    job_id: str
    status: str = "running"  # running | completed | error
    percent: int = 0
    step_message: str = "Ricerca dell'ultima versione ufficiale di llama.cpp..."
    release_tag: str = ""
    error_message: str = ""
    _task: asyncio.Task[None] | None = field(default=None, repr=False)


class RuntimeManager:
    """Controlla e installa in modo guidato i binari llama-server in runtime/cuda e runtime/cpu."""

    def __init__(self, runtime_dir: Path, on_installed_callback: Any | None = None) -> None:
        self.runtime_dir = Path(runtime_dir)
        self.runtime_dir.mkdir(parents=True, exist_ok=True)
        self.on_installed_callback = on_installed_callback
        self.jobs: dict[str, RuntimeInstallJob] = {}

    def get_status(self) -> dict[str, Any]:
        cuda_bin = find_llama_server_binary(self.runtime_dir, "actor")
        cpu_bin = find_llama_server_binary(self.runtime_dir, "director")
        cuda_ready = cuda_bin is not None
        cpu_ready = cpu_bin is not None

        if cuda_ready and cpu_ready:
            status = "ready"
            message = "Motore AI pronto (GPU CUDA + CPU RAM)."
        elif cuda_ready or cpu_ready:
            status = "partial"
            message = "Motore AI parzialmente pronto (manca uno dei due eseguibili)."
        else:
            status = "missing"
            message = "Motore llama-server non ancora installato in runtime/."

        active_job = next((j for j in self.jobs.values() if j.status == "running"), None)
        return {
            "status": "installing" if active_job else status,
            "message": active_job.step_message if active_job else message,
            "cuda_ready": cuda_ready,
            "cpu_ready": cpu_ready,
            "cuda_path": str(cuda_bin) if cuda_bin else None,
            "cpu_path": str(cpu_bin) if cpu_bin else None,
            "active_job_id": active_job.job_id if active_job else None,
            "install_percent": active_job.percent if active_job else (100 if status == "ready" else 0),
        }

    def start_install(self, include_cuda: bool = True, include_cpu: bool = True) -> RuntimeInstallJob:
        for existing in self.jobs.values():
            if existing.status == "running":
                return existing

        job_id = f"rt_{int(time.time() * 1000)}"
        job = RuntimeInstallJob(job_id=job_id)
        self.jobs[job_id] = job
        job._task = asyncio.create_task(self._install_worker(job, include_cuda, include_cpu))
        return job

    async def _download_file(self, client: httpx.AsyncClient, url: str, dest: Path, job: RuntimeInstallJob, pct_start: int, pct_end: int) -> None:
        if not url.startswith("https://github.com/ggml-org/llama.cpp/"):
            raise ValueError("Origine archivio llama.cpp non autorizzata.")
        part = dest.with_suffix(dest.suffix + ".part")
        async with client.stream("GET", url) as resp:
            resp.raise_for_status()
            total = int(resp.headers.get("content-length") or 0)
            done = 0
            with part.open("wb") as fh:
                async for chunk in resp.aiter_bytes(chunk_size=512 * 1024):
                    fh.write(chunk)
                    done += len(chunk)
                    if total > 0:
                        ratio = min(1.0, done / total)
                        job.percent = int(pct_start + ratio * (pct_end - pct_start))
        part.replace(dest)

    async def _install_worker(self, job: RuntimeInstallJob, include_cuda: bool, include_cpu: bool) -> None:
        tmp_dir = self.runtime_dir / "_tmp_download"
        tmp_dir.mkdir(parents=True, exist_ok=True)
        headers = {"User-Agent": "AI-Chara-Play-Runtime-Setup"}

        try:
            async with httpx.AsyncClient(follow_redirects=True, timeout=60.0, headers=headers) as client:
                job.step_message = "Controllo ultima versione ufficiale di llama.cpp..."
                job.percent = 5
                rel_resp = await client.get(LLAMA_RELEASES_API)
                rel_resp.raise_for_status()
                selected = select_windows_release_assets(rel_resp.json())
                if not selected:
                    raise RuntimeError("Nessun archivio Windows trovato nelle release ufficiali di llama.cpp.")

                job.release_tag = str(selected["tag"])
                tasks_plan: list[tuple[str, dict[str, Any], Path]] = []
                if include_cpu and selected.get("cpu"):
                    tasks_plan.append(("Motore Regista (CPU/RAM)", selected["cpu"], self.runtime_dir / "cpu"))
                if include_cuda and selected.get("cuda"):
                    tasks_plan.append(("Motore Attore (GPU CUDA)", selected["cuda"], self.runtime_dir / "cuda"))
                if include_cuda and selected.get("cudart"):
                    tasks_plan.append(("Librerie CUDA Runtime", selected["cudart"], self.runtime_dir / "cuda"))

                if not tasks_plan:
                    raise RuntimeError("Nessun pacchetto compatibile disponibile da scaricare.")

                span = 85 / len(tasks_plan)
                cursor = 10.0

                async with httpx.AsyncClient(follow_redirects=True, timeout=None, headers=headers) as dl_client:
                    for label, asset, dest_dir in tasks_plan:
                        job.step_message = f"Scaricamento {label} ({job.release_tag})..."
                        zip_file = tmp_dir / str(asset["name"])
                        await self._download_file(
                            dl_client,
                            str(asset["browser_download_url"]),
                            zip_file,
                            job,
                            int(cursor),
                            int(cursor + span * 0.78),
                        )
                        job.step_message = f"Estrazione sicura di {label}..."
                        safe_extract_zip(zip_file, dest_dir)
                        zip_file.unlink(missing_ok=True)
                        cursor += span
                        job.percent = min(98, int(cursor))

            shutil.rmtree(tmp_dir, ignore_errors=True)
            if self.on_installed_callback:
                self.on_installed_callback()
            job.percent = 100
            job.step_message = f"Motore AI pronto (llama.cpp {job.release_tag})."
            job.status = "completed"
        except Exception as exc:
            shutil.rmtree(tmp_dir, ignore_errors=True)
            job.status = "error"
            job.error_message = f"Installazione motore non riuscita: {exc}"
            job.step_message = job.error_message

    async def stream_install_progress(self, job_id: str) -> AsyncIterator[dict[str, Any]]:
        job = self.jobs.get(job_id)
        if not job:
            yield {"event": "error", "data": {"message": "Installazione non trovata."}}
            return
        while True:
            payload = {
                "job_id": job.job_id,
                "status": job.status,
                "percent": job.percent,
                "message": job.step_message,
                "release_tag": job.release_tag,
            }
            if job.status == "completed":
                yield {"event": "completed", "data": payload}
                return
            if job.status == "error":
                payload["message"] = job.error_message
                yield {"event": "error", "data": payload}
                return
            yield {"event": "progress", "data": payload}
            await asyncio.sleep(0.35)
