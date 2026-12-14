// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedores online concurrentes de letras (Nivel 1 sincronizado y Nivel 2 texto plano)
//! más utilidades de almacenamiento `.lrc`.

pub mod genius;
pub mod lrclib;
pub mod lyrics_ovh;
pub mod lyrist;
pub mod netease;

use std::fs;
use std::path::Path;
use std::time::Duration;

use reqwest::Client;

use crate::models::LyricData;

/// Construye un cliente HTTP compartido con timeout seguro para los proveedores de letras.
pub fn build_http_client(timeout_secs: u64) -> Client {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("Titofy/3.0 (https://github.com/SA-1078/titofy)")
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// Nivel 1: consulta en paralelo los proveedores sincronizados (LRCLIB y NetEase).
pub async fn search_synced_online(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let (lrclib_res, netease_res) = tokio::join!(
        lrclib::search(client, artist, title, duration),
        netease::search(client, artist, title, duration),
    );

    if let Some(ref data) = lrclib_res {
        if data.is_synced() {
            return lrclib_res;
        }
    }
    if let Some(ref data) = netease_res {
        if data.is_synced() {
            return netease_res;
        }
    }
    lrclib_res.or(netease_res)
}

/// Nivel 2: consulta en paralelo los proveedores de texto plano (Genius, Lyrist y Lyrics.ovh).
pub async fn search_plain_online(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let (genius_res, lyrist_res, ovh_res) = tokio::join!(
        genius::search(client, artist, title, duration),
        lyrist::search(client, artist, title, duration),
        lyrics_ovh::search(client, artist, title, duration),
    );

    genius_res.or(lyrist_res).or(ovh_res)
}

/// Persiste una letra `.lrc` en los directorios de caché indicados y en una ruta explícita
/// evitando escribir dentro de la carpeta de música del usuario.
pub fn save_lrc_if_requested(
    data: &LyricData,
    cache_dirs: &[&Path],
    output_lrc: Option<&Path>,
    audio_path: Option<&Path>,
    force: bool,
) {
    let lrc_content = data.to_lrc();

    if let Some(audio) = audio_path {
        let stray = audio.with_extension("lrc");
        if stray.exists() {
            let _ = fs::remove_file(&stray);
        }

        if let Some(stem) = audio.file_stem().and_then(|s| s.to_str()) {
            for dir in cache_dirs {
                let _ = fs::create_dir_all(dir);
                let target = dir.join(format!("{stem}.lrc"));
                if force && target.exists() {
                    let _ = fs::remove_file(&target);
                }
                if let Err(e) = fs::write(&target, &lrc_content) {
                    log::warn!("No se pudo guardar .lrc en {}: {e}", target.display());
                }
            }
        }
    }

    if let Some(out) = output_lrc {
        let audio_dir = audio_path.and_then(Path::parent);
        let out_dir = out.parent();
        let same_as_music_dir = audio_dir.is_some() && out_dir == audio_dir;
        if !same_as_music_dir {
            if let Some(dir) = out_dir {
                let _ = fs::create_dir_all(dir);
            }
            if force && out.exists() {
                let _ = fs::remove_file(out);
            }
            if let Err(e) = fs::write(out, &lrc_content) {
                log::warn!("No se pudo guardar .lrc en {}: {e}", out.display());
            }
        }
    }
}
