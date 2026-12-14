# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
align.py — Forced Alignment: sincroniza una letra existente con el audio.
"""

import sys
import os
import shutil
import argparse
import typing

backend_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if backend_dir not in sys.path:
    sys.path.insert(0, backend_dir)

from logger import get_logger
from lyric_config import get_config
from whisper_engine.loader import setup_cuda_dlls, detect_device, load_whisper_model, is_model_downloaded, validate_audio_file, print_yellow
from whisper_engine.formatter import to_lrc_timestamp
from whisper_engine.align_mapping import _clean_token, _get_w_val, map_words_to_original_lines  # noqa: F401  (reexport)

import re

log = get_logger("whisper.align")


def _safe_print(*args: typing.Any, **kwargs: typing.Any) -> None:
    try:
        print(*args, **kwargs)
    except (BrokenPipeError, OSError):
        pass


def _align_with_model(model_instance: typing.Any, audio: str, text: str, lang: str) -> typing.Any:
    """Invoca el método align de stable_whisper de forma segura y tipada para linters estáticos."""
    align_func: typing.Callable[..., typing.Any] = getattr(model_instance, "align")
    return align_func(audio, text, language=lang)


def align_lyrics(
    audio_path: str,
    lyrics_text: str,
    output_path: str,
    model_name: str = "base",
    language: str = "es",
):
    """
    Toma un audio + letra existente y genera un .lrc perfectamente sincronizado.
    """
    if not os.path.exists(audio_path):
        raise FileNotFoundError(f"Audio no encontrado: {audio_path}")
    if not lyrics_text or not lyrics_text.strip():
        raise ValueError("Texto de letra vacío para alineación")

    output_path = os.path.abspath(output_path)
    os.makedirs(os.path.dirname(output_path), exist_ok=True)

    setup_cuda_dlls()
    cfg = get_config()

    basename = os.path.basename(audio_path)
    lrc_name = os.path.basename(output_path)

    term_width = shutil.get_terminal_size((100, 20)).columns
    inner_width = min(max(term_width - 6, 60), 140)

    _safe_print()
    _safe_print("  ╭" + "─" * (inner_width - 2) + "╮")
    _safe_print("  │  🎯 FORCED ALIGNMENT — SINCRONIZACIÓN CON LETRA EXISTENTE".ljust(inner_width, ' ') + "│")
    _safe_print("  ╰" + "─" * (inner_width - 2) + "╯")
    _safe_print()
    _safe_print(f"  💿 Archivo  : {basename}")

    duration = validate_audio_file(audio_path)
    size_mb = os.path.getsize(audio_path) / (1024 * 1024)
    line_count = len([l for l in lyrics_text.strip().split("\n") if l.strip()])

    _safe_print(f"  📦 Tamaño   : {size_mb:.2f} MB")
    if duration:
        _safe_print(f"  ⏱️ Duración : {duration:.2f} s")
    _safe_print(f"  🤖 Modelo   : {model_name} (alineación)")
    _safe_print(f"  🌐 Idioma   : {language}")
    _safe_print(f"  📝 Líneas   : {line_count} líneas de letra")
    _safe_print(f"  📂 Salida   : {lrc_name}")
    _safe_print("  " + "─" * inner_width)
    _safe_print()

    device, device_name = detect_device()
    if device == "cuda":
        _safe_print(f"  🚀 GPU       : {device_name}")
    else:
        try:
            print_yellow("  ⚠️  GPU CUDA no detectada; usando CPU como fallback seguro.")
        except Exception:
            pass

    wcfg = cfg.get("whisper", {})
    compute_type = wcfg.get("compute_type", "auto")

    from whisper_engine.loader import get_best_available_model
    effective_model = get_best_available_model(model_name)
    if effective_model != model_name:
        log.info(f"Modelo de alineación '{model_name}' sustituido por '{effective_model}' (disponible en disco).")
        model_name = effective_model

    log.info(f"Cargando modelo '{model_name}' en {device} para alineación...")
    try:
        model, _ = load_whisper_model(model_name, device=device, compute_type=compute_type)
    except Exception as exc:
        log.error(f"Error al cargar modelo de alineación: {exc}")
        raise RuntimeError(f"Error al cargar modelo de alineación Whisper ({model_name}): {exc}")

    log.info("Analizando acústica del audio con Whisper para capturar inicio real del canto...")
    _safe_print("  🎙️ Escuchando audio y detectando inicio real de la voz...")

    transcribe_lang = None if (not language or language == "auto") else language
    result: typing.Any = None
    try:
        # 1. Transcripción acústica real con timestamps por palabra
        result = model.transcribe(audio_path, language=transcribe_lang, word_timestamps=True)
    except (TypeError, Exception):
        try:
            result = model.transcribe(audio_path, language=transcribe_lang)
        except Exception as e_trans:
            log.warning(f"Transcripción directa con {device} falló ({e_trans}). Intentando alineación forzada clásica...")
            try:
                result = _align_with_model(model, audio_path, lyrics_text, language)
            except Exception as e:
                if device == "cuda":
                    log.warning(f"Fallo en alineación GPU ({e}). Reintentando con CPU...")
                    try:
                        model_cpu, _ = load_whisper_model(model_name, device="cpu", compute_type="int8")
                        result = _align_with_model(model_cpu, audio_path, lyrics_text, language)
                    except Exception as e_cpu:
                        log.error(f"Fallo definitivo en CPU: {e_cpu}")
                        raise RuntimeError(f"Fallo en alineación con audio: {e_cpu}")
                else:
                    log.error(f"Fallo en alineación: {e}")
                    raise RuntimeError(f"Fallo en alineación con audio: {e}")

    segments: list[dict[str, typing.Any]] = []
    if hasattr(result, "to_dict"):
        raw_segs = result.to_dict().get("segments", [])
        if isinstance(raw_segs, list):
            for s in raw_segs:
                if isinstance(s, dict):
                    segments.append(s)
    elif isinstance(result, tuple) and len(result) == 2:
        segments_gen, _ = result
        if hasattr(segments_gen, "__iter__"):
            try:
                for s in segments_gen:
                    words: list[dict[str, typing.Any]] = []
                    s_words = getattr(s, "words", None)
                    if s_words is not None and hasattr(s_words, "__iter__"):
                        for w in s_words:
                            words.append({
                                "word": str(getattr(w, "word", "") or ""),
                                "start": float(getattr(w, "start", 0.0) or 0.0),
                                "end": float(getattr(w, "end", 0.0) or 0.0),
                            })
                    segments.append({
                        "start": float(getattr(s, "start", 0.0) or 0.0),
                        "end": float(getattr(s, "end", 0.0) or 0.0),
                        "text": str(getattr(s, "text", "") or ""),
                        "words": words,
                    })
            except TypeError:
                pass
    elif isinstance(result, dict):
        raw_segs = result.get("segments", [])
        if isinstance(raw_segs, list):
            for s in raw_segs:
                if isinstance(s, dict):
                    segments.append(s)

    # Extraer todas las palabras reconocidas con timestamps reales
    all_words: list[dict[str, typing.Any]] = []
    for seg in segments:
        if not isinstance(seg, dict):
            continue
        seg_words = seg.get("words", [])
        if isinstance(seg_words, list) and seg_words:
            for w in seg_words:
                if isinstance(w, dict):
                    all_words.append(w)
        else:
            seg_text = str(seg.get("text", "") or "").strip()
            s_start = float(seg.get("start", 0.0) or 0.0)
            s_end = float(seg.get("end", s_start + 2.0) or (s_start + 2.0))
            tokens = seg_text.split()
            if tokens:
                step = (s_end - s_start) / max(len(tokens), 1)
                for idx, t in enumerate(tokens):
                    all_words.append({
                        "word": t,
                        "start": s_start + (step * idx),
                        "end": s_start + (step * (idx + 1)),
                        "probability": 0.9,
                    })

    title = os.path.splitext(os.path.basename(audio_path))[0]
    lrc_lines = [
        f"[ti:{title}]",
        f"[by:Titofy — Forced Alignment ({model_name}) | lang:{language}]",
        "",
    ]

    orig_lines = [l.strip() for l in lyrics_text.splitlines() if l.strip()]

    if all_words and orig_lines:
        # Mapear respetando 100% las estrofas y versos de la letra original
        mapped_verses = map_words_to_original_lines(orig_lines, all_words)
        lrc_lines.extend(mapped_verses)
    else:
        # Fallback a segmentos directos si no hay palabras
        for seg in segments:
            if not isinstance(seg, dict):
                continue
            text = str(seg.get("text", "") or "").strip()
            if not text:
                continue
            seg_start = float(seg.get("start", 0.0) or 0.0)
            ts = to_lrc_timestamp(seg_start)
            lrc_lines.append(f"[{ts}]{text}")

    lrc_content = "\n".join(lrc_lines)

    with open(output_path, "w", encoding="utf-8") as f:
        f.write(lrc_content)

    lyric_count = len([l for l in lrc_lines if l.startswith("[") and not l.startswith("[ti") and not l.startswith("[by")])
    log.info(f"Alineación completada: {lyric_count} líneas sincronizadas → {lrc_name}")

    _safe_print()
    _safe_print("  ╭" + "─" * (inner_width - 2) + "╮")
    _safe_print("  │  🎉 ALINEACIÓN COMPLETADA SATISFACTORIAMENTE".ljust(inner_width, ' ') + "│")
    _safe_print("  ╰" + "─" * (inner_width - 2) + "╯")
    _safe_print(f"   📂 Archivo : {lrc_name}")
    _safe_print(f"   🎼 Líneas  : {lyric_count} líneas sincronizadas (estructura original respetada)")
    _safe_print(f"   ⚡ Método  : Forced Alignment con mapeo de estrofas\n")



if __name__ == "__main__":
    parser = argparse.ArgumentParser(
        description="Titofy — Forced Alignment: sincronizar letra existente con audio",
        formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("audio", help="Ruta al archivo de audio (.mp3, .wav, .m4a, etc.)")
    parser.add_argument("--lyrics", "-t", required=True, help="Ruta al archivo de texto con la letra (.txt)")
    parser.add_argument("--output", "-o", default=None, help="Nombre del archivo .lrc de salida")
    parser.add_argument("--model", "-m", default="base", help="Modelo Whisper a usar (default: base)")
    parser.add_argument("--language", "-l", default="es", help="Código de idioma (default: es)")

    args = parser.parse_args()
    output = args.output or (os.path.splitext(args.audio)[0] + ".lrc")

    with open(args.lyrics, "r", encoding="utf-8") as f:
        lyrics_text = f.read()

    align_lyrics(args.audio, lyrics_text, output, model_name=args.model, language=args.language)
