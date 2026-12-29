#!/usr/bin/env python3
# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
api_server.py — Titofy
Microservicio local FastAPI que expone el motor Whisper y resolución de letras como endpoints HTTP.

Uso:
    python api_server.py
    npm run api

Endpoints:
    POST /transcribe         → Transcribir audio a LRC (async con task_id)
    POST /align              → Forced alignment con letra existente
    POST /postprocess        → Limpiar un .lrc existente
    POST /lyrics/resolve     → Resuelve letras con motor híbrido
    GET  /status/{task_id}   → Estado de una tarea en curso
    GET  /tasks              → Lista todas las tareas
    GET  /health             → Estado del servidor
    GET  /models             → Modelos Whisper disponibles y su estado
    POST /models/preload     → Precarga/descarga de modelo
    GET  /models/status/{m}  → Estado de un modelo específico
    GET  /config             → Configuración actual
    POST /shutdown           → Apagado controlado para recarga
"""

import os
import sys

# Give synced source modules precedence over PyInstaller's _MEI archive before
# importing any project module. This is harmless in regular Python launches.
_pypath_env = os.environ.get("PYTHONPATH", "")
for _p in reversed(_pypath_env.split(os.pathsep)):
    _p = _p.strip()
    if _p:
        while _p in sys.path:
            sys.path.remove(_p)
        sys.path.insert(0, _p)

# Inicializar entorno Windows si aplica (UTF-8, DLLs y parches)
if os.name == "nt":
    try:
        from windows import setup_windows_runtime
        setup_windows_runtime()
    except Exception:
        pass

# Asegurar que el directorio de trabajo (backend) esté en sys.path con máxima prioridad
cwd_dir = os.path.abspath(os.getcwd())
if cwd_dir not in sys.path:
    sys.path.insert(0, cwd_dir)
if getattr(sys, "frozen", False):
    exe_dir = os.path.dirname(sys.executable)
    if exe_dir not in sys.path:
        sys.path.insert(0, exe_dir)
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
# Cuando corre como exe congelado, anteponer PYTHONPATH al final (mayor prioridad)
# para que los .py reales del workspace ganen sobre _MEI
if getattr(sys, "frozen", False):
    _pypath_env = os.environ.get("PYTHONPATH", "")
    for _p in reversed(_pypath_env.split(os.pathsep)):
        _p = _p.strip()
        if _p:
            while _p in sys.path:
                sys.path.remove(_p)
            sys.path.insert(0, _p)

from logger import SafeStream, get_logger
if not isinstance(sys.stdout, SafeStream):
    sys.stdout = SafeStream(sys.stdout)
if not isinstance(sys.stderr, SafeStream):
    sys.stderr = SafeStream(sys.stderr)

import threading
from typing import Optional

# Limitar hilos de CPU para que Whisper / CTranslate2 no saturen la CPU
max_threads = str(min(4, max(1, (os.cpu_count() or 4) // 2)))
os.environ.setdefault("OMP_NUM_THREADS", max_threads)
os.environ.setdefault("MKL_NUM_THREADS", max_threads)
os.environ.setdefault("OPENBLAS_NUM_THREADS", max_threads)
os.environ.setdefault("VECLIB_MAXIMUM_THREADS", max_threads)
os.environ.setdefault("NUMEXPR_NUM_THREADS", max_threads)
os.environ.setdefault("CT2_NUM_THREADS", max_threads)

from fastapi import FastAPI, HTTPException
from fastapi.middleware.cors import CORSMiddleware

from lyric_config import get_config
from server.schemas import (
    TaskState,
    TranscribeRequest,
    AlignRequest,
    PostprocessRequest,
    ResolveLyricsRequest,
    PreloadModelRequest,
    ExtractYouTubeRequest,
    YouTubeStreamRequest,
    YouTubeDownloadRequest,
)
from server.auth import TokenMiddleware, load_or_create_token
from server.process import start_parent_watchdog, free_port_if_in_use
from server.tasks import (
    tasks,
    model_cache,
    model_download_status,
    task_lock,
    get_model,
    run_transcription,
    run_alignment,
    download_worker,
)

log = get_logger("api")
cfg = get_config()

# ──────────────────────────────────────────────────────────────────────────────
# App FastAPI
# ──────────────────────────────────────────────────────────────────────────────

app = FastAPI(
    title="Titofy API",
    description="Motor de transcripción y sincronización de letras offline",
    version="1.0.0",
)

# Sin CORS abierto: la app de escritorio no es un navegador y no necesita CORS; abrirlo a
# "*" dejaba que cualquier web leyera las respuestas de la API local.
app.add_middleware(CORSMiddleware, allow_origins=[], allow_methods=["*"], allow_headers=["*"])
app.add_middleware(TokenMiddleware, token=load_or_create_token())

# ──────────────────────────────────────────────────────────────────────────────
# Endpoints
# ──────────────────────────────────────────────────────────────────────────────

from server.routes_tasks import router as tasks_router
from server.routes_lyrics import router as lyrics_router
from server.routes_models import router as models_router
from server.routes_subtitles import router as subtitles_router

app.include_router(tasks_router)
app.include_router(lyrics_router)
app.include_router(models_router)
app.include_router(subtitles_router)


if __name__ == "__main__":
    import multiprocessing
    multiprocessing.freeze_support()

    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--parent-pid", type=int, default=0, help="PID del proceso padre")
    parsed_args, _ = parser.parse_known_args()
    if parsed_args.parent_pid > 0:
        log.info(f"Iniciando watchdog para proceso padre PID {parsed_args.parent_pid}")
        start_parent_watchdog(parsed_args.parent_pid)

    import uvicorn
    host = cfg["api"]["host"]
    port = cfg["api"]["port"]
    free_port_if_in_use(port)
    log.info(f"Titofy API iniciando en http://{host}:{port}")
    uvicorn.run(app, host=host, port=port, reload=False, workers=1, log_level="warning")
