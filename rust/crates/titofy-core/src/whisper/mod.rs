// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Subsistema Whisper nativo: gestión de modelos GGML FP16, inferencia GPU/CPU y Forced Alignment.

pub mod align;
pub mod engine;
pub mod models;

pub use engine::{TranscriptionConfig, TranscriptionResult, WhisperManager};
pub use models::{
    canonical_model_id, download_model, get_best_available_model, is_any_model_downloaded,
    is_model_downloaded, list_models, model_file_path, model_spec, models_dir, DownloadProgress,
    ModelSpec, ModelStatusInfo, SUPPORTED_MODELS,
};
