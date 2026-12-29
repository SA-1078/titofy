# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Transcripción de voz hablada con faster-whisper: filtro de voz y tiempos por palabra."""

import re
from typing import Callable

from whisper_engine.loader import detect_device, load_whisper_model

# Frases que Whisper inventa sobre música o silencios (créditos y coletillas de YouTube)
_FAKE = re.compile(
    r"amara\.org|subt[ií]tulos (realizados )?por la comunidad|suscr[ií]bete al canal"
    r"|^\W*suscr[ií]bete\W*$|^\W*gracias por ver(nos)?( el v[ií]deo)?\W*$|^\W*m[uú]sica\W*$",
    re.IGNORECASE,
)


def is_fake(text: str) -> bool:
    return bool(_FAKE.search(text.strip()))

def transcribe_words(path: str, model_name: str, language: str | None,
                     words: list, on_progress: Callable[[float, float], None],
                     voice_filter: bool = True, model=None) -> str:
    """Añade a `words` las tuplas (inicio, fin, palabra) según avanza; devuelve el idioma.

    Se rellena la lista del llamador para conservar lo hecho si se interrumpe.
    """
    if model is None:
        device, _ = detect_device()
        model, _ = load_whisper_model(model_name, device=device, compute_type="auto")
    if not hasattr(model, "feature_extractor"):  # solo faster-whisper
        raise RuntimeError("Se necesita faster-whisper (backend/instalar_ia.sh).")
    segments, info = model.transcribe(
        path,
        language=language,
        vad_filter=voice_filter,
        word_timestamps=True,
        condition_on_previous_text=False,
        compression_ratio_threshold=2.4,
        beam_size=5,
        # Sin filtro de voz, descarta lo "oído" en silencios largos (alucinaciones)
        hallucination_silence_threshold=None if voice_filter else 2.0,
    )
    for seg in segments:
        if not is_fake(seg.text):
            words.extend((w.start, w.end, w.word) for w in (seg.words or []))
        on_progress(seg.end, info.duration)
    return info.language
