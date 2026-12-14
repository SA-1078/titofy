// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Normalización de URLs de YouTube y extracción rápida de metadatos (sin descargar audio).

use std::collections::HashMap;

use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde_json::Value;

use crate::normalizer::{clean_query, parse_video_title};
use crate::youtube::{
    resolve_yt_dlp_binary, ytdlp, YouTubeMetadataResult, YouTubeTrack, YouTubeUrlKind,
};

/// Normaliza cualquier variante de URL de YouTube o YouTube Music.
pub fn normalize_yt_url(raw_url: &str) -> (YouTubeUrlKind, String, String) {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return (YouTubeUrlKind::Unknown, String::new(), String::new());
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let Ok(parsed) = reqwest::Url::parse(&with_scheme) else {
        return (YouTubeUrlKind::Unknown, String::new(), raw_url.to_string());
    };

    let host = parsed.host_str().unwrap_or("").to_lowercase();
    let is_yt = host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtu.be"
        || host.ends_with(".youtu.be");
    if !is_yt {
        return (YouTubeUrlKind::Unknown, String::new(), raw_url.to_string());
    }

    let query_map: HashMap<String, String> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    let list_id = query_map
        .get("list")
        .map(|s| s.trim())
        .filter(|s| is_valid_youtube_id(s));
    let video_id = video_id_from_url(&parsed, &host, &query_map);

    match (list_id, video_id) {
        // Mix/radio autogenerado con un vídeo concreto: se prioriza el vídeo pedido.
        (Some(list), Some(vid)) if is_mix_list(list) => video_result(&vid),
        // Playlist real (con o sin `v=`): se mantiene la playlist.
        (Some(list), _) => (
            YouTubeUrlKind::Playlist,
            list.to_string(),
            format!("https://www.youtube.com/playlist?list={list}"),
        ),
        (None, Some(vid)) => video_result(&vid),
        (None, None) => (YouTubeUrlKind::Unknown, String::new(), raw_url.to_string()),
    }
}

fn video_result(vid: &str) -> (YouTubeUrlKind, String, String) {
    (
        YouTubeUrlKind::Video,
        vid.to_string(),
        format!("https://www.youtube.com/watch?v={vid}"),
    )
}

/// `true` para listas autogeneradas "Mix"/radio de YouTube (`RD...`, p. ej. `RDMM`,
/// `RDEM`, `RD<videoId>`), que son infinitas/dinámicas. Se excluyen `RDCLAK...`, las
/// playlists curadas de YouTube Music, que sí son listas finitas reales.
pub(crate) fn is_mix_list(list_id: &str) -> bool {
    list_id.starts_with("RD") && !list_id.starts_with("RDCLAK")
}

/// `true` si `id` tiene la forma de un ID de YouTube de vídeo o lista: 1-64 caracteres ASCII
/// alfanuméricos, `-` o `_`. Evita inyectar `&`, `/`, espacios u opciones en URLs/argumentos.
pub(crate) fn is_valid_youtube_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// ID de vídeo presente en la URL: `v=`, `youtu.be/ID` o `/shorts|embed|v|live/ID`.
fn video_id_from_url(
    parsed: &reqwest::Url,
    host: &str,
    query_map: &HashMap<String, String>,
) -> Option<String> {
    if let Some(vid) = query_map.get("v").map(|s| s.trim()).filter(|s| is_valid_youtube_id(s)) {
        return Some(vid.to_string());
    }
    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if host.contains("youtu.be") {
        if let Some(vid) = segs.first().map(|s| s.trim()).filter(|s| is_valid_youtube_id(s)) {
            return Some(vid.to_string());
        }
    }
    if segs.len() >= 2 && matches!(segs[0], "shorts" | "embed" | "v" | "live") {
        let vid = segs[1].trim();
        if is_valid_youtube_id(vid) {
            return Some(vid.to_string());
        }
    }
    None
}

