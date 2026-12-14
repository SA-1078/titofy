// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Calibración acústica de letras ya sincronizadas online.

use std::path::Path;

use super::forced::align_plain_lyrics_from_segments;
use super::tokens::{clean_token, is_vocal_text};
use crate::models::{LyricData, LyricLine, LyricSource, LyricWord};
use crate::postprocess::TranscriptSegment;
use crate::whisper::engine::{TranscriptionConfig, WhisperManager};

/// Desfase (s) desde el que se ejecuta la alineación forzada completa.
const FULL_ALIGN_MIN_OFFSET: f64 = 3.0;
/// Rango (s) de desfase en el que basta un ajuste global por offset.
const OFFSET_ADJUST_MIN: f64 = 0.6;
const OFFSET_ADJUST_MAX: f64 = 60.0;
/// Si el canto empieza a partir de este instante se inserta un marcador `(intro)`.
const INTRO_MIN_VOCAL_START: f64 = 6.0;

fn is_intro_text(text: &str) -> bool {
    text.trim().to_lowercase().starts_with("(intro")
}

/// Primer instante con voz cantada real (ignora etiquetas musicales y alucinaciones).
fn first_vocal_time(segments: &[TranscriptSegment]) -> Option<f64> {
    segments.iter().find_map(|s| {
        if !is_vocal_text(&s.text) {
            return None;
        }
        s.words
            .iter()
            .find(|w| !clean_token(&w.word).is_empty())
            .map(|w| w.start)
            .or(Some(s.start))
    })
}

fn shift_time(t: f64, offset: f64) -> f64 {
    ((t + offset).max(0.0) * 100.0).round() / 100.0
}

/// Desplaza todas las marcas (líneas **y palabras**) `offset` segundos. Sustituye cualquier
/// `(intro)` previo por uno único `0..vocal_ts` cuando el canto empieza tarde.
fn apply_offset(lines: Vec<LyricLine>, offset: f64, vocal_ts: f64) -> Vec<LyricLine> {
    let mut calibrated = Vec::with_capacity(lines.len() + 1);
    if vocal_ts >= INTRO_MIN_VOCAL_START {
        calibrated.push(LyricLine {
            text: "(intro)".to_string(),
            start: Some(0.0),
            end: Some(vocal_ts),
            words: Vec::new(),
        });
    }
    for line in lines {
        if is_intro_text(&line.text) {
            continue;
        }
        calibrated.push(LyricLine {
            text: line.text,
            start: line.start.map(|s| shift_time(s, offset)),
            end: line.end.map(|e| shift_time(e, offset)),
            words: line
                .words
                .into_iter()
                .map(|w| LyricWord {
                    text: w.text,
                    start: shift_time(w.start, offset),
                    end: shift_time(w.end, offset),
                })
                .collect(),
        });
    }
    calibrated
}

/// Calibra letras ya sincronizadas online contra el audio local (detección de intros largos
/// en videoclips: si `|offset| >= 3.0s` ejecuta alineación completa; si `0.6..=60.0s` ajusta offset).
///
/// Whisper se ejecuta **una sola vez**: los mismos segmentos sirven para medir el offset y,
/// si hace falta, para la alineación forzada (antes se repetía la inferencia completa).
pub fn calibrate_synced_lyrics(
    manager: &WhisperManager,
    mut data: LyricData,
    audio_path: &Path,
    model_name: &str,
    language: &str,
) -> LyricData {
    let first_start = data.lines.iter().find_map(|l| {
        if !l.text.trim().is_empty() && !is_intro_text(&l.text) {
            l.start
        } else {
            None
        }
    });
    let Some(original_start) = first_start else {
        return data;
    };

    let cfg = TranscriptionConfig {
        postprocess: false,
        classify_music_sections: false,
        ..Default::default()
    };
    let Ok((segments, _, _, model_used, _)) =
        manager.run_raw_inference(audio_path, model_name, language, &cfg, |_| {})
    else {
        return data;
    };

    let Some(vocal_ts) = first_vocal_time(&segments) else {
        return data;
    };

    let offset = ((vocal_ts - original_start) * 100.0).round() / 100.0;
    let abs_offset = offset.abs();

    if abs_offset >= FULL_ALIGN_MIN_OFFSET {
        log::info!(
            "Desfase grande de {offset:+.2}s detectado; ejecutando Forced Alignment completo..."
        );
        let mut aligned =
            align_plain_lyrics_from_segments(&data, &segments, audio_path, &model_used, language);
        if aligned.is_synced() && !aligned.lines.is_empty() {
            let base_prov = data.provider.as_deref().unwrap_or("Online");
            aligned.provider = Some(format!("{base_prov} · Alineada con audio"));
            return aligned;
        }
    }

    if (OFFSET_ADJUST_MIN..=OFFSET_ADJUST_MAX).contains(&abs_offset) {
        data.lines = apply_offset(data.lines, offset, vocal_ts);
        data.source = LyricSource::OnlineAligned;
        let base_prov = data.provider.as_deref().unwrap_or("Online");
        data.provider = Some(format!("{base_prov} · Calibrada ({offset:+.1}s)"));
        return data;
    }

    let base_prov = data.provider.as_deref().unwrap_or("Online");
    data.provider = Some(format!("{base_prov} · Verificada"));
    data
}

#[cfg(test)]
mod tests;
