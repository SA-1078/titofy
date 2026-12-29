# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""Agrupa palabras con tiempos en subtítulos legibles (máx. 2 líneas de 42 caracteres)."""

from dataclasses import dataclass

MAX_LINE = 42
MAX_CHARS = MAX_LINE * 2
MAX_SECONDS = 6.5
MIN_SECONDS = 1.0
PAUSE_SECONDS = 0.7
SENTENCE_END = (".", "?", "!", "…")


@dataclass
class Cue:
    start: float
    end: float
    text: str


def wrap(text: str, width: int = MAX_LINE) -> str:
    """Una línea si cabe; si no, dos líneas lo más equilibradas posible."""
    if len(text) <= width:
        return text
    words = text.split()
    best = None
    for i in range(1, len(words)):
        a, b = " ".join(words[:i]), " ".join(words[i:])
        score = (max(len(a), len(b)) > width, abs(len(a) - len(b)))
        if best is None or score < best[0]:
            best = (score, f"{a}\n{b}")
    return best[1] if best else text


def build_cues(words: list[tuple[float, float, str]]) -> list[Cue]:
    """`words` = (inicio, fin, palabra) en orden. Corta por pausa, longitud, duración y frase."""
    cues: list[Cue] = []
    group: list[tuple[float, float, str]] = []

    def flush() -> None:
        if group:
            text = " ".join(w[2] for w in group)
            cues.append(Cue(group[0][0], group[-1][1], wrap(text)))
            group.clear()

    for start, end, raw in words:
        word = raw.strip()
        if not word:
            continue
        if group:
            length = len(" ".join(w[2] for w in group))
            if (start - group[-1][1] > PAUSE_SECONDS
                    or length + 1 + len(word) > MAX_CHARS
                    or end - group[0][0] > MAX_SECONDS
                    or (group[-1][2].endswith(SENTENCE_END) and length >= MAX_LINE // 2)):
                flush()
        group.append((start, end, word))
    flush()

    # Tiempo mínimo en pantalla sin pisar el siguiente
    for i, cue in enumerate(cues):
        limit = cues[i + 1].start if i + 1 < len(cues) else cue.start + MAX_SECONDS
        cue.end = max(cue.end, min(cue.start + MIN_SECONDS, limit))
    return cues
