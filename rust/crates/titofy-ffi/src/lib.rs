// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Puente nativo C ABI (`dart:ffi`) entre Flutter Desktop y `titofy-core`.
//!
//! Todas las funciones devuelven una cadena UTF-8 JSON terminada en NUL con formato:
//! `{"ok": true, "data": ...}` o `{"ok": false, "error": "..."}`
//! que debe liberarse en Dart mediante `titofy_free_string`.

mod runtime;

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json, Value};

use titofy_core::audio::beats::analyze_audio_beats;
use titofy_core::metadata::read_audio_metadata;
use titofy_core::postprocess::{parse_lrc_file, postprocess_segments, segments_to_lrc};
use titofy_core::resolver::{LyricsResolver, ResolveMode, ResolveRequest};
use titofy_core::whisper::align::align_lyrics_text;
use titofy_core::whisper::{
    canonical_model_id, download_model, is_model_downloaded, list_models, models_dir,
    TranscriptionConfig,
};
use titofy_core::youtube::{
    download_youtube_audio_track, extract_youtube_metadata, get_youtube_audio_stream_url,
};
use titofy_core::{active_gpu_backend, list_gpu_devices, VERSION};

use crate::runtime::{lyric_data_to_flutter_json, EngineRuntime, ModelDownloadState, TaskRecord};

fn read_c_str(ptr: *const c_char) -> Result<String> {
    if ptr.is_null() {
        return Err(anyhow!("Puntero de cadena nulo recibido en FFI"));
    }
    let cstr = unsafe { CStr::from_ptr(ptr) };
    Ok(cstr.to_string_lossy().into_owned())
}

fn into_c_json(res: Result<Value>) -> *mut c_char {
    let payload = match res {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    };
    let serialized = payload.to_string().replace('\0', "");
    CString::new(serialized)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"CString error"}"#).unwrap())
        .into_raw()
}

