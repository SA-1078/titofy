# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
transcribe.py — Modulo Principal de Transcripcion de Audio con Whisper Local.
"""

import sys
import os
import argparse
import shutil
import typing

os.environ["TQDM_DISABLE"] = "1"
os.environ["PYTHONWARNINGS"] = "ignore"
os.environ["TOKENIZERS_PARALLELISM"] = "false"

import warnings
warnings.filterwarnings("ignore")

import logging
logging.getLogger("stable_whisper").setLevel(logging.ERROR)
logging.getLogger("whisper").setLevel(logging.ERROR)
logging.getLogger("numba").setLevel(logging.ERROR)
logging.getLogger("ctranslate2").setLevel(logging.ERROR)
logging.getLogger("torch").setLevel(logging.ERROR)

backend_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if backend_dir not in sys.path:
    sys.path.insert(0, backend_dir)

from logger import get_logger
from lyric_config import get_config
from whisper_engine.loader import setup_cuda_dlls, detect_device, load_whisper_model, is_model_downloaded, validate_audio_file, print_yellow
from whisper_engine.formatter import to_lrc_timestamp, clean_text, split_long_segment, estimate_transcription_quality
from whisper_engine.transcribe_args import build_transcribe_kwargs, transcribe_faster, INITIAL_PROMPTS
from whisper_engine.transcribe_result import extract_segments
from whisper_engine.transcribe_report import safe_print as _safe_print, print_header, print_summary

log = get_logger("whisper.transcribe")


try:
    from music_detector import classify_sections
    HAS_MUSIC_DETECTOR = True
except ImportError:
    HAS_MUSIC_DETECTOR = False

try:
    from postprocess.cleaner import postprocess_segments
    HAS_POSTPROCESS = True
except ImportError:
    HAS_POSTPROCESS = False

def transcribe_audio(
    audio_path: str,
    output_path: str | None = None,
    model_name: str = "small",
    language: str = "auto",
    word_mode: bool = False,
    verbose: bool = True,
):
    """Transcribe un archivo de audio a .lrc usando Whisper local."""
    setup_cuda_dlls()
    cfg = get_config()

    if output_path is None:
        output_path = os.path.splitext(audio_path)[0] + ".lrc"

    output_dir = os.path.dirname(output_path)
    if output_dir and not os.path.exists(output_dir):
        os.makedirs(output_dir, exist_ok=True)

    # ── Borrar LRC anterior para garantizar transcripción fresca ──────────
    # Evita que el sistema reutilice un resultado previo (cache implícito)
    if os.path.exists(output_path):
        try:
            os.remove(output_path)
            log.info(f"LRC anterior eliminado para regeneración fresca: {os.path.basename(output_path)}")
        except OSError as e:
            log.warning(f"No se pudo eliminar LRC anterior: {e}")

    basename = os.path.basename(audio_path)
    lrc_name = os.path.basename(output_path)

    term_width = shutil.get_terminal_size((100, 20)).columns
    inner_width = min(max(term_width - 6, 60), 140)

    if verbose:
        _safe_print()
        _safe_print("  ╭" + "─" * (inner_width - 2) + "╮")
        _safe_print("  │  🎵 TITOFY — TRANSCRIBIR AUDIO A LRC DE LETRAS".ljust(inner_width, ' ') + "│")
        _safe_print("  ╰" + "─" * (inner_width - 2) + "╯")
        _safe_print()

    duration = validate_audio_file(audio_path)
    lang_display = "auto (detectar)" if language == "auto" else language
    model_display = f"{model_name} (turbo SOTA)" if model_name in ["turbo", "large-v3-turbo"] else model_name

    device, device_name = detect_device()

    if verbose:
        print_header(inner_width, model_display, basename, duration, lang_display, lrc_name, device, device_name)

    log.info(f"Iniciando transcripción: {basename} [modelo={model_name}, lang={lang_display}, device={device}]")

    wcfg = cfg.get("whisper", {})
    compute_type = wcfg.get("compute_type", "auto")

    # ── Limpiar caché CUDA antes de cargar el modelo ───────────────────────
    try:
        import torch
        if torch.cuda.is_available():
            torch.cuda.empty_cache()
            torch.cuda.reset_peak_memory_stats()
            log.info("Caché CUDA limpiada antes de cargar modelo")
    except Exception:
        pass

    if verbose:
        _safe_print(f"  ⏳ Cargando modelo '{model_name}' en {(device or 'cpu').upper()}...")

    try:
        model, is_faster = load_whisper_model(model_name, device=device, compute_type=compute_type)
    except Exception as exc:
        exc_str = str(exc)
        if "CUDA out of memory" in exc_str or "out of memory" in exc_str.lower():
            log.warning(f"CUDA Out of Memory en GPU. Conmutando a CPU como fallback: {exc}")
            print_yellow("  ⚠️  VRAM agotada. Conmutando a CPU (int8)...")
            device = "cpu"
            model, is_faster = load_whisper_model(model_name, device="cpu", compute_type="int8")
        else:
            raise exc

    log.info(f"Modelo '{model_name}' cargado en {device} [{device_name}]")

    import time
    real_stdout = sys.stdout
    start_time = time.time()

    def progress_callback(seek, total):
        if total <= 0:
            return
        pct = min(100, int((seek / total) * 100))
        bar_len = 20
        filled = int((pct / 100.0) * bar_len)
        bar = "█" * filled + "░" * (bar_len - filled)

        elapsed = time.time() - start_time
        if pct > 0:
            total_est = elapsed / (pct / 100.0)
            rem_sec = max(0, int(total_est - elapsed))
        else:
            rem_sec = max(0, int(duration - seek)) if duration else 0

        rem_m = rem_sec // 60
        rem_s = rem_sec % 60
        time_str = f"{rem_m}:{rem_s:02d} restantes"

        try:
            real_stdout.write(f"\r→ Transcribiendo  {bar}  {pct}%  ·  {time_str}   ")
            real_stdout.flush()
        except (BrokenPipeError, OSError):
            pass

    transcribe_kwargs = build_transcribe_kwargs(model, is_faster, wcfg, language)

    orig_tqdm: typing.Any = None
    try:
        import tqdm as _tqdm_mod  # type: ignore
        orig_tqdm = getattr(_tqdm_mod, "tqdm", None)
        if orig_tqdm is not None:
            setattr(_tqdm_mod, "tqdm", lambda *a, **k: orig_tqdm(*a, **{**k, "disable": True}))
    except Exception:
        pass

    import io
    devnull_stream = io.StringIO()

    try:
        sys.stdout = devnull_stream  # suprimir «Detected Language: ...» de stable-whisper
        model_obj: typing.Any = model
        if is_faster:
            result = transcribe_faster(model_obj, audio_path, transcribe_kwargs)
        else:
            try:
                result = model_obj.transcribe(audio_path, progress_callback=progress_callback, **transcribe_kwargs)
            except TypeError:
                safe_kwargs = {k: v for k, v in transcribe_kwargs.items() if k != "vad"}
                result = model_obj.transcribe(audio_path, **safe_kwargs)
    except Exception as e:
        sys.stdout = real_stdout
        try:
            real_stdout.write("\n")
        except (BrokenPipeError, OSError):
            pass
        log.error(f"Fallo en la transcripción: {e}")
        raise RuntimeError(f"Error durante la transcripción: {e}")
    finally:
        sys.stdout = real_stdout
        try:
            real_stdout.write("\r" + " " * 80 + "\r")
            real_stdout.flush()
        except (BrokenPipeError, OSError):
            pass
        # Restaurar tqdm original
        try:
            import tqdm as _tqdm_mod  # type: ignore
            if orig_tqdm is not None:
                setattr(_tqdm_mod, "tqdm", orig_tqdm)
        except Exception:
            pass



    detected_lang, segments = extract_segments(result, language, progress_callback, duration)

    title = os.path.splitext(basename)[0]

    if not segments:
        log.info(f"Whisper no detectó voz en '{basename}'. Marcando pista como instrumental.")
        lrc_lines = [
            f"[ti:{title}]",
            f"[by:Titofy — Whisper {model_name} | Instrumental]",
            "[00:00.00] (instrumental)",
        ]
        with open(output_path, "w", encoding="utf-8") as f:
            f.write("\n".join(lrc_lines) + "\n")
        return {"segments": [], "text": "(instrumental)", "language": detected_lang, "is_instrumental": True}

    quality = estimate_transcription_quality(segments, duration)

    if wcfg.get("postprocess", True) and HAS_POSTPROCESS:
        threshold = wcfg.get("postprocess_threshold", 85)
        segments = postprocess_segments(segments, similarity_threshold=threshold)

    if wcfg.get("classify_music_sections", True) and HAS_MUSIC_DETECTOR:
        total_dur = float(duration or (segments[-1].get("end", 180.0) if segments else 180.0))
        segments = typing.cast(list[dict[str, typing.Any]], classify_sections(segments, total_dur))

    lrc_lines = [
        f"[ti:{title}]",
        f"[by:Titofy — Whisper {model_name} | lang:{detected_lang}]",
        "",
    ]

    if word_mode:
        for seg in segments:
            words = typing.cast(list[dict[str, typing.Any]], seg.get("words", []))
            for w in words:
                text = clean_text(w.get("word", ""), detected_lang)
                if text:
                    ts = to_lrc_timestamp(float(w["start"]))
                    lrc_lines.append(f"[{ts}]{text}")
    else:
        for seg in segments:
            text = seg["text"].strip()
            if not text:
                continue
            parts = split_long_segment(text, float(seg["start"]), float(seg["end"]))
            for (t, part_text) in parts:
                ts = to_lrc_timestamp(t)
                lrc_lines.append(f"[{ts}]{part_text}")

    lrc_content = "\n".join(lrc_lines)

    with open(output_path, "w", encoding="utf-8") as f:
        f.write(lrc_content)

    lyric_count = len([l for l in lrc_lines if l.startswith("[") and not l.startswith("[ti") and not l.startswith("[by")])
    log.info(f"LRC generado: {lrc_name} [{lyric_count} líneas]")

    if verbose:
        print_summary(inner_width, quality, lyric_count, lrc_name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(
        description="Titofy — Generador LRC con Whisper local (offline)",
        formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument("audio", help="Ruta al archivo de audio (.mp3, .wav, .m4a, .mp4, etc.)")
    parser.add_argument("--output", "-o", default=None, help="Nombre del archivo .lrc de salida")
    parser.add_argument("--model", "-m", default="small", choices=["base", "small", "turbo", "large-v3-turbo"], help="Modelo Whisper a usar")
    parser.add_argument("--language", "-l", default="auto", help="Código de idioma (es, en, pt, fr... o auto)")
    parser.add_argument("--words", action="store_true", help="Generar timestamps por PALABRA")
    parser.add_argument("--force", action="store_true", help="Forzar regeneración aunque el LRC ya exista (borra caché)")

    args = parser.parse_args()
    transcribe_audio(args.audio, args.output, args.model, args.language, args.words)
