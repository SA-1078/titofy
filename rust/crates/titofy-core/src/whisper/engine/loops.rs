// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Detección de bucles de alucinación de Whisper (la misma frase repetida en
//! segmentos consecutivos). El backend Python (faster-whisper) los evitaba con el
//! fallback de temperatura por `compression_ratio_threshold`; `whisper.cpp` no lo
//! hace igual, así que se detectan sobre los segmentos y se re-decodifican.

use crate::fuzzy;
use crate::postprocess::{normalize_text, TranscriptSegment};

/// Segmentos consecutivos casi idénticos a partir de los cuales se considera un bucle.
pub(super) const MIN_LOOP_RUN: usize = 3;
/// Similitud (0-100) para considerar dos segmentos "la misma frase".
const LOOP_SIMILARITY: f64 = 90.0;

/// Índice del primer segmento de un bucle: el primero de una racha de al menos
/// `min_run` segmentos consecutivos prácticamente iguales. `None` si no hay bucle.
pub(super) fn find_loop_start(segments: &[TranscriptSegment], min_run: usize) -> Option<usize> {
    if min_run < 2 || segments.len() < min_run {
        return None;
    }
    let norms: Vec<String> = segments.iter().map(|s| normalize_text(&s.text)).collect();
    'outer: for i in 0..=segments.len() - min_run {
        if norms[i].is_empty() {
            continue;
        }
        for j in 1..min_run {
            if fuzzy::ratio(&norms[i], &norms[i + j]) < LOOP_SIMILARITY {
                continue 'outer;
            }
        }
        return Some(i);
    }
    None
}

/// Colapsa cualquier racha de segmentos casi idénticos y consecutivos a su primer
/// elemento (último recurso cuando la re-decodificación sigue en bucle).
pub(super) fn collapse_loops(segments: Vec<TranscriptSegment>) -> Vec<TranscriptSegment> {
    let mut out: Vec<TranscriptSegment> = Vec::with_capacity(segments.len());
    let mut last_norm = String::new();
    let mut run = 0usize;
    for seg in segments {
        let norm = normalize_text(&seg.text);
        if !norm.is_empty() && !last_norm.is_empty() && fuzzy::ratio(&last_norm, &norm) >= LOOP_SIMILARITY {
            run += 1;
            // Se permite una repetición legítima (estribillo): >1 seguidas se descartan.
            if run >= 2 {
                continue;
            }
        } else {
            run = 0;
        }
        last_norm = norm;
        out.push(seg);
    }
    out
}

#[cfg(test)]
mod tests;
