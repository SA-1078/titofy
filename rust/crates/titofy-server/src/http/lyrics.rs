// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Endpoints de letras: resolución híbrida y post-procesado de `.lrc`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::defaults::{default_auto, default_small, default_thresh};
use super::state::AppState;
use titofy_core::models::LyricData;
use titofy_core::postprocess::{parse_lrc_file, postprocess_segments, segments_to_lrc};
use titofy_core::resolver::{LyricsResolver, ResolveMode, ResolveRequest};

#[derive(Deserialize)]
pub(super) struct ResolveHttpReq {
    artist: Option<String>,
    title: Option<String>,
    duration: Option<f64>,
    audio_path: Option<String>,
    #[serde(default = "default_auto")]
    mode: String,
    #[serde(default = "default_small")]
    model: String,
    #[serde(default = "default_auto")]
    language: String,
    output_path: Option<String>,
    #[serde(default)]
    force: bool,
}

pub(super) async fn resolve_lyrics(
    State(st): State<AppState>,
    Json(req): Json<ResolveHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let resolver = LyricsResolver::new(Arc::clone(&st.whisper), st.cache_dirs.clone());
    let r = ResolveRequest {
        artist: req.artist,
        title: req.title,
        duration: req.duration,
        audio_path: req.audio_path.map(PathBuf::from),
        mode: ResolveMode::from_str_lossy(&req.mode),
        model_name: req.model,
        language: req.language,
        output_lrc: req.output_path.map(PathBuf::from),
        force: req.force,
    };
    match resolver.resolve(r).await {
        Ok(Some(data)) => Ok(Json(lyric_to_json(&data))),
        Ok(None) => Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "No se encontraron letras" })))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "detail": e.to_string() })))),
    }
}

#[derive(Deserialize)]
pub(super) struct PostprocessHttpReq {
    lrc_path: String,
    #[serde(default = "default_thresh")]
    threshold: i32,
    output_path: Option<String>,
}

pub(super) async fn postprocess_lrc(
    Json(req): Json<PostprocessHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let segs = parse_lrc_file(&req.lrc_path)
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "detail": e.to_string() }))))?;
    let orig = segs.len();
    let clean = postprocess_segments(&segs, req.threshold);
    let out = req.output_path.unwrap_or_else(|| req.lrc_path.clone());
    let title = Path::new(&req.lrc_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Desconocido");
    let content = segments_to_lrc(&clean, title, "Titofy — post-procesado Rust");
    std::fs::write(&out, content)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "detail": e.to_string() }))))?;
    Ok(Json(json!({ "output_path": out, "original_segments": orig, "clean_segments": clean.len() })))
}

/// Mismo contrato JSON que el FFI (palabras, metadata y redondeo incluidos).
fn lyric_to_json(data: &LyricData) -> Value {
    titofy_core::lyric_json::lyric_data_to_json(data)
}