/// Extrae metadatos de una playlist o vídeo de YouTube sin descargar audio.
pub async fn extract_youtube_metadata(
    client: &Client,
    raw_url: &str,
) -> Result<YouTubeMetadataResult> {
    let (kind, canonical_id, canonical_url) = normalize_yt_url(raw_url);
    if kind == YouTubeUrlKind::Unknown || canonical_id.is_empty() {
        bail!("La URL proporcionada no es un enlace válido de YouTube o YouTube Music.");
    }

    let is_playlist = kind == YouTubeUrlKind::Playlist;
    let mut args = ytdlp::os_args([
        "--dump-single-json",
        "--no-warnings",
        "--skip-download",
        "--socket-timeout",
        "15",
    ]);
    if is_playlist {
        args.push("--flat-playlist".into());
    }
    args.push(canonical_url.as_str().into());

    let info_json = if resolve_yt_dlp_binary().is_some() {
        match ytdlp::run_yt_dlp(&args, ytdlp::QUICK_TIMEOUT).await {
            Ok(out) if out.status.success() => serde_json::from_slice::<Value>(&out.stdout).ok(),
            Ok(out) => {
                log::warn!("yt-dlp falló para {}: {}", canonical_url, ytdlp::stderr_text(&out));
                None
            }
            Err(e) => {
                log::warn!("Error ejecutando yt-dlp: {e}");
                None
            }
        }
    } else {
        None
    };

    if info_json.is_none() && !is_playlist {
        if let Some(track) = fetch_oembed(client, &canonical_id).await {
            return Ok(YouTubeMetadataResult {
                success: true,
                kind: "video".to_string(),
                canonical_id,
                canonical_url,
                title: track.title.clone(),
                author: track.artist.clone(),
                thumbnail: track.thumbnail.clone(),
                total_tracks: 1,
                tracks: vec![track],
            });
        }
    }

    let Some(info) = info_json else {
        bail!("No se pudieron obtener datos del enlace especificado (verifica yt-dlp).");
    };

    if let Some(entries) = info.get("entries").and_then(Value::as_array) {
        let playlist_title = info
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Playlist de YouTube")
            .to_string();
        let author = info
            .get("uploader")
            .or_else(|| info.get("channel"))
            .and_then(Value::as_str)
            .unwrap_or("YouTube")
            .to_string();
        let thumbnail = extract_best_thumbnail(&info);

        let tracks: Vec<YouTubeTrack> = entries
            .iter()
            .filter_map(|e| clean_track_entry(e, &playlist_title))
            .collect();

        return Ok(YouTubeMetadataResult {
            success: true,
            kind: "playlist".to_string(),
            canonical_id,
            canonical_url,
            title: playlist_title,
            author,
            thumbnail,
            total_tracks: tracks.len(),
            tracks,
        });
    }

    // `oEmbed` solo se consulta si yt-dlp no dio metadatos válidos (evaluación perezosa).
    let single = match clean_track_entry(&info, "") {
        Some(track) => track,
        None => fetch_oembed(client, &canonical_id)
            .await
            .context("El vídeo no contiene metadatos accesibles o es privado.")?,
    };

    Ok(YouTubeMetadataResult {
        success: true,
        kind: "video".to_string(),
        canonical_id,
        canonical_url,
        title: single.title.clone(),
        author: single.artist.clone(),
        thumbnail: single.thumbnail.clone(),
        total_tracks: 1,
        tracks: vec![single],
    })
}

async fn fetch_oembed(client: &Client, video_id: &str) -> Option<YouTubeTrack> {
    // Parámetros codificados por `reqwest` (la URL anidada contiene `?` y `=`).
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let resp = client
        .get("https://www.youtube.com/oembed")
        .query(&[("url", watch_url.as_str()), ("format", "json")])
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: Value = resp.json().await.ok()?;
    let raw_title = data.get("title").and_then(Value::as_str).unwrap_or("");
    let author = data.get("author_name").and_then(Value::as_str).unwrap_or("YouTube");
    let (ext_artist, ext_title) = parse_video_title(raw_title);
    let artist = ext_artist
        .filter(|a| !matches!(a.to_lowercase().as_str(), "desconocido" | "unknown"))
        .unwrap_or_else(|| author.to_string());
    let title = if ext_title.is_empty() {
        let c = clean_query(Some(raw_title));
        if c.is_empty() { format!("YouTube {video_id}") } else { c }
    } else {
        ext_title
    };
    let thumb = data
        .get("thumbnail_url")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"));

    Some(YouTubeTrack {
        id: video_id.to_string(),
        path: format!("youtube:{video_id}"),
        title,
        artist,
        album: "YouTube".to_string(),
        duration_ms: 0,
        thumbnail: Some(thumb),
        url: format!("https://www.youtube.com/watch?v={video_id}"),
    })
}

pub(super) fn clean_track_entry(entry: &Value, default_album: &str) -> Option<YouTubeTrack> {
    let video_id = entry.get("id")?.as_str()?.trim();
    if video_id.is_empty() {
        return None;
    }
    let raw_title = entry.get("title").and_then(Value::as_str).unwrap_or("");
    if raw_title.is_empty()
        || raw_title.starts_with("[Private video]")
        || raw_title.starts_with("[Deleted video]")
    {
        return None;
    }

    let raw_artist = entry
        .get("artist")
        .or_else(|| entry.get("uploader"))
        .or_else(|| entry.get("channel"))
        .and_then(Value::as_str)
        .unwrap_or("");

    let (ext_artist, ext_title) = parse_video_title(raw_title);
    let artist = ext_artist
        .filter(|a| !matches!(a.to_lowercase().as_str(), "desconocido" | "unknown"))
        .unwrap_or_else(|| {
            if raw_artist.trim().is_empty() {
                "Artista desconocido".to_string()
            } else {
                raw_artist.trim().to_string()
            }
        });
    let title = if ext_title.is_empty() {
        let c = clean_query(Some(raw_title));
        if c.is_empty() { raw_title.to_string() } else { c }
    } else {
        ext_title
    };

    let duration_ms = entry
        .get("duration")
        .and_then(Value::as_f64)
        .map(|d| (d * 1000.0).max(0.0) as u64)
        .unwrap_or(0);

    Some(YouTubeTrack {
        id: video_id.to_string(),
        path: format!("youtube:{video_id}"),
        title,
        artist,
        album: if default_album.is_empty() {
            "YouTube".to_string()
        } else {
            default_album.to_string()
        },
        duration_ms,
        thumbnail: extract_best_thumbnail(entry),
        url: format!("https://www.youtube.com/watch?v={video_id}"),
    })
}

fn extract_best_thumbnail(val: &Value) -> Option<String> {
    if let Some(arr) = val.get("thumbnails").and_then(Value::as_array) {
        if let Some(url) = arr.last().and_then(|t| t.get("url")).and_then(Value::as_str) {
            return Some(url.to_string());
        }
    }
    val.get("thumbnail").and_then(Value::as_str).map(ToString::to_string)
}

#[cfg(test)]
mod tests;
