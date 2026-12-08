"""Finestra desktop nativa (pywebview / WebView2) e avvio integrato del server locale."""

from __future__ import annotations

import ctypes
import logging
import os
import platform
import shutil
import socket
import subprocess
import sys
import threading
import time
import webbrowser
from ctypes import wintypes
from pathlib import Path
from typing import Any

import httpx
import uvicorn

from engine import APP_NAME, GITHUB_REPO
from engine.config import EngineConfig
from engine.updater import _is_allowed_github_url


MIN_WINDOW_WIDTH = 960
MIN_WINDOW_HEIGHT = 640
VALID_RESIZE_DIRECTIONS: frozenset[str] = frozenset(
    {"n", "s", "e", "w", "ne", "nw", "se", "sw"}
)

# Costanti Win32 per posizionamento / area utile monitor / focus finestra
_MONITOR_DEFAULTTONEAREST = 2
_SWP_NOZORDER = 0x0004
_SWP_NOACTIVATE = 0x0010
_SWP_SHOWWINDOW = 0x0040
_SW_RESTORE = 9
_MB_OK = 0x00000000
_MB_ICONERROR = 0x00000010


if platform.system() == "Windows":
    class _MONITORINFO(ctypes.Structure):
        _fields_ = [
            ("cbSize", wintypes.DWORD),
            ("rcMonitor", wintypes.RECT),
            ("rcWork", wintypes.RECT),
            ("dwFlags", wintypes.DWORD),
        ]

    # Istanza privata di user32.dll: non modifica MAI il singleton globale ctypes.windll.user32 usato da pywebview
    _user32 = ctypes.WinDLL("user32", use_last_error=True)
    _user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    _user32.GetWindowRect.restype = wintypes.BOOL
    _user32.MonitorFromWindow.argtypes = [wintypes.HWND, wintypes.DWORD]
    _user32.MonitorFromWindow.restype = wintypes.HMONITOR
    _user32.GetMonitorInfoW.argtypes = [wintypes.HMONITOR, ctypes.POINTER(_MONITORINFO)]
    _user32.GetMonitorInfoW.restype = wintypes.BOOL
    _user32.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
    _user32.GetCursorPos.restype = wintypes.BOOL
    _user32.SetWindowPos.argtypes = [
        wintypes.HWND,
        wintypes.HWND,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        ctypes.c_int,
        wintypes.UINT,
    ]
    _user32.SetWindowPos.restype = wintypes.BOOL
    if hasattr(_user32, "GetDpiForWindow"):
        _user32.GetDpiForWindow.argtypes = [wintypes.HWND]
        _user32.GetDpiForWindow.restype = wintypes.UINT
    _WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    _user32.EnumWindows.argtypes = [_WNDENUMPROC, wintypes.LPARAM]
    _user32.EnumWindows.restype = wintypes.BOOL
    _user32.IsWindowVisible.argtypes = [wintypes.HWND]
    _user32.IsWindowVisible.restype = wintypes.BOOL
    _user32.IsIconic.argtypes = [wintypes.HWND]
    _user32.IsIconic.restype = wintypes.BOOL
    _user32.GetWindowTextLengthW.argtypes = [wintypes.HWND]
    _user32.GetWindowTextLengthW.restype = ctypes.c_int
    _user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    _user32.GetWindowTextW.restype = ctypes.c_int
    _user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
    _user32.ShowWindow.restype = wintypes.BOOL
    _user32.SetForegroundWindow.argtypes = [wintypes.HWND]
    _user32.SetForegroundWindow.restype = wintypes.BOOL
    _user32.MessageBoxW.argtypes = [wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.UINT]
    _user32.MessageBoxW.restype = ctypes.c_int


