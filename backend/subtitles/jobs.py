# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Trabajo de subtitulado en segundo plano: progreso real, cancelación y guardado parcial."""

import os
import threading
from datetime import datetime

from .cues import build_cues
from .video import Cancelled, attach, media_duration
from .writers import srt_path, write_srt

_cancel_events: dict[str, threading.Event] = {}


def request_cancel(task_id: str) -> bool:
    event = _cancel_events.get(task_id)
    if event:
        event.set()
    return event is not None


def register(task_id: str) -> None:
    _cancel_events[task_id] = threading.Event()


def run_job(task, video: str, model_name: str, language: str | None, voice_filter: bool,
            output: str, transcribe,
            existing_srt: str | None = None) -> None:
    """`output`: "srt", "pista" o "quemar". Progreso: 0-100 (transcripción y luego video)."""
    cancel = _cancel_events[task.task_id]
    words: list = []
    share = 100 if output == "srt" else (95 if output == "pista" else 60)
    if existing_srt:
        share = 0
    total = [0.0]

    def check() -> None:
        if cancel.is_set():
            raise Cancelled()

    def on_transcribed(done: float, duration: float) -> None:
        check()
        total[0] = duration
        task.progress = int(min(1.0, done / duration) * share) if duration else 0

    def on_video(done: float) -> None:
        check()
        if total[0]:
            task.progress = share + int(min(1.0, done / total[0]) * (99 - share))

    srt = None
    try:
        check()
        task.status = "running"
        if existing_srt:  # .srt ya revisado: solo se monta en el video
            srt, result = existing_srt, {"srt_path": existing_srt}
            total[0] = media_duration(video)
        else:
            task.result = {"stage": "Transcribiendo"}
            language = transcribe(video, model_name, language, words, on_transcribed, voice_filter)
            cues = build_cues(words)
            if not cues:
                raise RuntimeError("No se detectó voz. Prueba sin el filtro de voz.")
            srt = srt_path(video)
            write_srt(srt, cues)
            result = {"srt_path": srt, "cues": len(cues), "language": language}
        if output != "srt":
            task.result = {**result, "stage": "Generando el video"}
            result["video_path"] = attach(video, srt, burn=output == "quemar", on_time=on_video)
        task.result = result
        task.progress = 100
        task.status = "done"
    except Cancelled:
        saved = srt
        if saved is None and words:
            saved = os.path.splitext(video)[0] + ".parcial.srt"
            write_srt(saved, build_cues(words))
        task.result = {"srt_path": saved}
        task.error = "Cancelado"
        task.status = "error"
    except Exception as e:
        task.error = str(e)
        task.status = "error"
    finally:
        task.completed_at = datetime.now().isoformat()
        _cancel_events.pop(task.task_id, None)
