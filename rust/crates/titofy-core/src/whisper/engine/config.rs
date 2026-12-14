// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Configuración y resultado de una transcripción Whisper.

use serde::{Deserialize, Serialize};

use crate::postprocess::{TranscriptSegment, TranscriptionQuality};

// Parámetros de decodificación. Referencia: último backend Python (commit 40c40f6,
// `backend/config.yaml` + `whisper_engine/transcribe.py`). Decisión de paridad (auditoría M10):
//
// | parámetro                  | Python (config.yaml) | Rust | nota                                  |
// |----------------------------|----------------------|------|---------------------------------------|
// | condition_on_previous_text | false (el `True` del  | false| el `True` era solo el fallback del    |
// |                            | código es un default  |      | código; config.yaml lo fija a false   |
// |                            | nunca usado)          |      |                                       |
// | vad                        | false (`vad_filter`)  | off  | Python tampoco activaba VAD; añadirlo |
// |                            |                       |      | exigiría descargar el modelo Silero   |
// | compression_ratio_thold    | 2.8                   | 2.8  | equivale a `entropy_thold` de whisper |
// |                            |                       |      | .cpp (el 3.0 era solo fallback)       |
// | no_speech_threshold        | 0.55                  | 0.55 |                                       |
// | beam_size                  | 8                     | 5    | diferencia conocida: 5 prioriza       |
// |                            |                       |      | velocidad en GPU/CPU con whisper.cpp  |

/// Beam search por defecto (Python usaba 8; ver tabla).
pub const DEFAULT_BEAM_SIZE: i32 = 5;
/// Umbral de "no hay voz" (igual que `no_speech_threshold` de config.yaml).
pub const DEFAULT_NO_SPEECH_THRESHOLD: f32 = 0.55;
/// Umbral de entropía de whisper.cpp; equivale al `compression_ratio_threshold` 2.8 de Python.
pub const DEFAULT_ENTROPY_THRESHOLD: f32 = 2.8;
/// No condicionar sobre el texto previo (config.yaml: `condition_on_previous_text: false`).
pub const DEFAULT_CONDITION_ON_PREVIOUS_TEXT: bool = false;

/// Configuración de decodificación Whisper equivalente a `backend/config.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionConfig {
    pub beam_size: i32,
    pub no_speech_threshold: f32,
    pub entropy_threshold: f32,
    pub condition_on_previous_text: bool,
    pub word_mode: bool,
    pub postprocess: bool,
    pub postprocess_threshold: i32,
    pub classify_music_sections: bool,
    pub initial_prompt: Option<String>,
}

impl Default for TranscriptionConfig {
    fn default() -> Self {
        Self {
            beam_size: DEFAULT_BEAM_SIZE,
            no_speech_threshold: DEFAULT_NO_SPEECH_THRESHOLD,
            entropy_threshold: DEFAULT_ENTROPY_THRESHOLD,
            condition_on_previous_text: DEFAULT_CONDITION_ON_PREVIOUS_TEXT,
            word_mode: false,
            postprocess: true,
            postprocess_threshold: 85,
            classify_music_sections: true,
            initial_prompt: None,
        }
    }
}

/// Resultado completo de una transcripción local.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionResult {
    pub segments: Vec<TranscriptSegment>,
    pub detected_language: String,
    pub is_instrumental: bool,
    pub quality: TranscriptionQuality,
    pub lrc_content: String,
    pub model_used: String,
    pub used_gpu: bool,
}
