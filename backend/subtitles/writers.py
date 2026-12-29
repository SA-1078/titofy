# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Escritura de `.srt` (atómica: nunca deja un archivo a medias)."""

import os

from .cues import Cue


def timestamp(seconds: float) -> str:
    ms = max(0, round(seconds * 1000))
    h, ms = divmod(ms, 3_600_000)
    m, ms = divmod(ms, 60_000)
    s, ms = divmod(ms, 1000)
    return f"{h:02d}:{m:02d}:{s:02d},{ms:03d}"


def to_srt(cues: list[Cue]) -> str:
    return "".join(
        f"{i}\n{timestamp(c.start)} --> {timestamp(c.end)}\n{c.text}\n\n"
        for i, c in enumerate(cues, 1)
    )


def srt_path(video: str) -> str:
    """`video.srt`; si ya existe (quizá hecho a mano) no se pisa."""
    stem = os.path.splitext(video)[0]
    path, n = f"{stem}.srt", 2
    while os.path.exists(path):
        path, n = f"{stem}.titofy-{n}.srt", n + 1
    return path


def write_srt(path: str, cues: list[Cue]) -> None:
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(to_srt(cues))
    os.replace(tmp, path)
