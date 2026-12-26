# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
server/routes_tasks.py — Endpoints de tareas: transcripción, alineación, post-proceso y estado.
"""

import os
import threading

from fastapi import APIRouter, HTTPException

from logger import get_logger
from lyric_config import get_config
from server.schemas import (
    TaskState,
    TranscribeRequest,
    AlignRequest,
    PostprocessRequest,
)
from server.tasks import (
    register_task,
    snapshot_tasks,
    tasks,
    run_transcription,
    run_alignment,
)

log = get_logger("api")
cfg = get_config()
router = APIRouter()


@router.post("/transcribe")
def transcribe(req: TranscribeRequest):
    """Inicia una transcripción en background. Retorna task_id para polling."""
    if req.audio_path.startswith("youtube:"):
        try:
            from youtube.downloader import download_youtube_audio_track
            dl_info = download_youtube_audio_track(video_id=req.audio_path)
            if dl_info and dl_info.get("file_path") and os.path.exists(dl_info["file_path"]):
                req.audio_path = dl_info["file_path"]
        except Exception as e:
            log.warning(f"Error auto-descargando audio de YouTube en transcribe: {e}")

    if not os.path.exists(req.audio_path):
        raise HTTPException(status_code=404, detail=f"Audio no encontrado: {req.audio_path}")

    task = TaskState("transcribe", req.audio_path)
    register_task(task)

    thread = threading.Thread(target=run_transcription, args=(task, req), daemon=True)
    thread.start()

    log.info(f"Tarea creada [{task.task_id}]: transcribe {req.audio_path}")
    return {"task_id": task.task_id, "status": "queued"}


@router.post("/align")
def align(req: AlignRequest):
    """Inicia forced alignment en background."""
    if req.audio_path.startswith("youtube:"):
        try:
            from youtube.downloader import download_youtube_audio_track
            dl_info = download_youtube_audio_track(video_id=req.audio_path)
            if dl_info and dl_info.get("file_path") and os.path.exists(dl_info["file_path"]):
                req.audio_path = dl_info["file_path"]
        except Exception as e:
            log.warning(f"Error auto-descargando audio de YouTube en align: {e}")

    if not os.path.exists(req.audio_path):
        raise HTTPException(status_code=404, detail=f"Audio no encontrado: {req.audio_path}")

    task = TaskState("align", req.audio_path)
    register_task(task)

    thread = threading.Thread(target=run_alignment, args=(task, req), daemon=True)
    thread.start()

    log.info(f"Tarea creada [{task.task_id}]: align {req.audio_path}")
    return {"task_id": task.task_id, "status": "queued"}


@router.post("/postprocess")
def postprocess(req: PostprocessRequest):
    """Post-procesa un .lrc existente (sincrónico, es rápido)."""
    if not os.path.exists(req.lrc_path):
        raise HTTPException(status_code=404, detail=f"LRC no encontrado: {req.lrc_path}")

    try:
        from postprocess import parse_lrc_file, postprocess_segments, segments_to_lrc
    except ImportError:
        from lyrics_postprocess import parse_lrc_file, postprocess_segments, segments_to_lrc

    segments = parse_lrc_file(req.lrc_path)
    if not segments:
        raise HTTPException(status_code=400, detail="No se encontraron segmentos en el LRC")

    clean = postprocess_segments(segments, req.threshold)
    output = req.output_path or req.lrc_path

    title = os.path.splitext(os.path.basename(req.lrc_path))[0]
    lrc_content = segments_to_lrc(clean, title, "Titofy — post-procesado vía API")

    with open(output, "w", encoding="utf-8") as f:
        f.write(lrc_content)

    log.info(f"Post-procesado: {req.lrc_path} → {output} ({len(clean)} segmentos)")
    return {
        "output_path": output,
        "original_segments": len(segments),
        "clean_segments": len(clean),
    }


@router.get("/status/{task_id}")
async def get_status(task_id: str):
    """Consulta el estado de una tarea."""
    task = tasks.get(task_id)
    if not task:
        raise HTTPException(status_code=404, detail="Tarea no encontrada")
    return task.to_dict()


@router.get("/tasks")
async def list_tasks():
    """Lista todas las tareas."""
    return snapshot_tasks()
