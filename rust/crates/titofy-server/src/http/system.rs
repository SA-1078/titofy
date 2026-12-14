// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Endpoints de sistema: salud, modelos Whisper y apagado.

use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::defaults::default_small;
use super::prune::{prune_finished, MAX_FINISHED_ENTRIES};
use super::state::{AppState, DownloadState};
use titofy_core::whisper::{
    canonical_model_id, download_model, is_model_downloaded, list_models, models_dir,
};
use titofy_core::{active_gpu_backend, list_gpu_devices, VERSION};

pub(super) async fn health(State(st): State<AppState>) -> Json<Value> {
    let loaded: Vec<String> = st.whisper.loaded_model_id().into_iter().collect();
    let (active, total) = st
        .tasks
        .lock()
        .map(|g| {
            let a = g.values().filter(|t| t.status == "queued" || t.status == "running").count();
            (a, g.len())
        })
        .unwrap_or((0, 0));
    let gpus: Vec<Value> = list_gpu_devices()
        .into_iter()
        .map(|d| json!({
                "id": d.id,
                "name": d.name,
                "vram_free_mb": d.vram_free_bytes / (1024 * 1024),
                "vram_total_mb": d.vram_total_bytes / (1024 * 1024),
            }))
        .collect();
    Json(json!({
        "status": "ok",
        "engine": "rust_server",
        "version": VERSION,
        "gpu_backend": active_gpu_backend(),
        "gpu_devices": gpus,
        "models_dir": models_dir().to_string_lossy(),
        "models_loaded": loaded,
        "active_tasks": active,
        "total_tasks": total,
    }))
}

pub(super) async fn models(State(st): State<AppState>) -> Json<Value> {
    let loaded: Vec<String> = st.whisper.loaded_model_id().into_iter().collect();
    Json(json!({ "models": list_models(), "loaded": loaded }))
}

#[derive(Deserialize)]
pub(super) struct PreloadReq {
    #[serde(default = "default_small")]
    model: String,
}

pub(super) async fn preload_model(State(st): State<AppState>, Json(req): Json<PreloadReq>) -> Json<Value> {
    let canon = canonical_model_id(&req.model).to_string();
    if is_model_downloaded(&canon) && st.whisper.loaded_model_id().as_deref() == Some(&canon) {
        return Json(json!({ "status": "ready", "model": canon, "downloaded": true }));
    }
    if let Ok(mut g) = st.downloads.lock() {
        if g.get(&canon).is_some_and(|d| d.status == "downloading") {
            return Json(json!({ "status": "downloading", "model": canon, "downloaded": false }));
        }
        prune_finished(&mut g, MAX_FINISHED_ENTRIES, |d| d.status == "downloading");
        g.insert(canon.clone(), DownloadState::new("downloading", 0.0, None));
    }

    let st_bg = st.clone();
    let m_bg = canon.clone();
    tokio::spawn(async move {
        let dl = download_model(&st_bg.dl_http, &m_bg, |p| {
            if let Ok(mut g) = st_bg.downloads.lock() {
                if let Some(d) = g.get_mut(&m_bg) {
                    d.progress = p.percent.clamp(0.0, 100.0);
                    d.downloaded_bytes = p.downloaded_bytes;
                    d.total_bytes = p.total_bytes;
                }
            }
        })
        .await;
        let final_st = match dl {
            Ok(_) => {
                let w = Arc::clone(&st_bg.whisper);
                let m2 = m_bg.clone();
                match tokio::task::spawn_blocking(move || w.get_or_load(&m2)).await {
                    Ok(Ok(_)) => DownloadState::new("ready", 100.0, None),
                    Ok(Err(e)) => DownloadState::new("error", 0.0, Some(e.to_string())),
                    Err(e) => DownloadState::new("error", 0.0, Some(e.to_string())),
                }
            }
            Err(e) => DownloadState::new("error", 0.0, Some(e.to_string())),
        };
        if let Ok(mut g) = st_bg.downloads.lock() {
            g.insert(m_bg, final_st);
        }
    });

    Json(json!({ "status": "downloading", "model": canon, "downloaded": false }))
}

pub(super) async fn model_status(State(st): State<AppState>, AxumPath(model): AxumPath<String>) -> Json<Value> {
    let canon = canonical_model_id(&model);
    if let Ok(g) = st.downloads.lock() {
        if let Some(d) = g.get(canon) {
            if d.status == "downloading" || d.status == "error" {
                return Json(json!({
                    "model": canon,
                    "status": d.status,
                    "progress": d.progress,
                    "downloaded_bytes": d.downloaded_bytes,
                    "total_bytes": d.total_bytes,
                    "error": d.error,
                }));
            }
        }
    }
    if is_model_downloaded(canon) {
        return Json(json!({ "model": canon, "status": "ready", "progress": 100.0, "error": Value::Null }));
    }
    Json(json!({ "model": canon, "status": "not_downloaded", "progress": 0.0, "error": Value::Null }))
}

pub(super) async fn shutdown() -> Json<Value> {
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        std::process::exit(0);
    });
    Json(json!({ "status": "shutting_down" }))
}
