// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Tipos de datos del pipeline de post-procesado.

use serde::{Deserialize, Serialize};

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
