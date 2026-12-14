// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Tubería de limpieza de segmentos: alucinaciones, duplicados, fusión y división.

use super::hallucination;
use super::text::{clean_intra_repetition, normalize_music_tags, normalize_text};
use super::types::TranscriptSegment;
use crate::fuzzy;

/// Fusiona líneas incompletas muy cortas con la siguiente si el espacio temporal es pequeño.
pub fn merge_short_lines(
    segments: Vec<TranscriptSegment>,
    min_words: usize,
    max_gap: f64,
) -> Vec<TranscriptSegment> {
    if segments.len() < 2 {
        return segments;
    }

    let is_paren = |s: &str| s.starts_with('(') && s.ends_with(')');
    let mut merged = Vec::with_capacity(segments.len());
    let mut i = 0;

    while i < segments.len() {
        let seg = &segments[i];
        let text = seg.text.trim();
        let word_count = text.split_whitespace().count();

        if !is_paren(text) && word_count < min_words && i + 1 < segments.len() {
            let next = &segments[i + 1];
            let next_text = next.text.trim();
            let gap = next.start - seg.end;

            if gap < max_gap && !is_paren(next_text) {
                let mut combined_words = seg.words.clone();
                combined_words.extend(next.words.iter().cloned());
                merged.push(TranscriptSegment {
                    start: seg.start,
                    end: next.end,
                    text: format!("{text} {next_text}"),
                    words: combined_words,
                    probability: seg.probability.or(next.probability),
                });
                i += 2;
                continue;
            }
        }

        merged.push(seg.clone());
        i += 1;
    }

    merged
}

/// Tubería completa de limpieza sobre segmentos de Whisper (alucinaciones, duplicados y fusión).
pub fn postprocess_segments(
    segments: &[TranscriptSegment],
    similarity_threshold: i32,
) -> Vec<TranscriptSegment> {
    if segments.is_empty() {
        return Vec::new();
    }

    const MIN_GAP_FOR_REPEAT: f64 = 8.0;

    // Paso 1: Filtrar alucinaciones y líneas vacías/cortas
    let mut step1 = Vec::with_capacity(segments.len());
    for seg in segments {
        let trimmed = seg.text.trim();
        if hallucination::is_hallucination(trimmed) || hallucination::is_too_short(trimmed, 2) {
            continue;
        }
        let cleaned = normalize_music_tags(&clean_intra_repetition(trimmed));
        let mut copy = seg.clone();
        copy.text = cleaned;
        step1.push(copy);
    }

    // Paso 2: Eliminar duplicados consecutivos exactos cercanos
    let mut step2 = Vec::with_capacity(step1.len());
    let mut last_norm = String::new();
    let mut last_end = -999.0_f64;
    for seg in step1 {
        let norm = normalize_text(&seg.text);
        let gap = seg.start - last_end;
        if !norm.is_empty() && norm == last_norm && gap < MIN_GAP_FOR_REPEAT {
            last_end = seg.end;
            continue;
        }
        last_norm = norm;
        last_end = seg.end;
        step2.push(seg);
    }

    // Paso 3: Eliminar duplicados difusos cercanos
    let threshold = similarity_threshold as f64;
    let mut step3: Vec<TranscriptSegment> = Vec::with_capacity(step2.len());
    for seg in step2 {
        let Some(prev) = step3.last() else {
            step3.push(seg);
            continue;
        };

        let prev_norm = normalize_text(&prev.text);
        let curr_norm = normalize_text(&seg.text);
        if prev_norm.is_empty() || curr_norm.is_empty() {
            step3.push(seg);
            continue;
        }

        let gap = seg.start - prev.end;
        let sim = fuzzy::ratio(&prev_norm, &curr_norm);
        if gap >= MIN_GAP_FOR_REPEAT {
            step3.push(seg);
        } else if sim >= threshold {
            // Longitud en caracteres (no bytes: "ñ"/"é" pesan 2) y se conserva el inicio
            // más temprano del duplicado reemplazado.
            if seg.text.chars().count() > prev.text.chars().count() {
                let prev_start = prev.start;
                if let Some(last) = step3.last_mut() {
                    *last = seg;
                    last.start = prev_start.min(last.start);
                }
            }
        } else {
            step3.push(seg);
        }
    }

    // Paso 4: Fusionar líneas cortas incompletas
    merge_short_lines(step3, 3, 2.0)
}

/// Divide segmentos largos en sub-líneas interpolando timestamps proporcionalmente.
pub fn split_long_segment(text: &str, start: f64, end: f64, max_chars: usize) -> Vec<(f64, String)> {
    if text.chars().count() <= max_chars
        || (!text.contains(',') && !text.contains('.') && !text.contains(" y "))
    {
        return vec![(start, text.to_string())];
    }

    let mut parts: Vec<String> = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        buf.push(chars[i]);
        if (chars[i] == ',' || chars[i] == '.')
            && i + 1 < chars.len()
            && chars[i + 1].is_whitespace()
        {
            let trimmed = buf.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
            }
            buf.clear();
            while i + 1 < chars.len() && chars[i + 1].is_whitespace() {
                i += 1;
            }
        }
        i += 1;
    }
    let tail = buf.trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }

    if parts.len() <= 1 {
        return vec![(start, text.to_string())];
    }

    let total_len: usize = parts.iter().map(|p| p.chars().count()).sum();
    let duration = (end - start).max(0.0);
    let mut curr_time = start;
    let mut out = Vec::with_capacity(parts.len());

    for part in parts {
        let frac = if total_len > 0 {
            part.chars().count() as f64 / total_len as f64
        } else {
            1.0
        };
        out.push((curr_time, part));
        curr_time += duration * frac;
    }
    out
}