fn ffi_wrap<F>(f: F) -> *mut c_char
where
    F: FnOnce() -> Result<Value>,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => into_c_json(res),
        Err(_) => into_c_json(Err(anyhow!("Pánico interno controlado en titofy-ffi"))),
    }
}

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
            if let Ok(paths) = serde_json::from_str::<Vec<String>>(&raw) {
                let dirs: Vec<PathBuf> = paths
                    .into_iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(PathBuf::from)
                    .collect();
                if !dirs.is_empty() {
                    rt.set_cache_dirs(dirs);
                }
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

        if let Ok(guard) = rt.model_downloads.lock() {
            if let Some(st) = guard.get(&canon) {
                if st.status == "downloading" {
                    return Ok(json!({
                        "status": "downloading",
                        "model": canon,
                        "downloaded": false,
                        "progress": st.progress,
                    }));
                }
            }
        }

        if let Ok(mut guard) = rt.model_downloads.lock() {
            guard.insert(
                canon.clone(),
                ModelDownloadState {
                    status: "downloading".to_string(),
                    progress: 0.0,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    error: None,
                },
            );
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

#[derive(Deserialize)]
struct FfiResolveReq {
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

fn default_auto() -> String {
    "auto".to_string()
}
fn default_small() -> String {
    "small".to_string()
}

/// Ejecuta el pipeline híbrido de 3 niveles para resolver letras.
#[no_mangle]
pub extern "C" fn titofy_resolve_lyrics(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let mut req: FfiResolveReq =
            serde_json::from_str(&raw).context("JSON inválido en titofy_resolve_lyrics")?;

        let rt = EngineRuntime::global();
        let mode = ResolveMode::from_str_lossy(&req.mode);

        // Auto-descarga de pistas youtube: si se pidió alineación o transcripción local
        if let Some(ref ap) = req.audio_path {
            if ap.starts_with("youtube:")
                && matches!(mode, ResolveMode::Hybrid | ResolveMode::OnlineAlign | ResolveMode::AiOnly)
            {
                let ap_clone = ap.clone();
                let t_clone = req.title.clone();
                let a_clone = req.artist.clone();
                if let Ok(dl) = rt.rt.block_on(download_youtube_audio_track(
                    &ap_clone,
                    t_clone.as_deref(),
                    a_clone.as_deref(),
                    None,
                )) {
                    req.audio_path = Some(dl.file_path);
                }
            }
        }

        let resolver = LyricsResolver::new(Arc::clone(&rt.whisper), rt.get_cache_dirs());
        let resolve_req = ResolveRequest {
            artist: req.artist,
            title: req.title,
            duration: req.duration,
            audio_path: req.audio_path.map(PathBuf::from),
            mode,
            model_name: req.model,
            language: req.language,
            output_lrc: req.output_path.map(PathBuf::from),
            force: req.force,
        };

        let result = rt.rt.block_on(resolver.resolve(resolve_req))?;
        match result {
            Some(data) => Ok(lyric_data_to_flutter_json(&data)),
            None => Err(anyhow!("No se encontraron letras para esta canción")),
        }
    })
}

#[derive(Deserialize)]
struct FfiTranscribeReq {
    audio_path: String,
    #[serde(default = "default_small")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
    #[serde(default)]
    word_mode: bool,
}

fn default_es() -> String {
    "es".to_string()
}

/// Lanza una transcripción Whisper en background y devuelve `task_id`.
#[no_mangle]
pub extern "C" fn titofy_start_transcribe(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiTranscribeReq =
            serde_json::from_str(&raw).context("JSON inválido en titofy_start_transcribe")?;

        let rt = EngineRuntime::global();
        let task_id = rt.next_task_id("tr");
        let rec = TaskRecord {
            task_id: task_id.clone(),
            task_type: "transcribe".to_string(),
            status: "queued".to_string(),
            progress: 0,
            result: None,
            error: None,
        };
        if let Ok(mut guard) = rt.tasks.lock() {
            guard.insert(task_id.clone(), rec);
        }

        let tid = task_id.clone();
        rt.rt.spawn(async move {
            let rt = EngineRuntime::global();
            rt.update_task(&tid, |t| {
                t.status = "running".to_string();
                t.progress = 5;
            });

            let mut audio_path = req.audio_path.clone();
            if audio_path.starts_with("youtube:") {
                if let Ok(dl) = download_youtube_audio_track(&audio_path, None, None, None).await {
                    audio_path = dl.file_path;
                }
            }

            let out_path = resolve_lrc_output_path(&audio_path, req.output_path.as_deref(), &rt.get_cache_dirs());
            let whisper = Arc::clone(&rt.whisper);
            let tid_prog = tid.clone();
            let model = req.model.clone();
            let lang = req.language.clone();
            let word_mode = req.word_mode;
            let out_clone = out_path.clone();

            let res = tokio::task::spawn_blocking(move || {
                let cfg = TranscriptionConfig {
                    word_mode,
                    ..Default::default()
                };
                whisper.transcribe_audio(
                    std::path::Path::new(&audio_path),
                    Some(&out_clone),
                    &model,
                    &lang,
                    &cfg,
                    move |pct| {
                        let mapped = (10 + (pct.clamp(0, 100) * 88) / 100).min(98);
                        EngineRuntime::global().update_task(&tid_prog, |t| t.progress = mapped);
                    },
                )
            })
            .await;

            match res {
                Ok(Ok(_)) => rt.update_task(&tid, |t| {
                    t.status = "done".to_string();
                    t.progress = 100;
                    t.result = Some(json!({ "output_path": out_path.to_string_lossy() }));
                }),
                Ok(Err(e)) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
                Err(e) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
            }
        });

        Ok(json!({ "task_id": task_id, "status": "queued" }))
    })
}

#[derive(Deserialize)]
struct FfiAlignReq {
    audio_path: String,
    lyrics_text: String,
    #[serde(default = "default_base")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
}

fn default_base() -> String {
    "base".to_string()
}

