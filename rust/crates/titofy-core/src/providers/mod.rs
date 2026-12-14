// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedores online concurrentes de letras (Nivel 1 sincronizado y Nivel 2 texto plano)
//! más utilidades de almacenamiento `.lrc`.

pub mod genius;
pub mod lrclib;
pub mod lyrics_ovh;
pub mod lyrist;
pub mod netease;
pub mod orchestrate;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;

use crate::models::LyricData;
use orchestrate::{
    first_by_priority, retry_on_timeout, ProviderFuture, PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT,
    STAGE_TIMEOUT,
};

/// User-Agent de navegador para Genius y NetEase. Con el UA propio de Titofy
/// suelen responder 403 o vacío (Cloudflare/anti-bots); la versión Python usaba
/// este mismo tipo de cabecera.
pub const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

/// Construye el cliente HTTP con timeout y User-Agent de Titofy. `no_proxy` descarta la
/// configuración de proxy del sistema (causa habitual de que el builder falle).
pub fn try_build_http_client(timeout_secs: u64, no_proxy: bool) -> reqwest::Result<Client> {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("Titofy/3.0 (https://github.com/SA-1078/titofy)");
    if no_proxy {
        builder = builder.no_proxy();
    }
    builder.build()
}

/// Construye un cliente HTTP compartido con timeout seguro para los proveedores de letras.
///
/// Nunca degrada a `Client::new()` (sin timeout ni User-Agent, y que además entra en pánico
/// si el builder falla): reintenta una vez sin proxy y, si aun así falla, aborta con un
/// mensaje claro porque sin cliente HTTP el resolvedor no puede funcionar.
pub fn build_http_client(timeout_secs: u64) -> Client {
    match try_build_http_client(timeout_secs, false) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("No se pudo crear el cliente HTTP ({e}); se reintenta sin proxy del sistema");
            try_build_http_client(timeout_secs, true)
                .expect("no se pudo inicializar el cliente HTTP de los proveedores de letras")
        }
    }
}

/// Ruta canonicalizada (resuelve mayúsculas/minúsculas, enlaces y el prefijo `\\?\` de Windows);
/// si no existe aún, canonicaliza su carpeta padre y le añade el nombre.
fn canonical_or_self(p: &Path) -> PathBuf {
    if let Ok(c) = fs::canonicalize(p) {
        return c;
    }
    match (p.parent().and_then(|d| fs::canonicalize(d).ok()), p.file_name()) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => p.to_path_buf(),
    }
}

/// `true` si ambas rutas apuntan al mismo archivo/carpeta (comparación canónica, no textual).
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    canonical_or_self(a) == canonical_or_self(b)
}

/// `true` si `stray` es un `.lrc` residual **propio**: idéntico al que Titofy genera para esta
/// canción. Un `.lrc` distinto es del usuario y nunca se borra.
fn is_own_residual_lrc(stray: &Path, generated: &str) -> bool {
    fs::read_to_string(stray)
        .map(|existing| existing.trim() == generated.trim())
        .unwrap_or(false)
}

/// Nivel 1: consulta en paralelo los proveedores sincronizados (LRCLIB y NetEase).
///
/// Cada proveedor tiene timeout por intento y un reintento acotado; la fase completa
/// tiene un límite global. Prioridad: LRCLIB sincronizada > NetEase sincronizada >
/// cualquier resultado (LRCLIB antes que NetEase). No se espera a NetEase si LRCLIB ya
/// devolvió letra sincronizada.
pub async fn search_synced_online(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let futs: Vec<ProviderFuture<'_, LyricData>> = vec![
        Box::pin(retry_on_timeout("LRCLIB", PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT, || {
            lrclib::search(client, artist, title, duration)
        })),
        Box::pin(retry_on_timeout("NetEase", PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT, || {
            netease::search(client, artist, title, duration)
        })),
    ];
    stage(first_by_priority(futs, LyricData::is_synced)).await
}

/// Nivel 2: consulta en paralelo los proveedores de texto plano (Genius, Lyrist y Lyrics.ovh).
///
/// Prioridad Genius > Lyrist > Lyrics.ovh, pero sin esperar a los de menor prioridad
/// cuando uno de mayor prioridad ya devolvió resultado.
pub async fn search_plain_online(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let futs: Vec<ProviderFuture<'_, LyricData>> = vec![
        Box::pin(retry_on_timeout("Genius", PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT, || {
            genius::search(client, artist, title, duration)
        })),
        Box::pin(retry_on_timeout("Lyrist", PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT, || {
            lyrist::search(client, artist, title, duration)
        })),
        Box::pin(retry_on_timeout("Lyrics.ovh", PROVIDER_ATTEMPTS, PROVIDER_TIMEOUT, || {
            lyrics_ovh::search(client, artist, title, duration)
        })),
    ];
    stage(first_by_priority(futs, |_| true)).await
}

/// Aplica el límite global de una fase de proveedores.
async fn stage<F: std::future::Future<Output = Option<LyricData>>>(fut: F) -> Option<LyricData> {
    match tokio::time::timeout(STAGE_TIMEOUT, fut).await {
        Ok(res) => res,
        Err(_) => {
            log::warn!("Fase de proveedores de letras: límite global de {} s", STAGE_TIMEOUT.as_secs());
            None
        }
    }
}

/// Nombre de archivo de caché `.lrc` **único por audio**: `{nombre}-{hash8}.lrc`.
///
/// Solo con el nombre de archivo, dos canciones con el mismo nombre en carpetas
/// distintas ("01 - Intro.mp3") compartían letra. El hash (FNV-1a de 32 bits del
/// texto de la ruta con `/` como separador) las distingue. El lado Dart
/// (`LyricsCacheManager.cacheFileName`) implementa exactamente el mismo esquema.
pub fn lrc_cache_file_name(audio_path: &Path) -> String {
    let path_str = audio_path.to_string_lossy().replace('\\', "/");
    let mut hash: u32 = 0x811c_9dc5;
    for b in path_str.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    let stem = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("track");
    // `:` (p. ej. "youtube:ID") y otros caracteres son inválidos en Windows.
    let safe: String = stem
        .chars()
        .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    format!("{safe}-{hash:08x}.lrc")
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
        let cache_name = lrc_cache_file_name(audio);
        // Solo se retira el `.lrc` residual propio (contenido idéntico al generado) y nunca si
        // es el destino explícito pedido ni uno de los destinos de caché.
        let is_target = output_lrc.is_some_and(|o| same_path(o, &stray))
            || cache_dirs.iter().any(|d| same_path(&d.join(&cache_name), &stray));
        if stray.exists() && !is_target && is_own_residual_lrc(&stray, &lrc_content) {
            let _ = fs::remove_file(&stray);
        }

        for dir in cache_dirs {
            let _ = fs::create_dir_all(dir);
            let target = dir.join(&cache_name);
            if force && target.exists() {
                let _ = fs::remove_file(&target);
            }
            if let Err(e) = fs::write(&target, &lrc_content) {
                log::warn!("No se pudo guardar .lrc en {}: {e}", target.display());
            }
        }
    }

    if let Some(out) = output_lrc {
        let audio_dir = audio_path.and_then(Path::parent);
        let out_dir = out.parent();
        let same_as_music_dir = match (audio_dir, out_dir) {
            (Some(a), Some(o)) => same_path(a, o),
            _ => false,
        };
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

#[cfg(test)]
mod tests;
