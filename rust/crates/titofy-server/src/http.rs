// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Servidor HTTP Axum compatible con el antiguo `backend/api_server.py` en `127.0.0.1:8642`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use titofy_core::models::LyricData;
use titofy_core::postprocess::{parse_lrc_file, postprocess_segments, segments_to_lrc};
use titofy_core::providers::build_http_client;
use titofy_core::resolver::{LyricsResolver, ResolveMode, ResolveRequest};
use titofy_core::whisper::align::align_lyrics_text;
use titofy_core::whisper::{
    canonical_model_id, download_model, is_model_downloaded, list_models, models_dir,
    TranscriptionConfig, WhisperManager,
};
use titofy_core::youtube::{
    download_youtube_audio_track, extract_youtube_metadata, get_youtube_audio_stream_url,
};
use titofy_core::{active_gpu_backend, list_gpu_devices, VERSION};

static TASK_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
pub struct ServerTask {
    pub task_id: String,
    pub task_type: String,
    pub status: String,
    pub progress: i32,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadState {
    pub status: String,
    pub progress: f32,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub whisper: Arc<WhisperManager>,
    pub http: Client,
    pub dl_http: Client,
    pub cache_dirs: Vec<PathBuf>,
    pub tasks: Arc<Mutex<HashMap<String, ServerTask>>>,
    pub downloads: Arc<Mutex<HashMap<String, DownloadState>>>,
}

impl AppState {
    pub fn new(cache_dirs: Vec<PathBuf>) -> Self {
        Self {
            whisper: Arc::new(WhisperManager::new()),
            http: build_http_client(12),
            dl_http: build_http_client(900),
            cache_dirs,
            tasks: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn update_task(&self, id: &str, f: impl FnOnce(&mut ServerTask)) {
        if let Ok(mut g) = self.tasks.lock() {
            if let Some(t) = g.get_mut(id) {
                f(t);
            }
        }
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/models", get(models))
        .route("/models/preload", post(preload_model))
        .route("/models/status/{model}", get(model_status))
        .route("/lyrics/resolve", post(resolve_lyrics))
        .route("/transcribe", post(start_transcribe))
        .route("/align", post(start_align))
        .route("/status/{task_id}", get(task_status))
        .route("/tasks", get(list_tasks))
        .route("/postprocess", post(postprocess_lrc))
        .route("/youtube/playlist", post(youtube_playlist))
        .route("/youtube/stream", post(youtube_stream))
        .route("/youtube/download", post(youtube_download))
        .route("/shutdown", post(shutdown))
        .with_state(state)
}

pub async fn run_server(host: &str, port: u16, cache_dirs: Vec<PathBuf>) -> Result<()> {
    let state = AppState::new(cache_dirs);
    let app = build_router(state);
    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("Titofy Rust Server v{VERSION} ({}) escuchando en http://{addr}", active_gpu_backend());
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health(State(st): State<AppState>) -> Json<Value> {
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
        .map(|d| json!({ "id": d.id, "name": d.name, "vram_total_mb": d.vram_total_bytes / (1024 * 1024) }))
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

async fn models(State(st): State<AppState>) -> Json<Value> {
    let loaded: Vec<String> = st.whisper.loaded_model_id().into_iter().collect();
    Json(json!({ "models": list_models(), "loaded": loaded }))
}

#[derive(Deserialize)]
struct PreloadReq {
    #[serde(default = "default_small")]
    model: String,
}

async fn preload_model(State(st): State<AppState>, Json(req): Json<PreloadReq>) -> Json<Value> {
    let canon = canonical_model_id(&req.model).to_string();
    if is_model_downloaded(&canon) && st.whisper.loaded_model_id().as_deref() == Some(&canon) {
        return Json(json!({ "status": "ready", "model": canon, "downloaded": true }));
    }
    if let Ok(mut g) = st.downloads.lock() {
        if g.get(&canon).is_some_and(|d| d.status == "downloading") {
            return Json(json!({ "status": "downloading", "model": canon, "downloaded": false }));
        }
        g.insert(
            canon.clone(),
            DownloadState { status: "downloading".into(), progress: 0.0, error: None },
        );
    }

    let st_bg = st.clone();
    let m_bg = canon.clone();
    tokio::spawn(async move {
        let dl = download_model(&st_bg.dl_http, &m_bg, |p| {
            if let Ok(mut g) = st_bg.downloads.lock() {
                if let Some(d) = g.get_mut(&m_bg) {
                    d.progress = p.percent;
                }
            }
        })
        .await;
        let final_st = match dl {
            Ok(_) => {
                let w = Arc::clone(&st_bg.whisper);
                let m2 = m_bg.clone();
                match tokio::task::spawn_blocking(move || w.get_or_load(&m2)).await {
                    Ok(Ok(_)) => DownloadState { status: "ready".into(), progress: 100.0, error: None },
                    Ok(Err(e)) => DownloadState { status: "error".into(), progress: 0.0, error: Some(e.to_string()) },
                    Err(e) => DownloadState { status: "error".into(), progress: 0.0, error: Some(e.to_string()) },
                }
            }
            Err(e) => DownloadState { status: "error".into(), progress: 0.0, error: Some(e.to_string()) },
        };
        if let Ok(mut g) = st_bg.downloads.lock() {
            g.insert(m_bg, final_st);
        }
    });

    Json(json!({ "status": "downloading", "model": canon, "downloaded": false }))
}

async fn model_status(State(st): State<AppState>, AxumPath(model): AxumPath<String>) -> Json<Value> {
    let canon = canonical_model_id(&model);
    if let Ok(g) = st.downloads.lock() {
        if let Some(d) = g.get(canon) {
            if d.status == "downloading" || d.status == "error" {
                return Json(json!({ "model": canon, "status": d.status, "progress": d.progress, "error": d.error }));
            }
        }
    }
    if is_model_downloaded(canon) {
        return Json(json!({ "model": canon, "status": "ready", "progress": 100.0, "error": Value::Null }));
    }
    Json(json!({ "model": canon, "status": "not_downloaded", "progress": 0.0, "error": Value::Null }))
}

#[derive(Deserialize)]
struct ResolveHttpReq {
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

async fn resolve_lyrics(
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
struct TranscribeHttpReq {
    audio_path: String,
    #[serde(default = "default_small")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
    #[serde(default)]
    word_mode: bool,
}

async fn start_transcribe(
    State(st): State<AppState>,
    Json(req): Json<TranscribeHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !Path::new(&req.audio_path).exists() {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Audio no encontrado" }))));
    }
    let tid = format!("tr-{:06}", TASK_SEQ.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut g) = st.tasks.lock() {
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
                st_prog.update_task(&tid_prog, |t| t.progress = (10 + (p * 88) / 100).min(98));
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
struct AlignHttpReq {
    audio_path: String,
    lyrics_text: String,
    #[serde(default = "default_base")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
}

async fn start_align(
    State(st): State<AppState>,
    Json(req): Json<AlignHttpReq>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !Path::new(&req.audio_path).exists() {
        return Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Audio no encontrado" }))));
    }
    let tid = format!("al-{:06}", TASK_SEQ.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut g) = st.tasks.lock() {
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
                st_prog.update_task(&tid_prog, |t| t.progress = (10 + (p * 88) / 100).min(98));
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

async fn task_status(
    State(st): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let rec = st.tasks.lock().ok().and_then(|g| g.get(&id).cloned());
    match rec {
        Some(t) => Ok(Json(serde_json::to_value(t).unwrap_or(Value::Null))),
        None => Err((StatusCode::NOT_FOUND, Json(json!({ "detail": "Tarea no encontrada" })))),
    }
}

async fn list_tasks(State(st): State<AppState>) -> Json<Value> {
    let list: Vec<ServerTask> = st.tasks.lock().map(|g| g.values().cloned().collect()).unwrap_or_default();
    Json(serde_json::to_value(list).unwrap_or(json!([])))
}

#[derive(Deserialize)]
struct PostprocessHttpReq {
    lrc_path: String,
    #[serde(default = "default_thresh")]
    threshold: i32,
    output_path: Option<String>,
}

async fn postprocess_lrc(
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

#[derive(Deserialize)]
struct YtPlaylistReq { url: String }
#[derive(Deserialize)]
struct YtStreamReq { video_id: String }
#[derive(Deserialize)]
struct YtDownloadReq { video_id: String, title: Option<String>, artist: Option<String>, target_folder: Option<String> }

async fn youtube_playlist(State(st): State<AppState>, Json(req): Json<YtPlaylistReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    extract_youtube_metadata(&st.http, &req.url)
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

async fn youtube_stream(Json(req): Json<YtStreamReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    get_youtube_audio_stream_url(&req.video_id)
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

async fn youtube_download(Json(req): Json<YtDownloadReq>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let folder = req.target_folder.map(PathBuf::from);
    download_youtube_audio_track(&req.video_id, req.title.as_deref(), req.artist.as_deref(), folder.as_deref())
        .await
        .map(|d| Json(serde_json::to_value(d).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

async fn shutdown() -> Json<Value> {
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        std::process::exit(0);
    });
    Json(json!({ "status": "shutting_down" }))
}

fn default_lrc_out(audio_path: &str, cache_dirs: &[PathBuf]) -> PathBuf {
    let stem = Path::new(audio_path).file_stem().and_then(|s| s.to_str()).unwrap_or("track");
    cache_dirs
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("lrc"))
        .join(format!("{stem}.lrc"))
}

fn lyric_to_json(data: &LyricData) -> Value {
    let lines: Vec<Value> = data
        .lines
        .iter()
        .map(|l| json!({ "text": l.text, "start": l.start, "time": l.start.unwrap_or(0.0), "end": l.end }))
        .collect();
    json!({
        "title": data.title,
        "artist": data.artist,
        "duration": data.duration,
        "language": data.language,
        "source": data.source.as_str(),
        "lines": lines,
        "plain_lyrics": data.plain_lyrics.clone().unwrap_or_else(|| data.get_plain_text()),
        "album": data.album,
        "provider": data.provider,
        "is_synced": data.is_synced(),
        "raw_lrc": data.to_lrc(),
    })
}

fn default_auto() -> String { "auto".into() }
fn default_small() -> String { "small".into() }
fn default_base() -> String { "base".into() }
fn default_es() -> String { "es".into() }
fn default_thresh() -> i32 { 85 }
