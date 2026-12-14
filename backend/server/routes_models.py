# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
server/routes_models.py — Endpoints de salud, modelos, configuración y apagado.
"""

import os
import threading
from typing import Optional

from fastapi import APIRouter

from logger import get_logger
from lyric_config import get_config
from server.schemas import (
    PreloadModelRequest,
)
from server.tasks import (
    tasks,
    model_cache,
    model_download_status,
    download_worker,
)

log = get_logger("api")
cfg = get_config()
router = APIRouter()


@router.get("/health")
async def health():
    """Estado del servidor."""
    return {
        "status": "ok",
        "models_loaded": list(model_cache.keys()),
        "active_tasks": len([t for t in list(tasks.values()) if t.status in ("queued", "running")]),
        "total_tasks": len(tasks),
    }


@router.get("/models")
async def list_models():
    """Consulta los 3 modelos Whisper oficiales (base, small, turbo) y su estado de descarga."""
    try:
        from whisper_engine.loader import is_model_downloaded
        models = [
            {
                "id": "base",
                "name": "BASE (Rápido)",
                "size": "~145 MB",
                "description": "Rápido y ligero para audios claros",
                "downloaded": is_model_downloaded("base"),
            },
            {
                "id": "small",
                "name": "SMALL (Recomendado)",
                "size": "~465 MB",
                "description": "Equilibrado en precisión y velocidad",
                "downloaded": is_model_downloaded("small"),
            },
            {
                "id": "turbo",
                "name": "TURBO (large-v3)",
                "size": "~1.5 GB",
                "description": "Máxima fidelidad en canciones complejas",
                "downloaded": is_model_downloaded("turbo"),
            },
        ]
        return {"models": models, "loaded": list(model_cache.keys())}
    except Exception as e:
        return {"models": [], "error": str(e)}


@router.post("/models/preload")
async def preload_model(req: Optional[PreloadModelRequest] = None):
    """Descarga/precarga en caché un modelo Whisper por adelantado sin bloquear."""
    model_name = (req.model if req and req.model else "small")
    from whisper_engine.loader import is_model_downloaded
    if is_model_downloaded(model_name) and model_name in model_cache:
        model_download_status[model_name] = {"status": "ready", "error": None}
        return {"status": "ready", "model": model_name, "downloaded": True}

    current = model_download_status.get(model_name, {})
    if current.get("status") == "downloading":
        return {"status": "downloading", "model": model_name, "downloaded": False}

    model_download_status[model_name] = {"status": "downloading", "error": None}
    thread = threading.Thread(target=download_worker, args=(model_name,), daemon=True)
    thread.start()
    return {"status": "downloading", "model": model_name, "downloaded": False}


@router.get("/models/status/{model_name}")
async def get_model_status(model_name: str):
    """Consulta el estado de descarga de un modelo."""
    from whisper_engine.loader import is_model_downloaded
    if is_model_downloaded(model_name):
        return {"model": model_name, "status": "ready", "error": None}
    status = model_download_status.get(model_name, {"status": "not_downloaded", "error": None})
    return {"model": model_name, **status}


@router.get("/config")
async def get_config_endpoint():
    """Configuración actual."""
    return get_config()


@router.post("/shutdown")
async def shutdown():
    """Permite reiniciar el proceso del servidor para recargar código actualizado."""
    def _kill():
        import time
        time.sleep(0.2)
        os._exit(0)
    threading.Thread(target=_kill, daemon=True).start()
    return {"status": "shutting_down"}
