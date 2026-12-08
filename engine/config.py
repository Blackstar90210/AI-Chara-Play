"""Configurazione locale, percorsi, porte e rilevamento hardware (VRAM + RAM)."""

from __future__ import annotations

import ctypes
import ipaddress
import os
import platform
import shutil
import socket
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any


ROOT_DIR = Path(__file__).resolve().parent.parent
ENGINE_DIR = ROOT_DIR / "engine"
UI_DIR = ROOT_DIR / "ui"
DATA_DIR = ROOT_DIR / "data"
MODELS_DIR = ROOT_DIR / "models"
RUNTIME_DIR = ROOT_DIR / "runtime"


@dataclass(frozen=True)
class EngineConfig:
    """Configurazione centralizzata di AI Chara-Play."""

    root_dir: Path = ROOT_DIR
    ui_dir: Path = UI_DIR
    data_dir: Path = DATA_DIR
    models_dir: Path = MODELS_DIR
    runtime_dir: Path = RUNTIME_DIR
    app_host: str = "127.0.0.1"
    app_port: int = 8765
    actor_host: str = "127.0.0.1"
    actor_port: int = 8771
    director_host: str = "127.0.0.1"
    director_port: int = 8772
    actor_context_tokens: int = 8192
    director_context_tokens: int = 4096
    director_cpu_threads: int = max(4, min(8, (os.cpu_count() or 8) // 2))

    @property
    def db_path(self) -> Path:
        new_path = self.data_dir / "ai_chara_play.db"
        legacy_path = self.data_dir / "project_master.db"
        if not new_path.exists() and legacy_path.exists():
            return legacy_path
        return new_path

    def ensure_directories(self) -> None:
        self.data_dir.mkdir(parents=True, exist_ok=True)
        self.models_dir.mkdir(parents=True, exist_ok=True)
        self.runtime_dir.mkdir(parents=True, exist_ok=True)


def find_llama_server_binary(runtime_dir: Path, role: str) -> Path | None:
    """Cerca il binario llama-server in runtime/ (separato cuda/cpu o unico) o nel PATH."""
    exe_names = ("llama-server.exe", "llama-server")
    subfolder = "cuda" if role == "actor" else "cpu"
    candidates: list[Path] = []
    for name in exe_names:
        candidates.append(runtime_dir / subfolder / name)
        candidates.append(runtime_dir / name)

    for candidate in candidates:
        if candidate.is_file():
            return candidate

    for name in exe_names:
        found = shutil.which(name)
        if found:
            return Path(found)
    return None


def _query_windows_ram_mb() -> tuple[int, int]:
    """Legge RAM totale e usata su Windows tramite GlobalMemoryStatusEx (senza dipendenze esterne)."""
    if platform.system() != "Windows":
        return 32768, 0
    try:
        class MEMORYSTATUSEX(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong),
                ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong),
                ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong),
                ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong),
                ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]

        stat = MEMORYSTATUSEX()
        stat.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(stat)):
            total_mb = int(stat.ullTotalPhys // (1024 * 1024))
            avail_mb = int(stat.ullAvailPhys // (1024 * 1024))
            return total_mb, max(0, total_mb - avail_mb)
    except Exception:
        pass
    return 32768, 0


def _query_nvidia_gpu() -> dict[str, Any] | None:
    """Legge nome GPU, VRAM totale e VRAM usata tramite nvidia-smi se disponibile."""
    nvidia_smi = shutil.which("nvidia-smi")
    if not nvidia_smi:
        return None
    try:
        res = subprocess.run(
            [
                nvidia_smi,
                "--query-gpu=name,memory.total,memory.used",
                "--format=csv,noheader,nounits",
            ],
            capture_output=True,
            text=True,
            timeout=1.5,
            check=False,
        )
        if res.returncode != 0 or not res.stdout.strip():
            return None
        first_line = res.stdout.strip().splitlines()[0]
        parts = [p.strip() for p in first_line.split(",")]
        if len(parts) >= 3:
            return {
                "gpu_name": parts[0],
                "vram_total_mb": int(float(parts[1])),
                "vram_used_mb": int(float(parts[2])),
            }
    except Exception:
        pass
    return None


def detect_hardware_profile() -> dict[str, Any]:
    """Restituisce il profilo hardware locale rilevato (con fallback sicuro)."""
    ram_total_mb, ram_used_mb = _query_windows_ram_mb()
    gpu = _query_nvidia_gpu() or {
        "gpu_name": "GPU NVIDIA (rilevamento non disponibile)",
        "vram_total_mb": 16384,
        "vram_used_mb": 0,
    }
    return {
        "gpu_name": gpu["gpu_name"],
        "vram_total_mb": gpu["vram_total_mb"],
        "vram_used_mb": gpu["vram_used_mb"],
        "ram_total_mb": ram_total_mb,
        "ram_used_mb": ram_used_mb,
        "cpu_name": platform.processor() or f"CPU ({os.cpu_count() or 8} thread)",
    }


def detect_lan_ip() -> str:
    """Rileva l'IP privato LAN del PC (RFC 1918) senza inviare traffico verso Internet."""
    try:
        hostname = socket.gethostname()
        for info in socket.getaddrinfo(hostname, None, socket.AF_INET):
            ip_str = info[4][0]
            ip_obj = ipaddress.ip_address(ip_str)
            if ip_obj.is_private and not ip_obj.is_loopback and not ip_obj.is_link_local:
                return ip_str
    except Exception:
        pass
    return "127.0.0.1"
