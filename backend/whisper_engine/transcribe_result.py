# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
transcribe_result.py — Normaliza el resultado de Whisper (stable-ts / faster-whisper) a segmentos.
"""

import typing


def extract_segments(result, language: str, progress_callback=None, duration=None):
    """Devuelve `(idioma_detectado, segmentos)` a partir del resultado crudo del motor."""
    detected_lang: str = language
    segments: list[dict[str, typing.Any]] = []
    if hasattr(result, "to_dict"):
        result_dict = typing.cast(dict[str, typing.Any], result.to_dict())
        detected_lang = str(result_dict.get("language", language))
        segments = typing.cast(list[dict[str, typing.Any]], result_dict.get("segments", []))
    elif isinstance(result, tuple) and len(result) == 2:
        # faster-whisper WhisperModel: (segments_generator, info)
        segments_gen, info = result
        detected_lang = str(getattr(info, "language", language))
        for s in segments_gen:
            if progress_callback and duration and duration > 0:
                try:
                    progress_callback(getattr(s, "end", 0.0), duration)
                except Exception:
                    pass
            words = []
            if hasattr(s, "words") and s.words:
                for w in s.words:
                    words.append({
                        "word": getattr(w, "word", ""),
                        "start": getattr(w, "start", 0.0),
                        "end": getattr(w, "end", 0.0),
                        "probability": getattr(w, "probability", 1.0),
                    })
            segments.append({
                "id": getattr(s, "id", len(segments)),
                "start": getattr(s, "start", 0.0),
                "end": getattr(s, "end", 0.0),
                "text": getattr(s, "text", ""),
                "words": words,
            })
    else:
        try:
            result_dict = typing.cast(dict[str, typing.Any], dict(result))
            detected_lang = str(result_dict.get("language", language))
            segments = typing.cast(list[dict[str, typing.Any]], result_dict.get("segments", []))
        except Exception:
            pass
    return detected_lang, segments
