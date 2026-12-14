// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Asignación de marcas de tiempo acústicas a los versos originales.

use super::tokens::clean_token;
use crate::models::to_lrc_timestamp;
use crate::postprocess::TranscriptWord;

// Parámetros de emparejamiento. Paridad con el último Python (commit 40c40f6, que endureció
// los valores anteriores 250 palabras / 0.35 / 0.70 de 8e1528b para evitar saltos al segundo
// coro): ventana de 60 palabras (~20 s) y puntajes mínimos 0.55 (líneas de >= 3 tokens) y 0.80.
/// Palabras hacia adelante que se exploran para anclar cada verso.
const SEARCH_WINDOW_WORDS: usize = 60;
/// Longitud de verso (tokens) desde la que se usa el umbral laxo.
const LONG_LINE_TOKENS: usize = 3;
/// Puntaje mínimo de coincidencia para versos de `LONG_LINE_TOKENS` o más tokens.
const MIN_SCORE_LONG_LINE: f64 = 0.55;
/// Puntaje mínimo para versos cortos (1-2 tokens).
const MIN_SCORE_SHORT_LINE: f64 = 0.80;
/// Puntaje a partir del cual se acepta el ancla sin seguir buscando.
const EARLY_ACCEPT_SCORE: f64 = 0.90;

/// Asigna a cada verso original su marca de tiempo exacta a partir de las palabras
/// reconocidas acústicamente por Whisper, conservando 100 % las estrofas originales
/// e insertando `[00:00.00](intro)` si el canto inicia después de 6.0 s.
pub fn map_words_to_original_lines(
    original_lines: &[String],
    words: &[TranscriptWord],
) -> Vec<String> {
    if words.is_empty() || original_lines.is_empty() {
        return Vec::new();
    }

    let mut valid_lines: Vec<String> = Vec::new();
    let mut line_token_list: Vec<Vec<String>> = Vec::new();
    for line in original_lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tokens: Vec<String> = trimmed
            .split_whitespace()
            .map(clean_token)
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        valid_lines.push(trimmed.to_string());
        line_token_list.push(tokens);
    }

    if valid_lines.is_empty() {
        return Vec::new();
    }

    let clean_words: Vec<String> = words.iter().map(|w| clean_token(&w.word)).collect();
    let word_starts: Vec<f64> = words.iter().map(|w| w.start).collect();

    // 1. Anclas por alineación global monótona (robusta a estribillos y versos cortos
    //    repetidos); si la matriz es demasiado grande, emparejamiento voraz por ventana.
    let line_timestamps: Vec<Option<f64>> =
        super::dp::anchor_lines(&line_token_list, &clean_words, &word_starts)
            .unwrap_or_else(|| greedy_anchors(&line_token_list, &clean_words, &word_starts));

    // 2. Interpolación entre anclas acústicas
    let anchors: Vec<(usize, f64)> = line_timestamps
        .iter()
        .enumerate()
        .filter_map(|(i, ts)| ts.map(|v| (i, v)))
        .collect();

    let mut resolved_ts = vec![0.0_f64; valid_lines.len()];
    // Primera palabra con contenido real: un `♪` suelto o puntuación (token vacío
    // tras limpiar) no es "la primera voz".
    let first_detected_vocal = clean_words
        .iter()
        .position(|w| !w.is_empty())
        .map(|i| word_starts[i])
        .unwrap_or(0.0);

    if anchors.is_empty() {
        for (i, slot) in resolved_ts.iter_mut().enumerate() {
            *slot = first_detected_vocal + (i as f64 * 2.8);
        }
    } else {
        let (first_idx, first_ts) = anchors[0];
        resolved_ts[first_idx] = first_ts;

        if first_idx > 0 {
            let raw_step = if first_ts > first_detected_vocal {
                (first_ts - first_detected_vocal) / first_idx as f64
            } else {
                2.5
            };
            let step = raw_step.min(4.0);
            for i in (0..first_idx).rev() {
                let dist = (first_idx - i) as f64;
                // El tope `first_ts - 0.8 * dist` deja espacio para la separación mínima de
                // la monotonicidad: si no, las líneas previas empujan hacia adelante el ancla.
                resolved_ts[i] = (first_ts - dist * step)
                    .max(first_detected_vocal)
                    .min(first_ts - 0.8 * dist)
                    .max(0.0);
            }
        }

        for pair in anchors.windows(2) {
            let (idx_a, ts_a) = pair[0];
            let (idx_b, ts_b) = pair[1];
            resolved_ts[idx_a] = ts_a;
            resolved_ts[idx_b] = ts_b;
            let count = idx_b.saturating_sub(idx_a + 1);
            if count > 0 {
                let raw_step = (ts_b - ts_a) / (count + 1) as f64;
                let step = raw_step.min(4.5);
                for (step_i, i) in ((idx_a + 1)..idx_b).enumerate() {
                    let s = (step_i + 1) as f64;
                    let rem = (idx_b - i) as f64;
                    resolved_ts[i] = (ts_a + step * s).min(ts_b - 0.8 * rem);
                }
            }
        }

        let (last_idx, last_ts) = *anchors.last().unwrap();
        resolved_ts[last_idx] = last_ts;
        // Líneas posteriores a la última ancla: +2.5 s por línea, pero comprimidas dentro del
        // tramo cantado reconocido (hasta la última palabra) para no crecer sin límite.
        let tail = valid_lines.len() - last_idx - 1;
        if tail > 0 {
            let last_word_end = words.iter().map(|w| w.end).fold(last_ts, f64::max);
            let available = last_word_end - last_ts;
            let tail_step = if available > 0.0 && tail as f64 * 2.5 > available {
                (available / tail as f64).max(0.8)
            } else {
                2.5
            };
            for i in (last_idx + 1)..valid_lines.len() {
                resolved_ts[i] = resolved_ts[i - 1] + tail_step;
            }
        }
    }

    // 3. Monotonicidad estricta + marcador (intro)
    for i in 1..resolved_ts.len() {
        if resolved_ts[i] <= resolved_ts[i - 1] {
            resolved_ts[i] = resolved_ts[i - 1] + 0.8;
        }
    }

    let mut mapped_lrc = Vec::with_capacity(valid_lines.len() + 1);
    if resolved_ts.first().copied().unwrap_or(0.0) >= 6.0 {
        mapped_lrc.push("[00:00.00](intro)".to_string());
    }
    for (line_text, ts) in valid_lines.into_iter().zip(resolved_ts) {
        mapped_lrc.push(format!("[{}]{line_text}", to_lrc_timestamp(ts)));
    }

    mapped_lrc
}

