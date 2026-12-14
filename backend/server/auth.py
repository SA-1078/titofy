# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
server/auth.py — Token compartido para la API local.

Sin esto, cualquier página web abierta en el navegador podía llamar a
`http://127.0.0.1:8642` (p. ej. `POST /shutdown`, o `/youtube/download` con una carpeta
destino arbitraria): una petición "simple" no pasa por preflight CORS. El cliente de
Flutter ya envía `X-Titofy-Token` (ver `ServerTokenClient`); aquí se exige.

El token es `TITOFY_SERVER_TOKEN` si está definido; si no, se genera uno al arrancar y se
publica en `~/.titofy/server.token` (permisos 600), el mismo archivo que lee el cliente.
"""

import hmac
import os
import secrets

from starlette.middleware.base import BaseHTTPMiddleware
from starlette.responses import JSONResponse

TOKEN_HEADER = "x-titofy-token"
OPEN_PATHS = {"/health"}


def token_file_path() -> str:
    home = os.environ.get("USERPROFILE") or os.environ.get("HOME") or os.path.expanduser("~")
    return os.path.join(home, ".titofy", "server.token")


def load_or_create_token() -> str:
    env = (os.environ.get("TITOFY_SERVER_TOKEN") or "").strip()
    if env:
        return env
    token = secrets.token_urlsafe(32)
    path = token_file_path()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(token)
    return token


class TokenMiddleware(BaseHTTPMiddleware):
    def __init__(self, app, token: str):
        super().__init__(app)
        self._token = token

    async def dispatch(self, request, call_next):
        if request.method == "OPTIONS" or request.url.path in OPEN_PATHS:
            return await call_next(request)
        sent = request.headers.get(TOKEN_HEADER, "")
        if not hmac.compare_digest(sent.encode(), self._token.encode()):
            return JSONResponse({"detail": "Token inválido o ausente"}, status_code=401)
        return await call_next(request)
