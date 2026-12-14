// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Obtención de URLs CDN de streaming y descarga de audio de YouTube usando el binario `yt-dlp`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde_json::Value;
use tokio::process::Command;

use crate::youtube::{resolve_yt_dlp_binary, YouTubeDownloadResult, YouTubeStreamResult};

/// Obtiene la URL CDN directa de audio para reproducción en streaming vía `media_kit`.
pub async fn get_youtube_audio_stream_url(video_id: &str) -> Result<YouTubeStreamResult> {
    let clean_id = video_id.trim_start_matches("youtube:").trim();
    if clean_id.is_empty() {
        bail!("ID de vídeo de YouTube no válido.");
    }

    let bin = resolve_yt_dlp_binary()
        .context("No se encontró el binario standalone 'yt-dlp' en bin/ ni en PATH")?;
    let url = format!("https://www.youtube.com/watch?v={clean_id}");

    let out = Command::new(bin)
        .args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio/best",
            "--dump-single-json",
            "--no-warnings",
            "--skip-download",
            "--no-check-certificates",
            "--socket-timeout",
            "15",
            &url,
        ])
        .output()
        .await
        .context("Error invocando yt-dlp para obtener stream")?;

    if !out.status.success() {
        bail!(
            "yt-dlp no pudo resolver el flujo de audio: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }

    let info: Value = serde_json::from_slice(&out.stdout)
        .context("Respuesta JSON inválida de yt-dlp")?;
    let stream_url = info
        .get("url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .context("No se pudo obtener la URL de streaming para este vídeo.")?
        .to_string();

    Ok(YouTubeStreamResult {
        success: true,
        video_id: clean_id.to_string(),
        stream_url,
        title: info.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
        duration: info.get("duration").and_then(Value::as_f64).unwrap_or(0.0) as u64,
        format: info.get("format").and_then(Value::as_str).unwrap_or("audio").to_string(),
    })
}

/// Descarga el audio de un vídeo de YouTube en la carpeta local especificada usando `yt-dlp`.
pub async fn download_youtube_audio_track(
    video_id: &str,
    title: Option<&str>,
    artist: Option<&str>,
    target_folder: Option<&Path>,
) -> Result<YouTubeDownloadResult> {
    let clean_id = video_id.trim_start_matches("youtube:").trim();
    if clean_id.is_empty() {
        bail!("ID de vídeo de YouTube no válido.");
    }

    let bin = resolve_yt_dlp_binary()
        .context("No se encontró el binario standalone 'yt-dlp' en bin/ ni en PATH")?;

    let dest_dir = resolve_download_folder(target_folder)?;
    let raw_name = match (artist, title) {
        (Some(a), Some(t)) if !a.is_empty() && !t.is_empty() => format!("{a} - {t}"),
        (_, Some(t)) if !t.is_empty() => t.to_string(),
        _ => format!("youtube_{clean_id}"),
    };
    let safe_name = sanitize_filename(&raw_name, clean_id);
    let out_template = dest_dir.join(format!("{safe_name}.%(ext)s"));
    let url = format!("https://www.youtube.com/watch?v={clean_id}");

    let out = Command::new(bin)
        .args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio/best",
            "-o",
        ])
        .arg(&out_template)
        .args([
            "--no-warnings",
            "--no-check-certificates",
            "--socket-timeout",
            "30",
            "--print",
            "after_move:filepath",
            &url,
        ])
        .output()
        .await
        .context("Error ejecutando yt-dlp para descarga")?;

    if !out.status.success() {
        bail!(
            "Error descargando audio de YouTube: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }

    let printed_path = String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && Path::new(l).exists())
        .map(PathBuf::from);

    let final_path = printed_path
        .or_else(|| {
            [".m4a", ".mp3", ".opus", ".webm", ".aac"]
                .iter()
                .map(|ext| dest_dir.join(format!("{safe_name}{ext}")))
                .find(|p| p.exists())
        })
        .unwrap_or_else(|| dest_dir.join(format!("{safe_name}.m4a")));

    let file_size = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    let filename = final_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    Ok(YouTubeDownloadResult {
        success: true,
        video_id: clean_id.to_string(),
        file_path: final_path.to_string_lossy().into_owned(),
        filename,
        target_folder: dest_dir.to_string_lossy().into_owned(),
        file_size,
        duration_ms: 0,
        title: title.unwrap_or("").to_string(),
        artist: artist.unwrap_or("").to_string(),
    })
}

fn sanitize_filename(raw: &str, fallback_id: &str) -> String {
    static BAD_CHARS: OnceLock<Regex> = OnceLock::new();
    let re = BAD_CHARS.get_or_init(|| Regex::new(r#"[\\/*?:"<>|]"#).unwrap());
    let cleaned = re.replace_all(raw, "").trim().to_string();
    if cleaned.is_empty() {
        format!("youtube_{fallback_id}")
    } else {
        cleaned
    }
}

fn resolve_download_folder(target: Option<&Path>) -> Result<PathBuf> {
    if let Some(dir) = target {
        if dir.exists() {
            return Ok(dir.to_path_buf());
        }
    }
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(audio_dir) = user_dirs.audio_dir() {
            fs::create_dir_all(audio_dir)?;
            return Ok(audio_dir.to_path_buf());
        }
        let home_music = user_dirs.home_dir().join("Music");
        fs::create_dir_all(&home_music)?;
        return Ok(home_music);
    }
    let fallback = env::temp_dir().join("titofy_music");
    fs::create_dir_all(&fallback)?;
    Ok(fallback)
}