def compute_resized_rect(
    start_rect: tuple[int, int, int, int],
    dx: int,
    dy: int,
    direction: str,
    min_width: int,
    min_height: int,
) -> tuple[int, int, int, int]:
    """Calcola il nuovo rettangolo (left, top, right, bottom) durante il ridimensionamento.

    Garantisce il rispetto di min_width/min_height ancorando il bordo opposto.
    """
    left, top, right, bottom = start_rect

    if "e" in direction:
        right = max(left + min_width, right + dx)
    if "w" in direction:
        left = min(right - min_width, left + dx)
    if "s" in direction:
        bottom = max(top + min_height, bottom + dy)
    if "n" in direction:
        top = min(bottom - min_height, top + dy)

    return (left, top, right, bottom)


def _configure_startup_logger(data_dir: Path) -> logging.Logger:
    """Logger tecnico locale (solo errori di avvio, mai chat/PIN/token utente)."""
    logger = logging.getLogger("ai_chara_play.desktop")
    logger.setLevel(logging.INFO)
    if not logger.handlers:
        try:
            logs_dir = data_dir / "logs"
            logs_dir.mkdir(parents=True, exist_ok=True)
            handler = logging.FileHandler(logs_dir / "startup.log", encoding="utf-8")
            handler.setFormatter(
                logging.Formatter("%(asctime)s [%(levelname)s] %(message)s")
            )
            logger.addHandler(handler)
        except OSError:
            logger.addHandler(logging.NullHandler())
    return logger


def _wait_for_port(host: str, port: int, timeout_seconds: float = 15.0) -> bool:
    """Attende che il server locale risponda sulla porta TCP prima di aprire la finestra."""
    deadline = time.monotonic() + timeout_seconds
    while time.monotonic() < deadline:
        try:
            with socket.create_connection((host, port), timeout=0.4):
                return True
        except OSError:
            time.sleep(0.12)
    return False


def _is_port_open(host: str, port: int) -> bool:
    try:
        with socket.create_connection((host, port), timeout=0.35):
            return True
    except OSError:
        return False


def _is_ai_chara_play_running(host: str, port: int) -> bool:
    """Verifica che sulla porta locale risponda effettivamente AI Chara-Play prima di riutilizzarla."""
    if not _is_port_open(host, port):
        return False
    try:
        resp = httpx.get(f"http://{host}:{port}/api/v1/system/status", timeout=1.0)
        if resp.status_code == 200:
            data = resp.json()
            return isinstance(data, dict) and data.get("app_name") == APP_NAME
    except Exception:
        return False
    return False


def _find_msedge_executable() -> str | None:
    """Cerca msedge.exe nel PATH, nel Registro Windows e nei percorsi standard di Windows."""
    found = shutil.which("msedge") or shutil.which("msedge.exe")
    if found:
        return found
    if platform.system() != "Windows":
        return None
    candidates = [
        Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Microsoft" / "Edge" / "Application" / "msedge.exe",
        Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Microsoft" / "Edge" / "Application" / "msedge.exe",
        Path(os.environ.get("LOCALAPPDATA", "")) / "Microsoft" / "Edge" / "Application" / "msedge.exe",
    ]
    for path in candidates:
        try:
            if path.is_file():
                return str(path)
        except OSError:
            continue
    try:
        import winreg

        for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
            try:
                with winreg.OpenKey(
                    hive,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe",
                ) as key:
                    val, _ = winreg.QueryValueEx(key, None)
                    if val and Path(val).is_file():
                        return str(val)
            except OSError:
                continue
    except Exception:
        pass
    return None


def _focus_existing_desktop_window() -> bool:
    """Porta in primo piano la finestra desktop di AI Chara-Play già aperta (istanza unica)."""
    if platform.system() != "Windows":
        return False
    matched_hwnds: list[int] = []
    prefix = APP_NAME.lower()

    def _enum_cb(hwnd: int, _lparam: int) -> bool:
        try:
            if not _user32.IsWindowVisible(hwnd):
                return True
            length = _user32.GetWindowTextLengthW(hwnd)
            if length <= 0:
                return True
            buf = ctypes.create_unicode_buffer(length + 1)
            _user32.GetWindowTextW(hwnd, buf, length + 1)
            title = buf.value.strip().lower()
            if title == prefix or title.startswith(f"{prefix} ") or title.startswith(f"{prefix} —"):
                matched_hwnds.append(int(hwnd))
                return False
        except Exception:
            pass
        return True

    cb = _WNDENUMPROC(_enum_cb)
    _user32.EnumWindows(cb, 0)
    if not matched_hwnds:
        return False
    hwnd = matched_hwnds[0]
    if _user32.IsIconic(hwnd):
        _user32.ShowWindow(hwnd, _SW_RESTORE)
    _user32.SetForegroundWindow(hwnd)
    return True


