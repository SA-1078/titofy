# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
transcribe_args.py — Parámetros de `transcribe()` y ejecución tolerante a versiones de faster-whisper.
"""

import typing

from logger import get_logger

log = get_logger("whisper.transcribe.args")

INITIAL_PROMPTS = {
    "es": "Letra de canción en español. Transcripción precisa de la voz cantada.",
    "en": "Song lyrics in English. Precise transcription of singing voice.",
    "pt": "Letra de música em português. Transcrição precisa da voz cantada.",
    "fr": "Paroles de chanson en français. Transcription précise de la voix chantée.",
    "it": "Testo della canzone in italiano. Trascrizione precisa della voce cantata.",
    "de": "Songtext auf Deutsch. Präzise Transkription der Gesangsstimme.",
}


def _normalize_faster_whisper_kwargs(kwargs: dict[str, typing.Any]) -> dict[str, typing.Any]:
    """Converts legacy options before calling faster-whisper."""
    normalized = dict(kwargs)
    vad = normalized.pop("vad", None)
    if vad is not None:
        normalized.setdefault("vad_filter", bool(vad))
    normalized.pop("verbose", None)
    return normalized


def build_transcribe_kwargs(model, is_faster: bool, wcfg: dict, language: str) -> dict:
    """Parámetros de decodificación según el motor (faster-whisper / stable-whisper)."""
    default_lang = wcfg.get("default_language", "es")
    selected_lang = default_lang if language == "auto" else language
    lang_param = None if selected_lang == "auto" else selected_lang

    initial_prompt = wcfg.get("initial_prompt", None)

    transcribe_kwargs = {
        "language": lang_param,
        "initial_prompt": initial_prompt,
    }

    if is_faster:
        # Construir kwargs candidatos para faster-whisper
        _candidate_kwargs = {
            "beam_size": wcfg.get("beam_size", 5),
            "patience": wcfg.get("patience", 1.0),
            "no_speech_threshold": wcfg.get("no_speech_threshold", 0.6),
            # True: el modelo recuerda lo que transcribió antes → respeta repeticiones legítimas
            "condition_on_previous_text": wcfg.get("condition_on_previous_text", True),
            # Umbral de compresión más alto: canciones con estribillos repetidos tienen
            # ratio alto de compresión, no deben ser descartadas como alucinaciones
            "compression_ratio_threshold": wcfg.get("compression_ratio_threshold", 3.0),
            # Penalización de repetición baja → permite repetir frases reales de la canción
            "repetition_penalty": wcfg.get("repetition_penalty", 1.0),
            # faster-whisper usa vad_filter booleano, no vad
            "vad_filter": bool(wcfg.get("vad", False)),
        }
        # Filtrar sólo los parámetros que esta versión de faster-whisper realmente acepta
        import inspect as _inspect
        try:
            _fw_sig = _inspect.signature(model.transcribe)
            _fw_params = set(_fw_sig.parameters.keys())
            # Siempre se pasa **kwargs si la firma lo acepta; de lo contrario filtrar
            if "kwargs" not in _fw_params and "**kwargs" not in str(_fw_sig):
                _candidate_kwargs = {k: v for k, v in _candidate_kwargs.items() if k in _fw_params}
        except Exception:
            # No se pudo inspeccionar la firma — usar sólo parámetros seguros conocidos
            _candidate_kwargs = {
                k: v for k, v in _candidate_kwargs.items()
                if k not in ("vad", "vad_filter", "repetition_penalty")
            }
        transcribe_kwargs.update(_candidate_kwargs)
    else:
        transcribe_kwargs["verbose"] = False
        # Solo stable-whisper acepta vad booleano; faster-whisper y openai-whisper lanzan TypeError
        if hasattr(model, "align") and bool(wcfg.get("vad", False)):
            transcribe_kwargs["vad"] = True
    return transcribe_kwargs


# Parámetros mínimos siempre seguros para cualquier versión de faster-whisper
_SAFE_FALLBACK_KEYS = {"language", "initial_prompt", "beam_size", "no_speech_threshold",
                       "condition_on_previous_text"}

def transcribe_faster(m, audio, kwargs):
    """Llama a transcribe y consume el generador de segmentos de forma eagera,
    capturando TypeError que faster-whisper lanza durante la iteración."""
    def _try_call(kw):
        raw = m.transcribe(audio, **_normalize_faster_whisper_kwargs(kw))
        # faster-whisper devuelve (generator, info) — consumir AHORA para capturar errores
        if isinstance(raw, tuple) and len(raw) == 2:
            segs_gen, info = raw
            segs_list = list(segs_gen)  # ← aquí puede lanzar TypeError por kwargs inválidos
            return (iter(segs_list), info)
        return raw
    try:
        return _try_call(kwargs)
    except TypeError as te:
        err = str(te)
        if "unexpected keyword argument" in err:
            log.warning(f"Kwarg inválido en transcribe() ({te}). Reintentando con parámetros seguros...")
            safe_kw = {k: v for k, v in kwargs.items() if k in _SAFE_FALLBACK_KEYS}
            return _try_call(safe_kw)
        raise
