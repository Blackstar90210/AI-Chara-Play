"""Sicurezza LAN e autenticazione PIN per accesso Smartphone sulla rete Wi-Fi locale."""

from __future__ import annotations

import hashlib
import hmac
import io
import ipaddress
import secrets
import time
from dataclasses import dataclass

import segno


SESSION_COOKIE_NAME = "pm_lan_session"
SESSION_TTL_SECONDS = 12 * 3600
MAX_PIN_ATTEMPTS = 5
LOCKOUT_SECONDS = 60


def is_loopback_ip(ip_str: str) -> bool:
    try:
        return ipaddress.ip_address(ip_str).is_loopback
    except ValueError:
        return False


_RFC1918_AND_ULA_NETWORKS = (
    ipaddress.ip_network("10.0.0.0/8"),
    ipaddress.ip_network("172.16.0.0/12"),
    ipaddress.ip_network("192.168.0.0/16"),
    ipaddress.ip_network("fc00::/7"),
)


def is_private_lan_ip(ip_str: str) -> bool:
    """Consente esclusivamente loopback o vere reti locali RFC 1918 / IPv6 ULA (mai Internet pubblico)."""
    try:
        addr = ipaddress.ip_address(ip_str)
        if addr.is_loopback:
            return True
        return any(addr in net for net in _RFC1918_AND_ULA_NETWORKS)
    except ValueError:
        return False


def _generate_pin() -> str:
    return "".join(str(secrets.randbelow(10)) for _ in range(6))


@dataclass
class AttemptRecord:
    failures: int = 0
    locked_until: float = 0.0


class LanAuthManager:
    """Gestisce abilitazione LAN, PIN 6 cifre, cookie di sessione e rate-limit anti-forza bruta.

    Nota di sicurezza: PIN e token di sessione non vengono mai scritti nei log né nell'URL del QR.
    """

    def __init__(self, lan_ip: str, port: int) -> None:
        self.lan_ip = lan_ip
        self.port = port
        self.enabled: bool = False
        self.pin_mode: str = "temporary"
        self._pin_salt: bytes = secrets.token_bytes(16)
        self._pin_hash: str = ""
        self._pin_current: str = ""
        self._sessions: dict[str, float] = {}
        self._attempts: dict[str, AttemptRecord] = {}
        self.regenerate_pin(custom_pin=None, revoke_existing=True)

    @property
    def lan_url(self) -> str:
        return f"http://{self.lan_ip}:{self.port}/"

    def _hash_pin(self, pin: str) -> str:
        return hashlib.sha256(self._pin_salt + pin.encode("utf-8")).hexdigest()

    def format_pin(self) -> str:
        return f"{self._pin_current[:3]}-{self._pin_current[3:]}"

    def set_enabled(self, enabled: bool) -> None:
        self.enabled = bool(enabled)
        if not self.enabled:
            self._sessions.clear()

    def regenerate_pin(self, custom_pin: str | None = None, revoke_existing: bool = True) -> None:
        if custom_pin is not None:
            digits = "".join(ch for ch in str(custom_pin) if ch.isdigit())
            if len(digits) != 6:
                raise ValueError("Il PIN deve contenere esattamente 6 cifre.")
            pin = digits
            self.pin_mode = "custom"
        else:
            pin = _generate_pin()
            self.pin_mode = "temporary"

        self._pin_salt = secrets.token_bytes(16)
        self._pin_current = pin
        self._pin_hash = self._hash_pin(pin)
        if revoke_existing:
            self._sessions.clear()

    def _prune_sessions(self) -> None:
        now = time.time()
        expired = [tok for tok, exp in self._sessions.items() if exp <= now]
        for tok in expired:
            self._sessions.pop(tok, None)

    def build_qr_svg(self) -> str:
        """Genera un QR Code SVG reale e scansionabile offline contenente SOLO lan_url (mai il PIN)."""
        qr = segno.make(self.lan_url, error="m")
        buf = io.BytesIO()
        qr.save(buf, kind="svg", xmldecl=False, scale=5, border=2, dark="#121114", light="#ffffff")
        return buf.getvalue().decode("utf-8")

    def get_localhost_config(self) -> dict[str, object]:
        """Espone il PIN solo al PC locale (localhost), mai ai dispositivi remoti."""
        self._prune_sessions()
        return {
            "enabled": self.enabled,
            "lan_ip": self.lan_ip,
            "port": self.port,
            "lan_url": self.lan_url,
            "qr_svg": self.build_qr_svg(),
            "pin_display": self.format_pin(),
            "pin_mode": self.pin_mode,
            "active_sessions": len(self._sessions),
        }

    def verify_pin_and_issue_token(self, client_ip: str, pin_input: str) -> tuple[str | None, str | None, int]:
        """Restituisce (token, error_code, http_status)."""
        if not self.enabled and not is_loopback_ip(client_ip):
            return None, "LAN_DISABLED", 403

        now = time.time()
        rec = self._attempts.setdefault(client_ip, AttemptRecord())
        if rec.locked_until > now:
            return None, "PIN_RATE_LIMITED", 429

        digits = "".join(ch for ch in str(pin_input or "") if ch.isdigit())
        candidate_hash = self._hash_pin(digits)
        if hmac.compare_digest(candidate_hash, self._pin_hash):
            rec.failures = 0
            rec.locked_until = 0.0
            token = secrets.token_urlsafe(32)
            self._sessions[token] = now + SESSION_TTL_SECONDS
            return token, None, 200

        rec.failures += 1
        if rec.failures >= MAX_PIN_ATTEMPTS:
            rec.failures = 0
            rec.locked_until = now + LOCKOUT_SECONDS
            return None, "PIN_RATE_LIMITED", 429
        return None, "PIN_REQUIRED", 401

    def is_request_authorized(self, client_ip: str, token: str | None) -> tuple[bool, str | None, int]:
        """Valida l'origine e (se non localhost) il token di sessione LAN."""
        if is_loopback_ip(client_ip):
            return True, None, 200
        if not is_private_lan_ip(client_ip):
            return False, "LAN_DISABLED", 403
        if not self.enabled:
            return False, "LAN_DISABLED", 403
        self._prune_sessions()
        if token and token in self._sessions:
            return True, None, 200
        return False, "PIN_REQUIRED", 401

    def revoke_token(self, token: str | None) -> None:
        if token:
            self._sessions.pop(token, None)

    def active_session_count(self) -> int:
        self._prune_sessions()
        return len(self._sessions)
