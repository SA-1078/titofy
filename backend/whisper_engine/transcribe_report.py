# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
transcribe_report.py — Cajas de consola (cabecera y resumen) de la transcripción.
"""


def safe_print(*args, **kwargs) -> None:
    try:
        print(*args, **kwargs)
    except (BrokenPipeError, OSError):
        pass


def print_header(inner_width, model_display, basename, duration, lang_display, lrc_name, device, device_name) -> None:
    sep = "  │  " + "─" * (inner_width - 7) + "  │"
    safe_print("  ╭" + "─" * (inner_width - 2) + "╮")
    def _row(key, val):
        line = f"  │  {key:<12}: {val}"
        safe_print(line.ljust(inner_width + 2) + "│")
    _row("Modelo", model_display)
    _row("Archivo", basename)
    if duration:
        dur_m = int(duration // 60)
        dur_s = int(duration % 60)
        _row("Duración", f"{dur_m}:{dur_s:02d}")
    _row("Idioma", lang_display)
    _row("Salida", f"lrc/{lrc_name}")
    if device == "cuda":
        _row("GPU", device_name)
        _row("Precisión", "FP16 · aceleración GPU")
    else:
        _row("Hardware", "CPU (int8) — sin GPU CUDA")
    safe_print("  ╰" + "─" * (inner_width - 2) + "╯")
    safe_print()

def print_summary(inner_width, quality, lyric_count, lrc_name) -> None:
    score_val = quality['overall_score']
    if score_val >= 80:
        score_str = f"\033[32m{score_val}%\033[0m"
    elif score_val >= 60:
        score_str = f"\033[33m{score_val}%\033[0m"
    else:
        score_str = f"\033[31m{score_val}%\033[0m"


    safe_print()
    def _res(key, val):
        line = f"  │  {key:<24}: {val}"
        safe_print(line.ljust(inner_width + 2) + "│")
    safe_print("  ╭" + "─" * (inner_width - 2) + "╮")
    safe_print("  │  Resultado".ljust(inner_width + 2) + "│")
    safe_print("  │  " + "─" * (inner_width - 7) + "  │")
    _res("Líneas sincronizadas", str(lyric_count))
    _res("Nivel de confianza", score_str)
    if quality['low_confidence_segments'] > 0:
        _res("Segmentos baja confianza", f"{quality['low_confidence_segments']} ({quality['low_confidence_pct']}%)")
    safe_print("  │".ljust(inner_width + 2) + "│")
    _res("Guardado en", f"lrc/{lrc_name}")
    safe_print("  ╰" + "─" * (inner_width - 2) + "╯")
    safe_print()
