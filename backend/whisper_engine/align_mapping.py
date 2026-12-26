# Titofy — Copyright (C) 2026 Titofy
# Licensed under GNU General Public License v3.0 or later.

"""
align_mapping.py — Asignación de marcas de tiempo acústicas a los versos originales.
"""

import re
import typing

from whisper_engine.formatter import to_lrc_timestamp


def _clean_token(token: str) -> str:
    """Normaliza una palabra para matching ignorando signos de puntuación y mayúsculas."""
    return re.sub(r"[^\w]", "", token.lower())


def _get_w_val(w: typing.Any, key: str, default: typing.Any = None) -> typing.Any:
    """Extrae valores de forma segura ya sea un dict o un objeto WordTiming de stable_whisper."""
    if isinstance(w, dict):
        return w.get(key, default)
    return getattr(w, key, default)


def map_words_to_original_lines(original_lines: list[str], words: list[typing.Any]) -> list[str]:
    """
    Asigna a cada línea original de la letra su marca de tiempo exacta basándose
    en los timestamps de las palabras reconocidas acústicamente por Whisper.
    Preserva intacta la estructura de estrofas y versos del texto original,
    manejando limpiamente intros instrumentales y diálogos de videos musicales.
    """
    mapped_lrc: list[str] = []
    total_words = len(words)
    if not words or not original_lines:
        return mapped_lrc

    # 1. Recolectar versos y tokens
    valid_lines: list[str] = []
    line_token_list: list[list[str]] = []
    for line in original_lines:
        line_strip = line.strip()
        if not line_strip:
            continue
        tokens = [_clean_token(t) for t in line_strip.split() if _clean_token(t)]
        if not tokens:
            continue
        valid_lines.append(line_strip)
        line_token_list.append(tokens)

    if not valid_lines:
        return mapped_lrc

    # Extraer tokens limpios de las palabras reconocidas y sus timestamps
    clean_words: list[str] = [_clean_token(str(_get_w_val(w, "word", ""))) for w in words]
    word_starts: list[float] = [float(_get_w_val(w, "start", 0.0)) for w in words]

    line_timestamps: list[float | None] = [None] * len(valid_lines)
    w_cursor = 0

    # 2. Emparejar cada verso secuencialmente contra las palabras reconocidas por Whisper
    for line_idx, tokens in enumerate(line_token_list):
        if not tokens:
            continue

        best_match_start: float | None = None
        best_match_end_idx: int = -1
        best_match_score = 0.0

        # Ventana de búsqueda hacia adelante razonable (hasta 60 palabras / ~20s)
        # Evita saltar prematuramente al segundo o tercer coro de la canción
        search_window_end = min(total_words, w_cursor + 60)
        t_len = len(tokens)

        for s_idx in range(w_cursor, max(w_cursor + 1, search_window_end - t_len + 1)):
            matches = 0
            for t_offset, token in enumerate(tokens):
                check_idx = s_idx + t_offset
                if check_idx < total_words:
                    w_token = clean_words[check_idx]
                    if w_token == token or (len(token) >= 4 and (token in w_token or w_token in token)):
                        matches += 1

            score = matches / t_len
            min_score = 0.55 if t_len >= 3 else 0.8
            if score >= min_score and score > best_match_score:
                best_match_score = score
                best_match_start = word_starts[s_idx]
                best_match_end_idx = min(total_words - 1, s_idx + t_len)
                if score >= 0.90:
                    break

        if best_match_start is not None and best_match_score >= min_score:
            line_timestamps[line_idx] = best_match_start
            w_cursor = max(w_cursor, best_match_end_idx)

    # 3. Interpolar marcas de tiempo
    anchors = [(idx, ts) for idx, ts in enumerate(line_timestamps) if ts is not None]
    resolved_ts: list[float] = [0.0] * len(valid_lines)

    first_detected_vocal = word_starts[0] if word_starts else 0.0

    if not anchors:
        # Si no hubo anclas exactas, comenzar en el primer segundo acústico detectado
        start_ts = first_detected_vocal
        for i in range(len(valid_lines)):
            resolved_ts[i] = start_ts + (i * 2.8)
    else:
        first_anchor_idx, first_anchor_ts = anchors[0]

        # Rellenar antes de la primera ancla sin retroceder a 0 si la voz empezó tarde
        resolved_ts[first_anchor_idx] = first_anchor_ts
        if first_anchor_idx > 0:
            step = min(
                (first_anchor_ts - first_detected_vocal) / first_anchor_idx if first_anchor_ts > first_detected_vocal else 2.5,
                4.0,
            )
            for i in range(first_anchor_idx - 1, -1, -1):
                resolved_ts[i] = max(first_anchor_ts - ((first_anchor_idx - i) * step), first_detected_vocal)

        # Rellenar entre anclas consecutivas
        for a_curr, a_next in zip(anchors[:-1], anchors[1:]):
            idx_a, ts_a = a_curr
            idx_b, ts_b = a_next
            resolved_ts[idx_a] = ts_a
            resolved_ts[idx_b] = ts_b
            count = idx_b - idx_a - 1
            if count > 0:
                raw_step = (ts_b - ts_a) / (count + 1)
                # Limitar paso a máximo 4.5s para no desfasar versos por minutos
                step = min(raw_step, 4.5)
                for step_i, i in enumerate(range(idx_a + 1, idx_b), 1):
                    resolved_ts[i] = min(ts_a + (step * step_i), ts_b - (0.8 * (idx_b - i)))

        # Rellenar después de la última ancla
        last_idx, last_ts = anchors[-1]
        resolved_ts[last_idx] = last_ts
        for i in range(last_idx + 1, len(valid_lines)):
            resolved_ts[i] = resolved_ts[i - 1] + 2.5

    # 4. Si la primera voz empieza tarde (intro instrumental/videoclip > 6s), insertar marcador (intro)
    earliest_vocal = resolved_ts[0] if resolved_ts else 0.0
    if earliest_vocal >= 6.0:
        mapped_lrc.append("[00:00.00](intro)")

    # 5. Asegurar monotonicidad estricta
    for i in range(1, len(resolved_ts)):
        if resolved_ts[i] <= resolved_ts[i - 1]:
            resolved_ts[i] = resolved_ts[i - 1] + 0.8

    for line_text, ts in zip(valid_lines, resolved_ts):
        ts_str = to_lrc_timestamp(ts)
        mapped_lrc.append(f"[{ts_str}]{line_text}")

    return mapped_lrc
