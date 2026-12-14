// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Funciones FFI de sistema: liberación de cadenas, inicialización, salud, modelos y tareas.

use std::ffi::{c_char, CString};
use std::path::PathBuf;

use anyhow::anyhow;
use serde_json::{json, Value};

use crate::common::{ffi_wrap, read_c_str};
use crate::runtime::EngineRuntime;
use titofy_core::whisper::{list_models, models_dir};
use titofy_core::{active_gpu_backend, list_gpu_devices, VERSION};

/// Libera una cadena JSON devuelta por cualquier función `titofy_*`.
#[no_mangle]
pub extern "C" fn titofy_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

/// Inicializa el runtime nativo y configura los directorios de caché `.lrc`.
#[no_mangle]
pub extern "C" fn titofy_init(cache_dirs_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let rt = EngineRuntime::global();
        if !cache_dirs_json.is_null() {
            let raw = read_c_str(cache_dirs_json)?;
            // Un JSON invÃ¡lido es un error explÃ­cito, no un `ok` silencioso.
            let paths = serde_json::from_str::<Vec<String>>(&raw)
                .map_err(|e| anyhow!("cache_dirs_json invÃ¡lido en titofy_init: {e}"))?;
            let dirs: Vec<PathBuf> = paths
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .collect();
            if !dirs.is_empty() {
                rt.set_cache_dirs(dirs);
            }
        }
        Ok(json!({
            "version": VERSION,
            "gpu_backend": active_gpu_backend(),
            "models_dir": models_dir().to_string_lossy(),
        }))
    })
}

/// Estado de salud del motor nativo, GPUs detectadas, modelos en RAM y tareas activas.
#[no_mangle]
pub extern "C" fn titofy_health() -> *mut c_char {
    ffi_wrap(|| {
        let rt = EngineRuntime::global();
        let loaded = rt
            .whisper
            .loaded_model_id()
            .into_iter()
            .collect::<Vec<_>>();
        let (active_tasks, total_tasks) = rt
            .tasks
            .lock()
            .map(|g| {
                let active = g
                    .values()
                    .filter(|t| t.status == "queued" || t.status == "running")
                    .count();
                (active, g.len())
            })
            .unwrap_or((0, 0));

        let gpus: Vec<Value> = list_gpu_devices()
            .into_iter()
            .map(|d| {
                json!({
                    "id": d.id,
                    "name": d.name,
                    "vram_free_mb": d.vram_free_bytes / (1024 * 1024),
                    "vram_total_mb": d.vram_total_bytes / (1024 * 1024),
                })
            })
            .collect();

        Ok(json!({
            "status": "ok",
            "engine": "rust_native",
            "version": VERSION,
            "gpu_backend": active_gpu_backend(),
            "gpu_devices": gpus,
            "models_dir": models_dir().to_string_lossy(),
            "models_loaded": loaded,
            "active_tasks": active_tasks,
            "total_tasks": total_tasks,
        }))
    })
}

/// Lista los 3 modelos oficiales GGML FP16 y su estado de descarga.
#[no_mangle]
pub extern "C" fn titofy_list_models() -> *mut c_char {
    ffi_wrap(|| {
        let rt = EngineRuntime::global();
        let models = list_models();
        let loaded = rt
            .whisper
            .loaded_model_id()
            .into_iter()
            .collect::<Vec<_>>();
        Ok(json!({
            "models": models,
            "loaded": loaded,
        }))
    })
}

/// Consulta el estado y progreso real (`0..100`) de una tarea de IA en curso.
#[no_mangle]
pub extern "C" fn titofy_task_status(task_id_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let task_id = read_c_str(task_id_ptr)?;
        let rt = EngineRuntime::global();
        let guard = rt.lock_tasks();
        let rec = guard
            .get(&task_id)
            .cloned()
            .ok_or_else(|| anyhow!("Tarea no encontrada: {task_id}"))?;
        Ok(serde_json::to_value(rec)?)
    })
}
