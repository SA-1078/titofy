// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Gestión, descarga streaming y verificación de modelos GGML oficiales FP16 (`ggerganov/whisper.cpp`).
//!
//! Prioriza siempre máxima fidelidad y rendimiento real en GPU (Vulkan/Metal):
//! - `base`  → `ggml-base.bin` (~148 MB, FP16 completo)
//! - `small` → `ggml-small.bin` (~488 MB, FP16 completo)
//! - `turbo` → `ggml-large-v3-turbo.bin` (~1.62 GB, FP16 completo)

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use whisper_rs::DtwModelPreset;

mod download;
mod part;

pub use download::{build_download_client, download_model};

const HF_GGML_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

/// Especificación estática de un modelo Whisper GGML FP16 soportado por Titofy.
#[derive(Debug, Clone)]
pub struct ModelSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub filename: &'static str,
    pub size_label: &'static str,
    pub description: &'static str,
    /// Tamaño exacto en bytes del archivo oficial (`ggerganov/whisper.cpp`).
    pub size_bytes: u64,
    /// SHA-256 oficial (hex en minúsculas) publicado por Hugging Face (Git LFS).
    pub sha256: &'static str,
    pub dtw_preset: DtwModelPreset,
}

/// Estado de un modelo reportado hacia la UI (equivalente a `GET /models`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelStatusInfo {
    pub id: String,
    pub name: String,
    pub size: String,
    pub description: String,
    pub downloaded: bool,
    pub path: Option<String>,
}

/// Progreso de descarga streaming de un modelo GGML.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
}

pub const SUPPORTED_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "base",
        display_name: "BASE (Rápido)",
        filename: "ggml-base.bin",
        size_label: "~148 MB",
        description: "Rápido y ligero en FP16 completo para audios claros",
        size_bytes: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        dtw_preset: DtwModelPreset::Base,
    },
    ModelSpec {
        id: "small",
        display_name: "SMALL (Recomendado)",
        filename: "ggml-small.bin",
        size_label: "~488 MB",
        description: "Equilibrado en precisión y velocidad (FP16 completo)",
        size_bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        dtw_preset: DtwModelPreset::Small,
    },
    ModelSpec {
        id: "turbo",
        display_name: "TURBO (large-v3)",
        filename: "ggml-large-v3-turbo.bin",
        size_label: "~1.62 GB",
        description: "Máxima fidelidad acústica SOTA en FP16 completo",
        size_bytes: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        dtw_preset: DtwModelPreset::LargeV3Turbo,
    },
];

/// Normaliza alias de modelo (`large-v3-turbo` → `turbo`).
pub fn canonical_model_id(raw: &str) -> &'static str {
    match raw.trim().to_lowercase().as_str() {
        "base" | "ggml-base" | "ggml-base.bin" => "base",
        "small" | "ggml-small" | "ggml-small.bin" => "small",
        "turbo" | "large-v3-turbo" | "ggml-large-v3-turbo" | "ggml-large-v3-turbo.bin" => "turbo",
        _ => "small",
    }
}

/// Obtiene la especificación oficial del modelo solicitado.
pub fn model_spec(id: &str) -> &'static ModelSpec {
    let canon = canonical_model_id(id);
    SUPPORTED_MODELS
        .iter()
        .find(|m| m.id == canon)
        .unwrap_or(&SUPPORTED_MODELS[1])
}

/// Directorio local estándar donde Titofy almacena los modelos GGML `.bin`.
/// Respeta la variable de entorno `TITOFY_MODELS_DIR` si está definida.
pub fn models_dir() -> PathBuf {
    if let Ok(custom) = env::var("TITOFY_MODELS_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    if let Some(proj) = ProjectDirs::from("com", "titofy", "Titofy") {
        return proj.data_local_dir().join("models");
    }
    PathBuf::from("models")
}

/// Ruta esperada del archivo `.bin` para un modelo dado.
pub fn model_file_path(id: &str) -> PathBuf {
    models_dir().join(model_spec(id).filename)
}

/// Comprueba físicamente que el archivo `.bin` exista y tenga el tamaño exacto
/// del modelo oficial. Un archivo truncado o corrupto ya no se da por válido (el
/// hash completo se verifica al terminar la descarga).
pub fn is_model_downloaded(id: &str) -> bool {
    let spec = model_spec(id);
    let path = models_dir().join(spec.filename);
    match fs::metadata(&path) {
        Ok(meta) => meta.is_file() && meta.len() == spec.size_bytes,
        Err(_) => false,
    }
}

/// Verifica tamaño y SHA-256 de una descarga contra los valores oficiales.
fn verify_model_digest(spec: &ModelSpec, downloaded: u64, sha256_hex: &str) -> Result<()> {
    if downloaded != spec.size_bytes {
        bail!(
            "Descarga incompleta de {}: {downloaded} bytes, se esperaban {}",
            spec.filename,
            spec.size_bytes
        );
    }
    if !sha256_hex.eq_ignore_ascii_case(spec.sha256) {
        bail!(
            "El hash SHA-256 de {} no coincide con el oficial (archivo corrupto): {sha256_hex}",
            spec.filename
        );
    }
    Ok(())
}

/// Indica si existe al menos un modelo GGML válido descargado localmente.
pub fn is_any_model_downloaded() -> bool {
    SUPPORTED_MODELS.iter().any(|m| is_model_downloaded(m.id))
}

/// Devuelve el modelo solicitado si ya está en disco, o el mejor disponible (`turbo` > `small` > `base`).
pub fn get_best_available_model(requested: &str) -> &'static str {
    let canon = canonical_model_id(requested);
    if is_model_downloaded(canon) {
        return canon;
    }
    for pref in ["turbo", "small", "base"] {
        if is_model_downloaded(pref) {
            return pref;
        }
    }
    canon
}

/// Lista los 3 modelos oficiales con su estado de descarga actual.
pub fn list_models() -> Vec<ModelStatusInfo> {
    SUPPORTED_MODELS
        .iter()
        .map(|spec| {
            let downloaded = is_model_downloaded(spec.id);
            let path = if downloaded {
                Some(models_dir().join(spec.filename).to_string_lossy().into_owned())
            } else {
                None
            };
            ModelStatusInfo {
                id: spec.id.to_string(),
                name: spec.display_name.to_string(),
                size: spec.size_label.to_string(),
                description: spec.description.to_string(),
                downloaded,
                path,
            }
        })
        .collect()
}

/// Elimina cualquier descarga corrupta o parcial para un modelo específico.
pub fn purge_model(id: &str) -> Result<()> {
    let spec = model_spec(id);
    let dir = models_dir();
    for name in [spec.filename.to_string(), format!("{}.part", spec.filename)] {
        let p = dir.join(name);
        if Path::new(&p).exists() {
            fs::remove_file(&p)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