/// Emparejamiento voraz por ventana deslizante (respaldo para audios enormes).
fn greedy_anchors(
    line_token_list: &[Vec<String>],
    clean_words: &[String],
    word_starts: &[f64],
) -> Vec<Option<f64>> {
    let total_words = clean_words.len();
    let mut line_timestamps: Vec<Option<f64>> = vec![None; line_token_list.len()];
    let mut w_cursor = 0usize;

    for (line_idx, tokens) in line_token_list.iter().enumerate() {
        let t_len = tokens.len();
        if t_len == 0 {
            continue;
        }

        let mut best_start: Option<f64> = None;
        let mut best_end_idx: usize = 0;
        let mut best_score = 0.0_f64;

        let search_window_end = total_words.min(w_cursor + SEARCH_WINDOW_WORDS);
        let loop_end = (w_cursor + 1).max(search_window_end.saturating_sub(t_len) + 1);
        let min_score = if t_len >= LONG_LINE_TOKENS {
            MIN_SCORE_LONG_LINE
        } else {
            MIN_SCORE_SHORT_LINE
        };

        for s_idx in w_cursor..loop_end.min(total_words) {
            let mut matches = 0usize;
            for (offset, token) in tokens.iter().enumerate() {
                let check_idx = s_idx + offset;
                if check_idx < total_words {
                    let w_tok = &clean_words[check_idx];
                    // Una palabra vacía (p. ej. `♪` o puntuación) o de 1-2 letras
                    // no puede coincidir "por contener": `contains("")` es siempre
                    // verdadero y daría anclas falsas con puntaje inflado.
                    if w_tok == token
                        || (token.chars().count() >= 4
                            && w_tok.chars().count() >= 3
                            && (w_tok.contains(token.as_str())
                                || token.contains(w_tok.as_str())))
                    {
                        matches += 1;
                    }
                }
            }

            let score = matches as f64 / t_len as f64;
            if score >= min_score && score > best_score {
                best_score = score;
                best_start = Some(word_starts[s_idx]);
                best_end_idx = (s_idx + t_len).min(total_words - 1);
                if score >= EARLY_ACCEPT_SCORE {
                    break;
                }
            }
        }

        if let Some(start_ts) = best_start {
            line_timestamps[line_idx] = Some(start_ts);
            w_cursor = w_cursor.max(best_end_idx);
        }
    }

    line_timestamps
}
