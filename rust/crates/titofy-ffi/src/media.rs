// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Funciones FFI de medios locales: metadatos de audio y análisis de beats.

use std::ffi::c_char;

use base64::Engine as _;
use serde_json::json;

use crate::common::{ffi_wrap, read_c_str};
use titofy_core::audio::beats::analyze_audio_beats;
use titofy_core::metadata::read_audio_metadata;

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