/// Lanza un Forced Alignment en background y devuelve `task_id`.
#[no_mangle]
pub extern "C" fn titofy_start_align(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiAlignReq =
            serde_json::from_str(&raw).context("JSON inválido en titofy_start_align")?;

        let rt = EngineRuntime::global();
        let task_id = rt.next_task_id("al");
        let rec = TaskRecord {
            task_id: task_id.clone(),
            task_type: "align".to_string(),
            status: "queued".to_string(),
            progress: 0,
            result: None,
            error: None,
        };
        if let Ok(mut guard) = rt.tasks.lock() {
            guard.insert(task_id.clone(), rec);
        }

        let tid = task_id.clone();
        rt.rt.spawn(async move {
            let rt = EngineRuntime::global();
            rt.update_task(&tid, |t| {
                t.status = "running".to_string();
                t.progress = 5;
            });

            let mut audio_path = req.audio_path.clone();
            if audio_path.starts_with("youtube:") {
                if let Ok(dl) = download_youtube_audio_track(&audio_path, None, None, None).await {
                    audio_path = dl.file_path;
                }
            }

            let out_path = resolve_lrc_output_path(&audio_path, req.output_path.as_deref(), &rt.get_cache_dirs());
            let whisper = Arc::clone(&rt.whisper);
            let tid_prog = tid.clone();
            let out_clone = out_path.clone();

            let res = tokio::task::spawn_blocking(move || {
                align_lyrics_text(
                    &whisper,
                    std::path::Path::new(&audio_path),
                    &req.lyrics_text,
                    Some(&out_clone),
                    &req.model,
                    &req.language,
                    move |pct| {
                        let mapped = (10 + (pct.clamp(0, 100) * 88) / 100).min(98);
                        EngineRuntime::global().update_task(&tid_prog, |t| t.progress = mapped);
                    },
                )
            })
            .await;

            match res {
                Ok(Ok(_)) => rt.update_task(&tid, |t| {
                    t.status = "done".to_string();
                    t.progress = 100;
                    t.result = Some(json!({ "output_path": out_path.to_string_lossy() }));
                }),
                Ok(Err(e)) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
                Err(e) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
            }
        });

        Ok(json!({ "task_id": task_id, "status": "queued" }))
    })
}

/// Consulta el estado y progreso real (`0..100`) de una tarea de IA en curso.
#[no_mangle]
pub extern "C" fn titofy_task_status(task_id_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let task_id = read_c_str(task_id_ptr)?;
        let rt = EngineRuntime::global();
        let guard = rt.tasks.lock().map_err(|_| anyhow!("Mutex error"))?;
        let rec = guard
            .get(&task_id)
            .cloned()
            .ok_or_else(|| anyhow!("Tarea no encontrada: {task_id}"))?;
        Ok(serde_json::to_value(rec)?)
    })
}

#[derive(Deserialize)]
struct FfiPostprocessReq {
    lrc_path: String,
    #[serde(default = "default_threshold")]
    threshold: i32,
    output_path: Option<String>,
}

fn default_threshold() -> i32 {
    85
}

/// Post-procesa un archivo `.lrc` existente eliminando alucinaciones y duplicados.
#[no_mangle]
pub extern "C" fn titofy_postprocess(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiPostprocessReq = serde_json::from_str(&raw)?;
        let segs = parse_lrc_file(&req.lrc_path)?;
        let orig_len = segs.len();
        let clean = postprocess_segments(&segs, req.threshold);
        let output = req.output_path.unwrap_or_else(|| req.lrc_path.clone());
        let title = PathBuf::from(&req.lrc_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Desconocido")
            .to_string();
        let content = segments_to_lrc(&clean, &title, "Titofy — post-procesado nativo Rust");
        std::fs::write(&output, content)?;
        Ok(json!({
            "output_path": output,
            "original_segments": orig_len,
            "clean_segments": clean.len(),
        }))
    })
}

