#!/usr/bin/env python3
# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
Subtitula un video: genera `video.srt` y, si se pide, lo une al video.

    subtitular.py video.mp4                 # solo el .srt
    subtitular.py video.mp4 --pista         # + copia con subtítulos activables (segundos)
    subtitular.py video.mp4 --quemar        # + copia con subtítulos fijos en la imagen
"""

import argparse
import os
import sys
import time

from subtitles.cues import build_cues
from subtitles.writers import srt_path, write_srt


def show_progress(started: float):
    def update(done: float, total: float) -> None:
        pct = min(100.0, done / total * 100) if total else 0
        elapsed = time.time() - started
        left = elapsed * (100 - pct) / pct if pct else 0
        print(f"\r  {pct:5.1f}%  ·  quedan ~{int(left // 60)} min {int(left % 60):02d} s   ",
              end="", flush=True)
    return update


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Subtitula un video con la IA local de Titofy.")
    ap.add_argument("video")
    ap.add_argument("--modelo", default="small", choices=["base", "small", "turbo"])
    ap.add_argument("--idioma", default="auto", help="es, en, pt... (por defecto lo detecta)")
    ap.add_argument("--con-filtro", action="store_true",
                    help="filtro de voz: menos frases inventadas, pero pierde diálogo sobre música")
    how = ap.add_mutually_exclusive_group()
    how.add_argument("--pista", action="store_true", help="subtítulos activables, sin recodificar")
    how.add_argument("--quemar", action="store_true", help="subtítulos fijos sobre la imagen")
    args = ap.parse_args(argv)

    if not os.path.isfile(args.video):
        print(f"No existe el archivo: {args.video}", file=sys.stderr)
        return 2

    from subtitles.engine import transcribe_words  # carga pesada solo cuando hace falta

    out, words = srt_path(args.video), []
    language = None if args.idioma == "auto" else args.idioma
    print(f"Transcribiendo con '{args.modelo}'... (Ctrl+C guarda lo que lleve)")
    try:
        detected = transcribe_words(args.video, args.modelo, language, words,
                                    show_progress(time.time()),
                                    voice_filter=args.con_filtro)
    except KeyboardInterrupt:
        partial = os.path.splitext(out)[0] + ".parcial.srt"
        write_srt(partial, build_cues(words))
        print(f"\nInterrumpido. Guardado lo hecho en: {partial}")
        return 130

    cues = build_cues(words)
    if not cues:
        print("\nNo se detectó voz en el video.", file=sys.stderr)
        return 1
    write_srt(out, cues)
    print(f"\n{len(cues)} subtítulos (idioma: {detected}) → {out}")

    if args.pista or args.quemar:
        from subtitles.video import attach
        print("Generando el video...")
        print(f"\nVideo listo → {attach(args.video, out, burn=args.quemar)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
