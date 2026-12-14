// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Funciones FFI de letras: resolución híbrida y post-procesado de `.lrc`.

use std::ffi::c_char;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{anyhow, Context};
use serde::Deserialize;
use serde_json::json;

use crate::common::{ffi_wrap, read_c_str};
use crate::defaults::{default_auto, default_small, default_threshold};
use crate::runtime::{lyric_data_to_flutter_json, EngineRuntime};
use titofy_core::postprocess::{parse_lrc_file, postprocess_segments, segments_to_lrc};
use titofy_core::resolver::{LyricsResolver, ResolveMode, ResolveRequest};
use titofy_core::youtube::download_youtube_audio_track;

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
                // Si la descarga falla se devuelve el error real (yt-dlp ausente,
                // sin red...). Seguir con "youtube:ID" como ruta de audio acabaría
                // en un error confuso al escribir un .lrc con ':' en el nombre.
                let dl = rt
                    .rt
                    .block_on(download_youtube_audio_track(
                        &ap_clone,
                        t_clone.as_deref(),
                        a_clone.as_deref(),
                        None,
                    ))
                    .context("No se pudo descargar el audio de YouTube (¿yt-dlp instalado y con conexión?)")?;
                req.audio_path = Some(dl.file_path);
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
struct FfiPostprocessReq {
    lrc_path: String,
    #[serde(default = "default_threshold")]
    threshold: i32,
    output_path: Option<String>,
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