/// Extrae metadatos de una playlist o vídeo de YouTube / YouTube Music.
#[no_mangle]
pub extern "C" fn titofy_youtube_playlist(url_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let url = read_c_str(url_ptr)?;
        let rt = EngineRuntime::global();
        let data = rt.rt.block_on(extract_youtube_metadata(&rt.http, &url))?;
        Ok(serde_json::to_value(data)?)
    })
}

/// Obtiene la URL CDN directa de audio para reproducción en streaming.
#[no_mangle]
pub extern "C" fn titofy_youtube_stream(video_id_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let video_id = read_c_str(video_id_ptr)?;
        let rt = EngineRuntime::global();
        let data = rt.rt.block_on(get_youtube_audio_stream_url(&video_id))?;
        Ok(serde_json::to_value(data)?)
    })
}

#[derive(Deserialize)]
struct FfiYtDownloadReq {
    video_id: String,
    title: Option<String>,
    artist: Option<String>,
    target_folder: Option<String>,
}

/// Descarga el audio de una pista de YouTube a la carpeta local usando `yt-dlp`.
#[no_mangle]
pub extern "C" fn titofy_youtube_download(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiYtDownloadReq = serde_json::from_str(&raw)?;
        let rt = EngineRuntime::global();
        let folder_pb = req.target_folder.map(PathBuf::from);
        let data = rt.rt.block_on(download_youtube_audio_track(
            &req.video_id,
            req.title.as_deref(),
            req.artist.as_deref(),
            folder_pb.as_deref(),
        ))?;
        Ok(serde_json::to_value(data)?)
    })
}

/// Lee metadatos de audio y carátula embebida (base64) usando `lofty` — reemplaza `metadata_god`.
#[no_mangle]
pub extern "C" fn titofy_read_metadata(
    audio_path_ptr: *const c_char,
    include_picture: bool,
) -> *mut c_char {
    ffi_wrap(|| {
        let path = read_c_str(audio_path_ptr)?;
        let meta = read_audio_metadata(&path, include_picture)?;
        let pic_b64 = meta
            .picture_bytes
            .as_ref()
            .map(|b| base64::engine::general_purpose::STANDARD.encode(b));
        Ok(json!({
            "title": meta.title,
            "artist": meta.artist,
            "album": meta.album,
            "year": meta.year,
            "track_number": meta.track_number,
            "genre": meta.genre,
            "duration_ms": meta.duration_ms,
            "picture_base64": pic_b64,
            "picture_mime": meta.picture_mime,
        }))
    })
}

/// Genera o recupera de caché el perfil acústico de beats usando `symphonia` — reemplaza `ffmpeg`.
#[no_mangle]
pub extern "C" fn titofy_analyze_beats(audio_path_ptr: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let path = read_c_str(audio_path_ptr)?;
        let profile = analyze_audio_beats(&path)?;
        Ok(serde_json::to_value(profile)?)
    })
}

fn resolve_lrc_output_path(
    audio_path: &str,
    requested: Option<&str>,
    cache_dirs: &[PathBuf],
) -> PathBuf {
    if let Some(req) = requested.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(req);
        if p.is_absolute() {
            return p;
        }
        if let Some(first) = cache_dirs.first() {
            return first.join(p);
        }
        return p;
    }
    let stem = PathBuf::from(audio_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("track")
        .to_string();
    let base_dir = cache_dirs
        .first()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("titofy_lrc"));
    base_dir.join(format!("{stem}.lrc"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_and_models_ffi_roundtrip() {
        let ptr = titofy_health();
        assert!(!ptr.is_null());
        let json_str = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        titofy_free_string(ptr);
        let parsed: Value = serde_json::from_str(&json_str).expect("valid json");
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["data"]["engine"], "rust_native");

        let m_ptr = titofy_list_models();
        let m_str = unsafe { CStr::from_ptr(m_ptr).to_string_lossy().into_owned() };
        titofy_free_string(m_ptr);
        let m_val: Value = serde_json::from_str(&m_str).expect("valid models json");
        assert_eq!(m_val["data"]["models"].as_array().unwrap().len(), 3);
    }
}
