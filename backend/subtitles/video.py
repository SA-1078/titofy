# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Une el `.srt` al video con ffmpeg: pista activable (sin recodificar) o quemado en la imagen."""

import os
import shutil
import subprocess
import tempfile
from typing import Callable


def soft_command(video: str, srt: str, out: str) -> list[str]:
    codec = "mov_text" if out.lower().endswith((".mp4", ".mov")) else "srt"
    return ["ffmpeg", "-v", "error", "-stats", "-n", "-i", video, "-i", srt,
            "-map", "0:v", "-map", "0:a?", "-map", "1", "-c", "copy", "-c:s", codec, out]


def burn_command(video: str, out: str, encoder: str) -> list[str]:
    """El `.srt` se llama `s.srt` en el directorio actual: así no hay que escapar rutas."""
    quality = ["-cq", "23"] if encoder == "h264_nvenc" else ["-crf", "21"]
    return ["ffmpeg", "-v", "error", "-stats", "-n", "-i", video, "-vf", "subtitles=s.srt",
            "-c:v", encoder, *quality, "-pix_fmt", "yuv420p", "-c:a", "copy", out]


def output_path(video: str, tag: str) -> str:
    stem, ext = os.path.splitext(video)
    ext = ext if ext.lower() in (".mp4", ".mov", ".mkv") else ".mkv"
    path, n = f"{stem}.{tag}{ext}", 2
    while os.path.exists(path):
        path, n = f"{stem}.{tag}-{n}{ext}", n + 1
    return path


def _nvenc_works() -> bool:
    probe = ["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=s=640x360:d=0.2",
             "-c:v", "h264_nvenc", "-f", "null", "-"]
    return subprocess.run(probe, capture_output=True).returncode == 0


class Cancelled(Exception):
    """El usuario canceló el trabajo."""


def run_ffmpeg(cmd: list[str], out: str, cwd: str | None = None,
               on_time: Callable[[float], None] | None = None) -> None:
    """Sin `on_time` muestra las estadísticas en la terminal. Con él, informa los segundos
    procesados; si el aviso lanza `Cancelled`, detiene ffmpeg y borra la salida a medias."""
    if on_time is None:
        subprocess.run(cmd, cwd=cwd, check=True)
        return
    cmd = [a for a in cmd if a != "-stats"]
    cmd[1:1] = ["-progress", "pipe:1"]
    proc = subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.PIPE, text=True)
    try:
        for line in proc.stdout:
            key, _, value = line.strip().partition("=")
            if key == "out_time_us" and value.isdigit():
                on_time(int(value) / 1_000_000)
        if proc.wait() != 0:
            raise RuntimeError(f"ffmpeg falló (código {proc.returncode})")
    except BaseException:
        proc.kill()
        proc.wait()
        if os.path.exists(out):
            os.remove(out)
        raise


def media_duration(path: str) -> float:
    """Segundos según ffprobe; 0 si no se puede saber (solo afecta a la barra de progreso)."""
    probe = ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path]
    try:
        return float(subprocess.run(probe, capture_output=True, text=True).stdout.strip())
    except (OSError, ValueError):
        return 0.0


def attach(video: str, srt: str, burn: bool,
           on_time: Callable[[float], None] | None = None) -> str:
    if not shutil.which("ffmpeg"):
        raise RuntimeError("Falta ffmpeg (sudo apt install ffmpeg).")
    video, srt = os.path.abspath(video), os.path.abspath(srt)
    out = output_path(video, "subtitulado")
    if not burn:
        run_ffmpeg(soft_command(video, srt, out), out, on_time=on_time)
        return out
    with tempfile.TemporaryDirectory() as tmp:
        shutil.copyfile(srt, os.path.join(tmp, "s.srt"))
        encoder = "h264_nvenc" if _nvenc_works() else "libx264"
        run_ffmpeg(burn_command(video, out, encoder), out, cwd=tmp, on_time=on_time)
    return out
