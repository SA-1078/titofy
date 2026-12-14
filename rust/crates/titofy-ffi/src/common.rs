// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Utilidades compartidas por las funciones FFI: lectura de cadenas C, serialización JSON
//! de respuestas y rutas de salida `.lrc`.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

pub(crate) fn read_c_str(ptr: *const c_char) -> Result<String> {
    if ptr.is_null() {
        return Err(anyhow!("Puntero de cadena nulo recibido en FFI"));
    }
    let cstr = unsafe { CStr::from_ptr(ptr) };
    Ok(cstr.to_string_lossy().into_owned())
}

/// Falla si `audio_path` no existe en disco antes de encolar la tarea (igual que el HTTP).
/// Las rutas virtuales `youtube:ID` se descargan despuÃ©s y no se comprueban.
pub(crate) fn ensure_audio_exists(audio_path: &str) -> Result<()> {
    if audio_path.starts_with("youtube:") || std::path::Path::new(audio_path).exists() {
        return Ok(());
    }
    Err(anyhow!("Audio no encontrado: {audio_path}"))
}

pub(crate) fn into_c_json(res: Result<Value>) -> *mut c_char {
    let payload = match res {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    };
    let serialized = payload.to_string().replace('\0', "");
    CString::new(serialized)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"CString error"}"#).unwrap())
        .into_raw()
}

pub(crate) fn ffi_wrap<F>(f: F) -> *mut c_char
where
    F: FnOnce() -> Result<Value>,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => into_c_json(res),
        Err(_) => into_c_json(Err(anyhow!("Pánico interno controlado en titofy-ffi"))),
    }
}

pub(crate) fn resolve_lrc_output_path(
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
    let base_dir = cache_dirs
        .first()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("titofy_lrc"));
    base_dir.join(titofy_core::providers::lrc_cache_file_name(std::path::Path::new(audio_path)))
}
