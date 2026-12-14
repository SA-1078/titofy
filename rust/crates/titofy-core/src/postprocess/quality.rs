// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Métricas de calidad de una transcripción.

use super::types::{TranscriptSegment, TranscriptionQuality};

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
