// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Gestión del modelo Whisper residente en memoria (carga GPU con fallback a CPU).

use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use whisper_rs::{WhisperContext, WhisperContextParameters};

use crate::active_gpu_backend;
use crate::whisper::models::{
    canonical_model_id, get_best_available_model, is_model_downloaded, model_file_path,
};

struct LoadedModel {
    id: String,
    used_gpu: bool,
    ctx: Arc<WhisperContext>,
}

/// Gestor thread-safe que mantiene como máximo 1 modelo Whisper cargado en RAM/VRAM.
#[derive(Default)]
pub struct WhisperManager {
    loaded: Mutex<Option<LoadedModel>>,
}

impl WhisperManager {
    pub fn new() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }

    /// Devuelve el identificador del modelo actualmente residente en memoria, si hay alguno.
    pub fn loaded_model_id(&self) -> Option<String> {
        self.loaded
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|m| m.id.clone()))
    }

    /// Libera explícitamente el modelo residente en RAM/VRAM.
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    /// Carga (o reutiliza desde caché en RAM) el modelo GGML FP16 indicado.
    pub fn get_or_load(&self, requested_model: &str) -> Result<(Arc<WhisperContext>, String, bool)> {
        let effective = get_best_available_model(requested_model);
        let canon = canonical_model_id(effective);

        {
            let guard = self.loaded.lock().map_err(|_| anyhow::anyhow!("Mutex envenenado"))?;
            if let Some(ref loaded) = *guard {
                if loaded.id == canon {
                    return Ok((Arc::clone(&loaded.ctx), loaded.id.clone(), loaded.used_gpu));
                }
            }
        }

        if !is_model_downloaded(canon) {
            bail!(
                "El modelo Whisper '{}' no está descargado todavía. Descárgalo desde Ajustes o IA Studio.",
                canon
            );
        }

        let path = model_file_path(canon);
        let path_str = path.to_string_lossy().into_owned();

        // Liberar modelo previo antes de reservar nueva VRAM/RAM
        self.unload();

        let want_gpu = active_gpu_backend() != "cpu";
        let (ctx, used_gpu) = if want_gpu {
            let mut gpu_params = WhisperContextParameters::default();
            gpu_params.use_gpu(true);
            // `flash_attn` es incompatible con DTW (whisper.cpp desactivaría DTW), pero aquí
            // DTW no se usa (`dtw_parameters` queda en `None`; los tiempos de palabra salen
            // de los timestamps de token + clamp al segmento), así que no hay conflicto.
            // Si algún día se activa DTW, hay que poner `flash_attn(false)`.
            gpu_params.flash_attn(true);

            match WhisperContext::new_with_params(&path_str, gpu_params) {
                Ok(c) => {
                    log::info!("Modelo '{}' cargado en GPU ({})", canon, active_gpu_backend());
                    (c, true)
                }
                Err(gpu_err) => {
                    log::warn!(
                        "Falló carga de '{}' en GPU ({gpu_err}). Conmutando a CPU...",
                        canon
                    );
                    let mut cpu_params = WhisperContextParameters::default();
                    cpu_params.use_gpu(false);
                    let c = WhisperContext::new_with_params(&path_str, cpu_params)
                        .with_context(|| format!("No se pudo cargar modelo '{}' en CPU", canon))?;
                    (c, false)
                }
            }
        } else {
            let mut cpu_params = WhisperContextParameters::default();
            cpu_params.use_gpu(false);
            let c = WhisperContext::new_with_params(&path_str, cpu_params)
                .with_context(|| format!("No se pudo cargar modelo '{}' en CPU", canon))?;
            (c, false)
        };

        let arc_ctx = Arc::new(ctx);
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = Some(LoadedModel {
                id: canon.to_string(),
                used_gpu,
                ctx: Arc::clone(&arc_ctx),
            });
        }

        Ok((arc_ctx, canon.to_string(), used_gpu))
    }
}
