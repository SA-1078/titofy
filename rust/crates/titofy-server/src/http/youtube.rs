// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Endpoints de YouTube: metadatos de playlist, stream de audio y descarga.

use std::path::PathBuf;

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use super::state::AppState;
use titofy_core::youtube::{
    download_youtube_audio_track, extract_youtube_metadata, get_youtube_audio_stream_url,
    search_youtube_tracks, DEFAULT_SEARCH_RESULTS,
};

#[derive(Deserialize)]
pub(super) struct YtPlaylistReq { url: String }
#[derive(Deserialize)]
pub(super) struct YtSearchReq { query: String, limit: Option<usize> }
#[derive(Deserialize)]
pub(super) struct YtStreamReq { video_id: String }
#[derive(Deserialize)]
pub(super) struct YtDownloadReq { video_id: String, title: Option<String>, artist: Option<String>, target_folder: Option<String> }

pub(super) async fn youtube_playlist(State(st): State<AppState>, Json(req): Json<YtPlaylistReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    extract_youtube_metadata(&st.http, &req.url)
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

/// Busca canciones en YouTube por texto libre (solo metadatos).
pub(super) async fn youtube_search(Json(req): Json<YtSearchReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    search_youtube_tracks(&req.query, req.limit.unwrap_or(DEFAULT_SEARCH_RESULTS))
        .await
        .map(|tracks| Json(json!({ "success": true, "query": req.query.trim(), "tracks": tracks })))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

pub(super) async fn youtube_stream(Json(req): Json<YtStreamReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    get_youtube_audio_stream_url(&req.video_id)
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

pub(super) async fn youtube_download(Json(req): Json<YtDownloadReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let folder = req.target_folder.map(PathBuf::from);
    download_youtube_audio_track(&req.video_id, req.title.as_deref(), req.artist.as_deref(), folder.as_deref())
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}
