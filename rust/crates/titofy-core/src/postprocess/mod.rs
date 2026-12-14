// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Pipeline completo de post-procesado, limpieza de texto y formateo LRC.
//! Port de `backend/postprocess/` y `backend/whisper_engine/formatter.py`.

pub mod hallucination;
pub mod music_detector;

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::fuzzy;
use crate::models::to_lrc_timestamp;

/// Palabra con timestamp y probabilidad generada por Whisper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptWord {
    pub word: String,
    pub start: f64,
    pub end: f64,
    pub probability: f64,
}

/// Segmento de transcripción o línea parseada de un `.lrc`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<TranscriptWord>,
    pub probability: Option<f64>,
}

impl TranscriptSegment {
    pub fn simple(start: f64, end: f64, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
            words: Vec::new(),
            probability: None,
        }
    }
}

/// Métricas objetivas de calidad de una transcripción.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptionQuality {
    pub overall_score: i32,
    pub avg_probability: f64,
    pub low_confidence_segments: usize,
    pub low_confidence_pct: i32,
    pub coverage_pct: i32,
}

/// Normaliza texto para comparación de duplicados: minúsculas y sin puntuación extra.
pub fn normalize_text(text: &str) -> String {
    static PUNCT_RE: OnceLock<Regex> = OnceLock::new();
    let punct_re = PUNCT_RE.get_or_init(|| Regex::new(r#"[¿¡!?,.:;"'…\-–—]"#).unwrap());

    let lowered = text.to_lowercase();
    let stripped = punct_re.replace_all(lowered.trim(), "");
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Elimina repeticiones excesivas dentro de un mismo segmento (3+ veces consecutivas).
pub fn clean_intra_repetition(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 6 {
        return text.to_string();
    }

    let lower_full = text.to_lowercase();
    let max_phrase = 9.min(words.len() / 2 + 1);
    let mut best_phrase: Option<String> = None;
    let mut best_coverage = 0.0_f64;

    for phrase_len in 2..max_phrase {
        let phrase = words[..phrase_len].join(" ");
        let phrase_lower = phrase.to_lowercase();
        let needle = phrase_lower.trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace());
        if needle.is_empty() {
            continue;
        }

        let mut count = 0usize;
        let mut pos = 0usize;
        while let Some(idx) = lower_full[pos..].find(needle) {
            count += 1;
            pos += idx + needle.len();
        }

        if count >= 3 {
            let coverage = (count * needle.len()) as f64 / lower_full.len().max(1) as f64;
            if coverage > 0.5 && coverage > best_coverage {
                best_phrase = Some(
                    phrase
                        .trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace())
                        .to_string(),
                );
                best_coverage = coverage;
            }
        }
    }

    best_phrase.unwrap_or_else(|| text.to_string())
}

/// Normaliza cualquier etiqueta musical a `(música)`.
pub fn normalize_music_tags(text: &str) -> String {
    static SYMBOLS_RE: OnceLock<Regex> = OnceLock::new();
    let symbols_re = SYMBOLS_RE.get_or_init(|| Regex::new(r"^[♪♫🎵🎶\s\-–—\.]+$").unwrap());

    let stripped = text.trim();
    let lower = stripped.to_lowercase();
    if lower.contains("music") || lower.contains("música") || lower.contains("musica") {
        return "(música)".to_string();
    }
    if symbols_re.is_match(stripped) {
        return "(música)".to_string();
    }
    text.to_string()
}

/// Limpia el texto transcrito normalizando etiquetas musicales y descartando scripts ajenos.
pub fn clean_transcribed_text(text: &str, lang: &str) -> String {
    static MUSIC_RE: OnceLock<Regex> = OnceLock::new();
    static MUSIC_DESC_RE: OnceLock<Regex> = OnceLock::new();
    static RESIDUAL_RE: OnceLock<Regex> = OnceLock::new();
    static BRACKETS_RE: OnceLock<Regex> = OnceLock::new();
    static FOREIGN_RE: OnceLock<Regex> = OnceLock::new();

    let music_re = MUSIC_RE.get_or_init(|| {
        Regex::new(r"(?i)(\[\s*music\s*\]|\(\s*música\s*\)|\[\s*música\s*\]|\bmúsica\b|\bmusica\b|♪)")
            .unwrap()
    });
    let music_desc_re = MUSIC_DESC_RE.get_or_init(|| {
        Regex::new(r"(?i)\(música\)\s*(?:de\s+cierre|instrumental|de\s+fondo|de\s+salida|de\s+entrada|de\s+intro|de\s+outro|de\s+apertura|de\s+transición|suave|lenta|rápida|alegre|triste)[.!,;]*")
            .unwrap()
    });
    let residual_re =
        RESIDUAL_RE.get_or_init(|| Regex::new(r"(?i)^\s*\(música\)\s+(.{1,20})\s*$").unwrap());
    let brackets_re = BRACKETS_RE.get_or_init(|| Regex::new(r"\[[^\]]*\]").unwrap());
    let foreign_re = FOREIGN_RE
        .get_or_init(|| Regex::new(r"[\u{4e00}-\u{9fff}\u{3040}-\u{30ff}\u{ac00}-\u{d7af}\u{0400}-\u{04ff}]").unwrap());

    let mut out = music_re.replace_all(text, "(música)").into_owned();
    out = music_desc_re.replace_all(&out, "(música)").into_owned();

    if let Some(caps) = residual_re.captures(&out) {
        let residual = caps[1].trim().trim_end_matches('.');
        if residual.split_whitespace().count() <= 3 {
            out = "(música)".to_string();
        }
    }

    out = brackets_re
        .replace_all(&out, |caps: &regex::Captures<'_>| {
            let inner = caps[0].trim_matches(|c| c == '[' || c == ']').trim().to_lowercase();
            if inner == "música" {
                caps[0].to_string()
            } else {
                String::new()
            }
        })
        .into_owned();

    if matches!(lang, "es" | "en" | "pt" | "fr" | "it" | "de" | "auto") {
        out = foreign_re.replace_all(&out, "").into_owned();
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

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
            if seg.text.len() > prev.text.len() {
                if let Some(last) = step3.last_mut() {
                    *last = seg;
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

/// Calcula métricas objetivas de confianza de una transcripción.
pub fn estimate_transcription_quality(
    segments: &[TranscriptSegment],
    audio_duration: Option<f64>,
) -> TranscriptionQuality {
    if segments.is_empty() {
        return TranscriptionQuality {
            overall_score: 0,
            avg_probability: 0.0,
            low_confidence_segments: 0,
            low_confidence_pct: 0,
            coverage_pct: 0,
        };
    }

    let mut probs = Vec::with_capacity(segments.len());
    let mut low_conf_count = 0usize;

    for seg in segments {
        let seg_prob = if !seg.words.is_empty() {
            seg.words.iter().map(|w| w.probability).sum::<f64>() / seg.words.len() as f64
        } else {
            seg.probability.unwrap_or(0.8)
        };
        probs.push(seg_prob);
        if seg_prob < 0.6 {
            low_conf_count += 1;
        }
    }

    let avg_prob = probs.iter().sum::<f64>() / probs.len() as f64;
    let low_conf_pct = ((low_conf_count as f64 / segments.len() as f64) * 100.0).round() as i32;
    let score = ((avg_prob * 100.0) as i32 - 30.min(low_conf_pct / 2)).clamp(0, 100);

    let coverage_pct = match audio_duration {
        Some(dur) if dur > 0.0 => {
            let last_end = segments.last().map(|s| s.end).unwrap_or(0.0);
            (((last_end / dur) * 100.0) as i32).clamp(0, 100)
        }
        _ => 100,
    };

    TranscriptionQuality {
        overall_score: score,
        avg_probability: (avg_prob * 100.0).round() / 100.0,
        low_confidence_segments: low_conf_count,
        low_confidence_pct: low_conf_pct,
        coverage_pct,
    }
}

/// Parsea un archivo `.lrc` del disco en segmentos temporales.
pub fn parse_lrc_file<P: AsRef<Path>>(lrc_path: P) -> Result<Vec<TranscriptSegment>> {
    static TIME_RE: OnceLock<Regex> = OnceLock::new();
    let time_re = TIME_RE.get_or_init(|| Regex::new(r"^\[(\d+):(\d+(?:\.\d+)?)\](.*)$").unwrap());

    let content = fs::read_to_string(lrc_path.as_ref())
        .with_context(|| format!("No se pudo leer LRC: {}", lrc_path.as_ref().display()))?;

    let mut segments = Vec::new();
    for line in content.lines() {
        if let Some(caps) = time_re.captures(line.trim()) {
            let mins: f64 = caps[1].parse().unwrap_or(0.0);
            let secs: f64 = caps[2].parse().unwrap_or(0.0);
            let start = mins * 60.0 + secs;
            let text = caps[3].trim().to_string();
            segments.push(TranscriptSegment::simple(start, start + 3.0, text));
        }
    }
    Ok(segments)
}

/// Serializa una lista de segmentos a contenido `.lrc`.
pub fn segments_to_lrc(segments: &[TranscriptSegment], title: &str, by: &str) -> String {
    let mut lines = vec![format!("[ti:{title}]"), format!("[by:{by}]"), String::new()];
    for seg in segments {
        lines.push(format!("[{}]{}", to_lrc_timestamp(seg.start), seg.text));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postprocess_removes_hallucinations_and_preserves_chorus() {
        let input = vec![
            TranscriptSegment::simple(0.0, 2.0, "Gracias por ver"),
            TranscriptSegment::simple(10.0, 14.0, "Te quiero mucho mi vida"),
            TranscriptSegment::simple(14.5, 18.0, "Te quiero mucho mi vida"), // duplicado inmediato
            TranscriptSegment::simple(35.0, 39.0, "Te quiero mucho mi vida"), // estribillo (>8s gap)
        ];
        let out = postprocess_segments(&input, 85);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].start, 10.0);
        assert_eq!(out[1].start, 35.0);
    }

    #[test]
    fn cleans_intra_repetition_and_splits_long_lines() {
        let rep = clean_intra_repetition("lo que se fue, lo que se fue, lo que se fue");
        assert_eq!(rep, "lo que se fue");

        let parts = split_long_segment(
            "Cuando te miro a los ojos, siento que el mundo se detiene despacio",
            10.0,
            16.0,
            42,
        );
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, 10.0);
        assert!(parts[1].0 > 10.0 && parts[1].0 < 16.0);
    }
}
