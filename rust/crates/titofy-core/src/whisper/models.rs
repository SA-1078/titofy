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

use anyhow::{bail, Context, Result};
use directories::ProjectDirs;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use whisper_rs::DtwModelPreset;

const HF_GGML_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

/// Especificación estática de un modelo Whisper GGML FP16 soportado por Titofy.
#[derive(Debug, Clone)]
pub struct ModelSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub filename: &'static str,
    pub size_label: &'static str,
    pub description: &'static str,
    pub min_valid_bytes: u64,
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
        min_valid_bytes: 100_000_000,
        dtw_preset: DtwModelPreset::Base,
    },
    ModelSpec {
        id: "small",
        display_name: "SMALL (Recomendado)",
        filename: "ggml-small.bin",
        size_label: "~488 MB",
        description: "Equilibrado en precisión y velocidad (FP16 completo)",
        min_valid_bytes: 400_000_000,
        dtw_preset: DtwModelPreset::Small,
    },
    ModelSpec {
        id: "turbo",
        display_name: "TURBO (large-v3)",
        filename: "ggml-large-v3-turbo.bin",
        size_label: "~1.62 GB",
        description: "Máxima fidelidad acústica SOTA en FP16 completo",
        min_valid_bytes: 1_400_000_000,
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

/// Comprueba físicamente que el archivo `.bin` exista y supere el umbral mínimo de bytes válidos.
pub fn is_model_downloaded(id: &str) -> bool {
    let spec = model_spec(id);
    let path = models_dir().join(spec.filename);
    match fs::metadata(&path) {
        Ok(meta) => meta.is_file() && meta.len() >= spec.min_valid_bytes,
        Err(_) => false,
    }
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

/// Descarga el modelo GGML FP16 desde Hugging Face con escritura atómica `.part` → `.bin`,
/// cálculo de SHA-256 y notificación continua de progreso por bytes.
pub async fn download_model<F>(
    client: &Client,
    id: &str,
    mut on_progress: F,
) -> Result<(PathBuf, String)>
where
    F: FnMut(DownloadProgress),
{
    let spec = model_spec(id);
    let dir = models_dir();
    fs::create_dir_all(&dir)
        .with_context(|| format!("No se pudo crear carpeta de modelos: {}", dir.display()))?;

    let final_path = dir.join(spec.filename);
    if is_model_downloaded(spec.id) {
        let len = fs::metadata(&final_path)?.len();
        on_progress(DownloadProgress {
            downloaded_bytes: len,
            total_bytes: len,
            percent: 100.0,
        });
        return Ok((final_path, String::new()));
    }

    let url = format!("{HF_GGML_BASE_URL}/{}", spec.filename);
    let resp = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("Error conectando con Hugging Face: {url}"))?;

    if !resp.status().is_success() {
        bail!("Hugging Face respondió HTTP {} para {}", resp.status(), spec.filename);
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let part_path = dir.join(format!("{}.part", spec.filename));
    let mut file = tokio::fs::File::create(&part_path)
        .await
        .with_context(|| format!("No se pudo crear archivo temporal: {}", part_path.display()))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.context("Error de red durante la descarga del modelo")?;
        file.write_all(&chunk)
            .await
            .context("Error escribiendo modelo en disco")?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        let percent = if total_bytes > 0 {
            ((downloaded as f64 / total_bytes as f64) * 100.0).min(100.0) as f32
        } else {
            0.0
        };
        on_progress(DownloadProgress {
            downloaded_bytes: downloaded,
            total_bytes,
            percent,
        });
    }

    file.flush().await?;
    drop(file);

    if downloaded < spec.min_valid_bytes {
        let _ = fs::remove_file(&part_path);
        bail!(
            "Descarga incompleta de {} ({downloaded} bytes < {} mínimos esperados)",
            spec.filename,
            spec.min_valid_bytes
        );
    }

    fs::rename(&part_path, &final_path).with_context(|| {
        format!(
            "Error moviendo {} a {}",
            part_path.display(),
            final_path.display()
        )
    })?;

    let sha256_hex = format!("{:x}", hasher.finalize());
    log::info!(
        "Modelo {} descargado ({} MB, sha256: {})",
        spec.filename,
        downloaded / (1024 * 1024),
        &sha256_hex[..16]
    );

    Ok((final_path, sha256_hex))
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
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_turbo_aliases_to_fp16_ggml() {
        assert_eq!(canonical_model_id("large-v3-turbo"), "turbo");
        assert_eq!(canonical_model_id("turbo"), "turbo");
        assert_eq!(model_spec("turbo").filename, "ggml-large-v3-turbo.bin");
        assert_eq!(model_spec("small").filename, "ggml-small.bin");
        assert_eq!(model_spec("base").filename, "ggml-base.bin");
    }
}
