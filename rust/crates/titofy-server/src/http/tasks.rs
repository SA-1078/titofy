// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Endpoints de tareas en segundo plano: transcripción, alineado y consulta de estado.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::defaults::{default_base, default_es, default_small};
use super::prune::{prune_finished, MAX_FINISHED_ENTRIES};
use super::state::{AppState, ServerTask};
use titofy_core::whisper::align::align_lyrics_text;
use titofy_core::whisper::TranscriptionConfig;

static TASK_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Deserialize)]
pub(super) struct TranscribeHttpReq {
    audio_path: String,
    #[serde(default = "default_small")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
    #[serde(default)]
    word_mode: bool,
}

pub(super) async fn start_transcribe(
    State(st): State<AppState>,
    Json(req): Json<TranscribeHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !Path::new(&req.audio_path).exists() {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Audio no encontrado" }))));
    }
    let tid = format!("tr-{:06}", TASK_SEQ.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut g) = st.tasks.lock() {
        prune_finished(&mut g, MAX_FINISHED_ENTRIES, |t| t.status == "queued" || t.status == "running");
        g.insert(
            tid.clone(),
            ServerTask {
                task_id: tid.clone(),
                task_type: "transcribe".into(),
                status: "queued".into(),
                progress: 0,
                result: None,
                error: None,
            },
        );
    }

    let st_bg = st.clone();
    let tid_bg = tid.clone();
    tokio::spawn(async move {
        st_bg.update_task(&tid_bg, |t| {
            t.status = "running".into();
            t.progress = 5;
        });
        let out = req
            .output_path
            .map(PathBuf::from)
            .unwrap_or_else(|| default_lrc_out(&req.audio_path, &st_bg.cache_dirs));
        let out_c = out.clone();
        let w = Arc::clone(&st_bg.whisper);
        let st_prog = st_bg.clone();
        let tid_prog = tid_bg.clone();
        let res = tokio::task::spawn_blocking(move || {
            let cfg = TranscriptionConfig { word_mode: req.word_mode, ..Default::default() };
            w.transcribe_audio(Path::new(&req.audio_path), Some(&out_c), &req.model, &req.language, &cfg, move |p| {
                st_prog.update_task(&tid_prog, |t| t.progress = task_progress(p));
            })
        })
        .await;
        match res {
            Ok(Ok(_)) => st_bg.update_task(&tid_bg, |t| {
                t.status = "done".into();
                t.progress = 100;
                t.result = Some(json!({ "output_path": out.to_string_lossy() }));
            }),
            Ok(Err(e)) => st_bg.update_task(&tid_bg, |t| {
                t.status = "error".into();
                t.error = Some(e.to_string());
            }),
            Err(e) => st_bg.update_task(&tid_bg, |t| {
                t.status = "error".into();
                t.error = Some(e.to_string());
            }),
        }
    });

    Ok(Json(json!({ "task_id": tid, "status": "queued" })))
}

#[derive(Deserialize)]
pub(super) struct AlignHttpReq {
    audio_path: String,
    lyrics_text: String,
    #[serde(default = "default_base")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
}

pub(super) async fn start_align(
    State(st): State<AppState>,
    Json(req): Json<AlignHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !Path::new(&req.audio_path).exists() {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Audio no encontrado" }))));
    }
    let tid = format!("al-{:06}", TASK_SEQ.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut g) = st.tasks.lock() {
        prune_finished(&mut g, MAX_FINISHED_ENTRIES, |t| t.status == "queued" || t.status == "running");
        g.insert(
            tid.clone(),
            ServerTask {
                task_id: tid.clone(),
                task_type: "align".into(),
                status: "queued".into(),
                progress: 0,
                result: None,
                error: None,
            },
        );
    }

    let st_bg = st.clone();
    let tid_bg = tid.clone();
    tokio::spawn(async move {
        st_bg.update_task(&tid_bg, |t| {
            t.status = "running".into();
            t.progress = 5;
        });
        let out = req
            .output_path
            .map(PathBuf::from)
            .unwrap_or_else(|| default_lrc_out(&req.audio_path, &st_bg.cache_dirs));
        let out_c = out.clone();
        let w = Arc::clone(&st_bg.whisper);
        let st_prog = st_bg.clone();
        let tid_prog = tid_bg.clone();
        let res = tokio::task::spawn_blocking(move || {
            align_lyrics_text(&w, Path::new(&req.audio_path), &req.lyrics_text, Some(&out_c), &req.model, &req.language, move |p| {
                st_prog.update_task(&tid_prog, |t| t.progress = task_progress(p));
            })
        })
        .await;
        match res {
            Ok(Ok(_)) => st_bg.update_task(&tid_bg, |t| {
                t.status = "done".into();
                t.progress = 100;
                t.result = Some(json!({ "output_path": out.to_string_lossy() }));
            }),
            Ok(Err(e)) => st_bg.update_task(&tid_bg, |t| {
                t.status = "error".into();
                t.error = Some(e.to_string());
            }),
            Err(e) => st_bg.update_task(&tid_bg, |t| {
                t.status = "error".into();
                t.error = Some(e.to_string());
            }),
        }
    });

    Ok(Json(json!({ "task_id": tid, "status": "queued" })))
}

pub(super) async fn task_status(
    State(st): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let rec = st.tasks.lock().ok().and_then(|g| g.get(&id).cloned());
    match rec {
        Some(t) => Ok(Json(serde_json::to_value(t).unwrap_or(Value::Null))),
        None => Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Tarea no encontrada" })))),
    }
}

pub(super) async fn list_tasks(State(st): State<AppState>) -> Json<Value> {
    let list: Vec<ServerTask> = st.tasks.lock().map(|g| g.values().cloned().collect()).unwrap_or_default();
    Json(serde_json::to_value(list).unwrap_or(json!([])))
}

/// Progreso de la tarea (10..=98) a partir del porcentaje de whisper, acotado a 0..=100.
pub(super) fn task_progress(p: i32) -> i32 {
    10 + (p.clamp(0, 100) * 88) / 100
}

fn default_lrc_out(audio_path: &str, cache_dirs: &[PathBuf]) -> PathBuf {
    cache_dirs
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("lrc"))
        .join(titofy_core::providers::lrc_cache_file_name(Path::new(audio_path)))
}
