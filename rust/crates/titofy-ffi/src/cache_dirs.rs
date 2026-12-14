// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Directorios de caché `.lrc` por defecto: junto al ejecutable si es escribible y, si no
//! (p. ej. `Program Files`), un directorio de datos del usuario.

use std::path::{Path, PathBuf};

/// Comprueba escribiendo y borrando un archivo de prueba (crea el directorio si falta).
pub(crate) fn is_writable_dir(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".titofy_probe_{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Directorio de caché del usuario según el sistema (`os` = `std::env::consts::OS`).
pub(crate) fn user_lrc_dir_with(os: &str, env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_empty = |k: &str| env(k).filter(|v| !v.trim().is_empty());
    match os {
        "windows" => non_empty("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Titofy").join("lrc")),
        "macos" => non_empty("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support/Titofy/lrc")),
        _ => non_empty("XDG_DATA_HOME")
            .map(|p| PathBuf::from(p).join("titofy/lrc"))
            .or_else(|| non_empty("HOME").map(|h| PathBuf::from(h).join(".local/share/titofy/lrc"))),
    }
}

fn user_lrc_dir() -> PathBuf {
    user_lrc_dir_with(std::env::consts::OS, |k| std::env::var(k).ok())
        .unwrap_or_else(|| std::env::temp_dir().join("titofy").join("lrc"))
}

/// Caché por defecto: `exe_dir/lrc` si se puede escribir; si no, el directorio del usuario.
pub(crate) fn default_cache_dirs() -> Vec<PathBuf> {
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("lrc"))) {
        if is_writable_dir(&dir) {
            return vec![dir];
        }
    }
    vec![user_lrc_dir()]
}
