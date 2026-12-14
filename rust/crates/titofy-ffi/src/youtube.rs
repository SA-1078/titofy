// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Funciones FFI de YouTube: playlist, stream de audio y descarga.

use std::ffi::c_char;
use std::path::PathBuf;

use serde::Deserialize;

use crate::common::{ffi_wrap, read_c_str};
use crate::runtime::EngineRuntime;
use titofy_core::youtube::{
    download_youtube_audio_track, extract_youtube_metadata, get_youtube_audio_stream_url,
    search_youtube_tracks, DEFAULT_SEARCH_RESULTS,
};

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

#[derive(Deserialize)]
struct FfiYtSearchReq {
    query: String,
    limit: Option<usize>,
}

/// Busca canciones en YouTube por texto libre (solo metadatos, no descarga).
#[no_mangle]
pub extern "C" fn titofy_youtube_search(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiYtSearchReq = serde_json::from_str(&raw)?;
        let rt = EngineRuntime::global();
        let tracks = rt.rt.block_on(search_youtube_tracks(
            &req.query,
            req.limit.unwrap_or(DEFAULT_SEARCH_RESULTS),
        ))?;
        Ok(serde_json::json!({ "success": true, "query": req.query.trim(), "tracks": tracks }))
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
