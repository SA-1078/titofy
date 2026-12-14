// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Funciones FFI de gestión de modelos Whisper: precarga/descarga y estado.

use std::ffi::c_char;
use std::sync::Arc;

use serde_json::{json, Value};

use crate::common::{ffi_wrap, read_c_str};
use crate::runtime::{prune_finished, EngineRuntime, ModelDownloadState, MAX_FINISHED_ENTRIES};
use titofy_core::whisper::{canonical_model_id, download_model, is_model_downloaded};

/// Inicia la descarga asíncrona de un modelo GGML FP16 y lo precarga en memoria.
#[no_mangle]
pub extern "C" fn titofy_preload_model(model_id_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw_id = read_c_str(model_id_ptr)?;
        let canon = canonical_model_id(&raw_id).to_string();
        let rt = EngineRuntime::global();

        if is_model_downloaded(&canon) && rt.whisper.loaded_model_id().as_deref() == Some(&canon) {
            return Ok(json!({ "status": "ready", "model": canon, "downloaded": true }));
        }

        // Comprobación e inserción en UNA sola sección crítica: dos llamadas
        // simultáneas no pueden lanzar dos descargas del mismo modelo.
        if let Err(progress) = try_begin_download(rt, &canon) {
            return Ok(json!({
                "status": "downloading",
                "model": canon,
                "downloaded": false,
                "progress": progress,
            }));
        }

        let model_clone = canon.clone();
        rt.rt.spawn(async move {
            let rt = EngineRuntime::global();
            let dl_res = download_model(&rt.download_http, &model_clone, |p| {
                if let Ok(mut guard) = rt.model_downloads.lock() {
                    if let Some(st) = guard.get_mut(&model_clone) {
                        st.progress = p.percent;
                        st.downloaded_bytes = p.downloaded_bytes;
                        st.total_bytes = p.total_bytes;
                    }
                }
            })
            .await;

            match dl_res {
                Ok(_) => {
                    let whisper = Arc::clone(&rt.whisper);
                    let m = model_clone.clone();
                    let load_res = tokio::task::spawn_blocking(move || whisper.get_or_load(&m)).await;
                    let final_state = match load_res {
                        Ok(Ok(_)) => ModelDownloadState {
                            status: "ready".to_string(),
                            progress: 100.0,
                            downloaded_bytes: 0,
                            total_bytes: 0,
                            error: None,
                        },
                        Ok(Err(e)) => ModelDownloadState {
                            status: "error".to_string(),
                            progress: 0.0,
                            downloaded_bytes: 0,
                            total_bytes: 0,
                            error: Some(e.to_string()),
                        },
                        Err(e) => ModelDownloadState {
                            status: "error".to_string(),
                            progress: 0.0,
                            downloaded_bytes: 0,
                            total_bytes: 0,
                            error: Some(e.to_string()),
                        },
                    };
                    if let Ok(mut guard) = rt.model_downloads.lock() {
                        guard.insert(model_clone, final_state);
                    }
                }
                Err(e) => {
                    if let Ok(mut guard) = rt.model_downloads.lock() {
                        guard.insert(
                            model_clone,
                            ModelDownloadState {
                                status: "error".to_string(),
                                progress: 0.0,
                                downloaded_bytes: 0,
                                total_bytes: 0,
                                error: Some(e.to_string()),
                            },
                        );
                    }
                }
            }
        });

        Ok(json!({ "status": "downloading", "model": canon, "downloaded": false }))
    })
}

/// Marca el modelo como "descargando" si no lo estaba ya, de forma atómica.
/// Devuelve `Err(progreso)` cuando ya hay una descarga en curso.
pub(crate) fn try_begin_download(rt: &EngineRuntime, model: &str) -> Result<(), f32> {
    let mut guard = rt
        .model_downloads
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(st) = guard.get(model) {
        if st.status == "downloading" {
            return Err(st.progress);
        }
    }
    prune_finished(&mut guard, MAX_FINISHED_ENTRIES, |d| d.status == "downloading");
    guard.insert(
        model.to_string(),
        ModelDownloadState {
            status: "downloading".to_string(),
            progress: 0.0,
            downloaded_bytes: 0,
            total_bytes: 0,
            error: None,
        },
    );
    Ok(())
}

/// Consulta el estado y porcentaje real de descarga de un modelo GGML FP16.
#[no_mangle]
pub extern "C" fn titofy_model_status(model_id_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw_id = read_c_str(model_id_ptr)?;
        let canon = canonical_model_id(&raw_id);
        let rt = EngineRuntime::global();

        if let Ok(guard) = rt.model_downloads.lock() {
            if let Some(st) = guard.get(canon) {
                if st.status == "downloading" || st.status == "error" {
                    return Ok(json!({
                        "model": canon,
                        "status": st.status,
                        "progress": st.progress,
                        "downloaded_bytes": st.downloaded_bytes,
                        "total_bytes": st.total_bytes,
                        "error": st.error,
                    }));
                }
            }
        }

        if is_model_downloaded(canon) {
            return Ok(json!({
                "model": canon,
                "status": "ready",
                "progress": 100.0,
                "error": Value::Null,
            }));
        }

        Ok(json!({
            "model": canon,
            "status": "not_downloaded",
            "progress": 0.0,
            "error": Value::Null,
        }))
    })
}
