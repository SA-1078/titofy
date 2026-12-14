// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Búsqueda de canciones en YouTube por texto libre (`ytsearchN:` de `yt-dlp`),
//! sin descargar nada: devuelve solo metadatos de los primeros resultados.

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::youtube::extractor::clean_track_entry;
use crate::youtube::{ytdlp, YouTubeTrack};

/// Máximo de resultados que se piden a YouTube en una búsqueda.
pub const MAX_SEARCH_RESULTS: usize = 15;
/// Resultados por defecto cuando el llamante no indica un límite.
pub const DEFAULT_SEARCH_RESULTS: usize = 8;

/// Construye el objetivo de búsqueda de `yt-dlp` (`ytsearchN:texto`).
///
/// El texto se normaliza (espacios colapsados) y el límite se acota a
/// `1..=MAX_SEARCH_RESULTS`. Devuelve `None` si la consulta queda vacía.
pub fn build_search_target(query: &str, limit: usize) -> Option<String> {
    let text = query.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    let n = limit.clamp(1, MAX_SEARCH_RESULTS);
    Some(format!("ytsearch{n}:{text}"))
}

/// Convierte el JSON de `yt-dlp --flat-playlist` en pistas limpias, sin duplicados.
pub fn parse_search_results(info: &Value) -> Vec<YouTubeTrack> {
    let Some(entries) = info.get("entries").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    entries
        .iter()
        .filter_map(|e| clean_track_entry(e, ""))
        .filter(|t| seen.insert(t.id.clone()))
        .collect()
}

/// Busca canciones en YouTube y devuelve hasta `limit` resultados.
pub async fn search_youtube_tracks(query: &str, limit: usize) -> Result<Vec<YouTubeTrack>> {
    let Some(target) = build_search_target(query, limit) else {
        bail!("La búsqueda está vacía.");
    };
    let mut args = ytdlp::os_args([
        "--dump-single-json",
        "--flat-playlist",
        "--no-warnings",
        "--skip-download",
        "--socket-timeout",
        "15",
        // `--` evita que un texto que empiece por `-` se lea como opción.
        "--",
    ]);
    args.push(target.into());
    let out = ytdlp::run_yt_dlp(&args, ytdlp::QUICK_TIMEOUT).await?;

    if !out.status.success() {
        bail!(
            "yt-dlp no pudo buscar en YouTube: {}",
            ytdlp::stderr_text(&out)
        );
    }
    let info: Value = serde_json::from_slice(&out.stdout).context("Respuesta de yt-dlp inválida")?;
    Ok(parse_search_results(&info))
}

#[cfg(test)]
mod tests;
