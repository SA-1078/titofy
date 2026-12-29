# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""server/routes_subtitles.py — Subtítulos de video: iniciar y cancelar (estado en /status)."""

import os
import threading

from fastapi import APIRouter, HTTPException
from pydantic import BaseModel

from logger import get_logger
from server.schemas import TaskState
from server.tasks import ai_job_lock, get_model, register_task, tasks
from subtitles import jobs

log = get_logger("api")
router = APIRouter()


class SubtitlesRequest(BaseModel):
    video_path: str
    model: str = "small"
    language: str = "auto"
    output: str = "srt"          # "srt" | "pista" | "quemar"
    voice_filter: bool = False
    srt_path: str | None = None  # montar un .srt ya revisado, sin transcribir


def _transcribe(video, model_name, language, words, on_progress, voice_filter):
    from subtitles.engine import transcribe_words
    return transcribe_words(video, model_name, language, words, on_progress,
                            voice_filter=voice_filter, model=get_model(model_name))


def _worker(task: TaskState, req: SubtitlesRequest) -> None:
    with ai_job_lock:
        jobs.run_job(task, req.video_path, req.model,
                     None if req.language == "auto" else req.language,
                     req.voice_filter, req.output, _transcribe, req.srt_path)
    log.info(f"[{task.task_id}] subtítulos: {task.status} {task.error or ''}")


@router.post("/subtitles")
def start_subtitles(req: SubtitlesRequest):
    if not os.path.isfile(req.video_path):
        raise HTTPException(status_code=404, detail=f"Video no encontrado: {req.video_path}")
    if req.output not in ("srt", "pista", "quemar"):
        raise HTTPException(status_code=400, detail=f"Salida no válida: {req.output}")
    if req.srt_path and (not req.srt_path.lower().endswith(".srt")
                         or not os.path.isfile(req.srt_path) or req.output == "srt"):
        raise HTTPException(status_code=400, detail="Para montar hace falta un .srt y un tipo de video")
    task = TaskState("subtitles", req.video_path)
    jobs.register(task.task_id)
    register_task(task)
    threading.Thread(target=_worker, args=(task, req), daemon=True).start()
    return {"task_id": task.task_id, "status": "queued"}


@router.post("/subtitles/{task_id}/cancel")
def cancel_subtitles(task_id: str):
    if task_id not in tasks or not jobs.request_cancel(task_id):
        raise HTTPException(status_code=404, detail="Tarea no encontrada o ya terminada")
    return {"status": "cancelling"}