def _show_desktop_error_dialog(message: str) -> None:
    if platform.system() == "Windows":
        try:
            _user32.MessageBoxW(0, message, f"{APP_NAME} — Errore Avvio", _MB_OK | _MB_ICONERROR)
            return
        except Exception:
            pass


def _open_browser_fallback(url: str) -> bool:
    """Fallback isolato SOLO su finestra app dedicata Microsoft Edge (--app).

    Non apre MAI il browser predefinito dell'utente (es. Brave/Chrome) per evitare
    che AI Chara-Play venga mostrato in una scheda browser normale.
    """
    msedge_exe = _find_msedge_executable()
    if msedge_exe:
        try:
            subprocess.Popen(
                [msedge_exe, f"--app={url}"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            return True
        except OSError:
            pass
    _show_desktop_error_dialog(
        "Impossibile avviare la finestra desktop di AI Chara-Play (WebView2/Edge non disponibile).\n"
        "Installa o ripara 'Microsoft Edge WebView2 Runtime' su Windows e riprova."
    )
    return False


def _get_winforms_instance(window: Any) -> Any | None:
    if platform.system() != "Windows" or window is None:
        return None
    try:
        from webview.platforms.winforms import BrowserView  # type: ignore[import-untyped]

        return BrowserView.instances.get(getattr(window, "uid", None))
    except Exception:
        return None


def _get_window_hwnd(window: Any) -> int | None:
    form = _get_winforms_instance(window)
    if form is None:
        return None
    try:
        return int(form.Handle.ToInt64())
    except Exception:
        try:
            return int(form.Handle.ToInt32())
        except Exception:
            return None


def _win32_get_window_rect(hwnd: int) -> tuple[int, int, int, int] | None:
    if platform.system() != "Windows":
        return None
    rect = wintypes.RECT()
    if _user32.GetWindowRect(hwnd, ctypes.byref(rect)):
        return (int(rect.left), int(rect.top), int(rect.right), int(rect.bottom))
    return None


def _win32_get_monitor_work_area(hwnd: int) -> tuple[int, int, int, int] | None:
    """Restituisce l'area utile (rcWork) del monitor corrente, escludendo la barra delle applicazioni."""
    if platform.system() != "Windows":
        return None
    hmon = _user32.MonitorFromWindow(hwnd, _MONITOR_DEFAULTTONEAREST)
    if not hmon:
        return None
    mi = _MONITORINFO()
    mi.cbSize = ctypes.sizeof(_MONITORINFO)
    if not _user32.GetMonitorInfoW(hmon, ctypes.byref(mi)):
        return None
    w = mi.rcWork
    return (int(w.left), int(w.top), int(w.right), int(w.bottom))


def _win32_get_cursor_pos() -> tuple[int, int] | None:
    if platform.system() != "Windows":
        return None
    pt = wintypes.POINT()
    if _user32.GetCursorPos(ctypes.byref(pt)):
        return (int(pt.x), int(pt.y))
    return None


def _win32_get_dpi_scale(hwnd: int) -> float:
    if platform.system() != "Windows":
        return 1.0
    try:
        if hasattr(_user32, "GetDpiForWindow"):
            dpi = int(_user32.GetDpiForWindow(hwnd))
            if dpi > 0:
                return dpi / 96.0
    except Exception:
        pass
    return 1.0


def _win32_set_window_rect(hwnd: int, rect: tuple[int, int, int, int], activate: bool = False) -> bool:
    if platform.system() != "Windows":
        return False
    left, top, right, bottom = rect
    width = max(1, right - left)
    height = max(1, bottom - top)
    flags = _SWP_NOZORDER | (_SWP_SHOWWINDOW if activate else _SWP_NOACTIVATE)
    return bool(
        _user32.SetWindowPos(
            hwnd, 0, left, top, width, height, flags
        )
    )


def _sync_winforms_maximized_bounds(window: Any) -> None:
    """Imposta MaximizedBounds sull'area utile del monitor come protezione extra (es. Win+Freccia Su)."""
    form = _get_winforms_instance(window)
    if form is None:
        return
    try:
        import System.Windows.Forms as WinForms  # type: ignore[import-untyped]
        from System import Func, Type  # type: ignore[import-untyped]

        def _apply() -> None:
            screen = WinForms.Screen.FromHandle(form.Handle)
            if screen is not None:
                form.MaximizedBounds = screen.WorkingArea

        if form.InvokeRequired:
            form.Invoke(Func[Type](_apply))
        else:
            _apply()
    except Exception:
        pass


class DesktopWindowBridge:
    """Bridge JavaScript sicuro esposto alla sola finestra desktop pywebview."""

    def __init__(
        self,
        min_width: int = MIN_WINDOW_WIDTH,
        min_height: int = MIN_WINDOW_HEIGHT,
    ) -> None:
        self._window: Any = None
        self._maximized: bool = False
        self._restore_rect: tuple[int, int, int, int] | None = None
        self._on_close_requested: Any = None
        self._min_width: int = min_width
        self._min_height: int = min_height
        self._resize_state: dict[str, Any] | None = None

    def _attach(self, window: Any, on_close_requested: Any = None) -> None:
        self._window = window
        self._on_close_requested = on_close_requested
        try:
            window.events.shown += lambda: _sync_winforms_maximized_bounds(window)
            window.events.moved += lambda *_a: _sync_winforms_maximized_bounds(window)
        except Exception:
            pass

    def is_desktop_shell(self) -> bool:
        return True

    def is_maximized(self) -> bool:
        return bool(self._maximized)

    def minimize(self) -> bool:
        if self._window is None:
            return False
        self._window.minimize()
        return True

    def toggle_maximize(self) -> dict[str, bool]:
        """Ingrandisce nell'area utile del monitor (senza coprire la taskbar di Windows) o ripristina."""
        if self._window is None:
            return {"maximized": False}

        hwnd = _get_window_hwnd(self._window)
        if hwnd is not None and platform.system() == "Windows":
            if self._maximized:
                target = self._restore_rect
                if target is None:
                    work = _win32_get_monitor_work_area(hwnd)
                    if work is not None:
                        wl, wt, wr, wb = work
                        w = min(1360, wr - wl)
                        h = min(860, wb - wt)
                        left = wl + max(0, (wr - wl - w) // 2)
                        top = wt + max(0, (wb - wt - h) // 2)
                        target = (left, top, left + w, top + h)
                if target is not None:
                    _win32_set_window_rect(hwnd, target, activate=True)
                self._maximized = False
            else:
                work = _win32_get_monitor_work_area(hwnd)
                if work is not None:
                    current = _win32_get_window_rect(hwnd)
                    if current is not None:
                        self._restore_rect = current
                    _win32_set_window_rect(hwnd, work, activate=True)
                    self._maximized = True
                else:
                    self._window.maximize()
                    self._maximized = True
            return {"maximized": self._maximized}

        # Fallback non-Windows / test
        if self._maximized:
            self._window.restore()
            self._maximized = False
        else:
            self._window.maximize()
            self._maximized = True
        return {"maximized": self._maximized}

    def begin_resize(
        self,
        direction: str,
        screen_x: float | None = None,
        screen_y: float | None = None,
    ) -> bool:
        """Inizia il ridimensionamento manuale da uno degli 8 bordi/angoli della finestra."""
        if self._maximized or direction not in VALID_RESIZE_DIRECTIONS:
            self._resize_state = None
            return False
        hwnd = _get_window_hwnd(self._window)
        if hwnd is None:
            self._resize_state = None
            return False
        start_rect = _win32_get_window_rect(hwnd)
        if start_rect is None:
            self._resize_state = None
            return False
        scale = _win32_get_dpi_scale(hwnd)
        win_cursor = _win32_get_cursor_pos()
        if win_cursor is not None:
            cursor_mode = "win32"
            start_cursor = win_cursor
        elif screen_x is not None and screen_y is not None:
            cursor_mode = "js"
            start_cursor = (int(round(float(screen_x) * scale)), int(round(float(screen_y) * scale)))
        else:
            self._resize_state = None
            return False
        self._resize_state = {
            "hwnd": hwnd,
            "direction": direction,
            "start_rect": start_rect,
            "start_cursor": start_cursor,
            "cursor_mode": cursor_mode,
            "scale": scale,
            "min_w": int(round(self._min_width * scale)),
            "min_h": int(round(self._min_height * scale)),
        }
        return True

    def step_resize(
        self,
        screen_x: float | None = None,
        screen_y: float | None = None,
    ) -> bool:
        """Aggiorna dimensioni e posizione della finestra seguendo il cursore in tempo reale."""
        state = self._resize_state
        if not state:
            return False
        if state["cursor_mode"] == "win32":
            cur = _win32_get_cursor_pos()
            if cur is None:
                return False
        else:
            if screen_x is None or screen_y is None:
                return False
            scale = float(state["scale"])
            cur = (int(round(float(screen_x) * scale)), int(round(float(screen_y) * scale)))
        sx, sy = state["start_cursor"]
        new_rect = compute_resized_rect(
            state["start_rect"],
            dx=cur[0] - sx,
            dy=cur[1] - sy,
            direction=state["direction"],
            min_width=state["min_w"],
            min_height=state["min_h"],
        )
        return _win32_set_window_rect(state["hwnd"], new_rect, activate=False)

    def end_resize(self) -> bool:
        self._resize_state = None
        return True

    def close(self) -> bool:
        self._resize_state = None
        if self._on_close_requested is not None:
            try:
                self._on_close_requested()
            except Exception:
                pass
        if self._window is not None:
            try:
                self._window.destroy()
            except Exception:
                pass
        return True

    def open_external_url(self, url: str) -> bool:
        """Apre nel browser di sistema solo URL HTTPS validati verso la repository ufficiale."""
        if not _is_allowed_github_url(url, GITHUB_REPO):
            return False
        return bool(webbrowser.open(url))


def run_desktop_app(app: Any, cfg: EngineConfig) -> int:
    """Avvia il server FastAPI in background e apre la finestra desktop senza cornice.

    Se AI Chara-Play è già in esecuzione, porta in primo piano la finestra esistente
    senza aprirne di duplicate né aprire il browser predefinito (Brave/Chrome).
    """
    # Sotto pythonw.exe stdout/stderr possono essere None fin dall'inizio: evita crash in uvicorn/webview
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8")
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8")

    logger = _configure_startup_logger(cfg.data_dir)
    app_url = f"http://127.0.0.1:{cfg.app_port}/"

    # Se una sessione di AI Chara-Play è già attiva sulla stessa porta, porta in primo piano la finestra;
    # se invece la porta è occupata da un altro servizio sconosciuto, rifiuta di agganciare il bridge.
    port_open = _is_port_open("127.0.0.1", cfg.app_port)
    already_running = _is_ai_chara_play_running("127.0.0.1", cfg.app_port) if port_open else False
    if port_open and not already_running:
        logger.error("Porta %s già occupata da un servizio diverso da %s.", cfg.app_port, APP_NAME)
        return 1
    if already_running and _focus_existing_desktop_window():
        logger.info("Istanza %s già attiva su porta %s: finestra esistente portata in primo piano.", APP_NAME, cfg.app_port)
        return 0
    server: uvicorn.Server | None = None
    server_thread: threading.Thread | None = None
    server_error: list[BaseException] = []

    if not already_running:
        use_log_config = None if (sys.stdout is None or sys.stderr is None) else uvicorn.config.LOGGING_CONFIG
        uv_config = uvicorn.Config(
            app,
            host=cfg.app_host,
            port=cfg.app_port,
            log_level="warning",
            log_config=use_log_config,
        )
        server = uvicorn.Server(uv_config)
        # Disattiva installazione signal handler nel thread secondario (Windows / non-main thread)
        server.install_signal_handlers = lambda: None  # type: ignore[method-assign]

        def _serve() -> None:
            try:
                server.run()
            except BaseException as exc:  # pragma: no cover
                server_error.append(exc)

        server_thread = threading.Thread(target=_serve, name="aicp-uvicorn", daemon=True)
        server_thread.start()

        if not _wait_for_port("127.0.0.1", cfg.app_port, timeout_seconds=15.0):
            if server_error:
                logger.error("Errore avvio server locale: %s", server_error[0])
            else:
                logger.error("Timeout avvio server locale su %s", app_url)
            return 1

    window_holder: dict[str, Any] = {"window": None}
    shutdown_started = threading.Event()

    def request_shutdown() -> None:
        if shutdown_started.is_set():
            return
        shutdown_started.set()
        if server is not None:
            server.should_exit = True
        win = window_holder.get("window")
        if win is not None:
            try:
                win.destroy()
            except Exception:
                pass

    # Espone il gancio di chiusura pulita al backend (es. prima di un riavvio post-aggiornamento)
    app.state.request_shutdown = request_shutdown
    app.state.desktop_shell = True

    try:
        import webview  # type: ignore[import-untyped]
    except ImportError as exc:
        logger.warning("pywebview non disponibile (%s): uso fallback finestra Edge --app.", exc)
        app.state.desktop_shell = False
        ok_fb = _open_browser_fallback(app_url)
        if ok_fb and server_thread is not None:
            try:
                while server_thread.is_alive():
                    server_thread.join(timeout=0.5)
            except KeyboardInterrupt:
                request_shutdown()
        return 0 if ok_fb else 1

    bridge = DesktopWindowBridge()

    def _on_window_closed() -> None:
        if server is not None:
            server.should_exit = True

    try:
        # Impedisce a WebView2 di aprire automaticamente link o popup nel browser predefinito (Brave/Chrome)
        try:
            webview.settings["OPEN_EXTERNAL_LINKS_IN_BROWSER"] = False
        except Exception:
            pass

        window = webview.create_window(
            title=f"{APP_NAME} — Salotto Letterario",
            url=app_url,
            js_api=bridge,
            width=1360,
            height=860,
            min_size=(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
            resizable=True,
            frameless=True,
            easy_drag=False,
            shadow=True,
            background_color="#121114",
            text_select=True,
        )
        window_holder["window"] = window
        bridge._attach(window, on_close_requested=_on_window_closed)
        try:
            window.events.closed += _on_window_closed
        except Exception:
            pass

        webview.start(
            gui="edgechromium",
            debug=False,
            private_mode=True,
        )
    except Exception as exc:
        logger.error("Errore finestra desktop WebView2 (%s): avvio fallback finestra Edge --app.", exc)
        app.state.desktop_shell = False
        ok_fb = _open_browser_fallback(app_url)
        if ok_fb and server_thread is not None:
            try:
                while server_thread.is_alive():
                    server_thread.join(timeout=0.5)
            except KeyboardInterrupt:
                request_shutdown()
        return 0 if ok_fb else 1
    finally:
        if server is not None:
            server.should_exit = True
        if server_thread is not None:
            server_thread.join(timeout=6.0)

    return 0
