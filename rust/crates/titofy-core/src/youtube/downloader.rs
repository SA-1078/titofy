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

use crate::youtube::extractor::is_valid_youtube_id;
use crate::youtube::{ytdlp, YouTubeDownloadResult, YouTubeStreamResult};

/// Obtiene la URL CDN directa de audio para reproducción en streaming vía `media_kit`.
pub async fn get_youtube_audio_stream_url(video_id: &str) -> Result<YouTubeStreamResult> {
    let clean_id = video_id.trim_start_matches("youtube:").trim();
    if !is_valid_youtube_id(clean_id) {
        bail!("ID de vídeo de YouTube no válido.");
    }

    let url = format!("https://www.youtube.com/watch?v={clean_id}");

    let out = ytdlp::run_yt_dlp(
        &ytdlp::os_args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio/best",
            "--dump-single-json",
            "--no-playlist",
            "--no-warnings",
            "--skip-download",
            "--socket-timeout",
            "15",
            url.as_str(),
        ]),
        ytdlp::QUICK_TIMEOUT,
    )
    .await
    .context("Error invocando yt-dlp para obtener stream")?;

    if !out.status.success() {
        bail!(
            "yt-dlp no pudo resolver el flujo de audio: {}",
            ytdlp::stderr_text(&out)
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
    if !is_valid_youtube_id(clean_id) {
        bail!("ID de vídeo de YouTube no válido.");
    }

    let dest_dir = resolve_download_folder(target_folder)?;
    let raw_name = match (artist, title) {
        (Some(a), Some(t)) if !a.is_empty() && !t.is_empty() => format!("{a} - {t}"),
        (_, Some(t)) if !t.is_empty() => t.to_string(),
        _ => format!("youtube_{clean_id}"),
    };
    let safe_name = sanitize_filename(&raw_name, clean_id);
    // En las plantillas `-o` de yt-dlp `%` es especial: "100% Pure Love" daría
    // "Error in output template". Se escapa como `%%` (carpeta y nombre); el
    // `safe_name` sin escapar se sigue usando para buscar el archivo final.
    let out_template = format!(
        "{}{}{}.%(ext)s",
        dest_dir.to_string_lossy().replace('%', "%%"),
        std::path::MAIN_SEPARATOR,
        safe_name.replace('%', "%%"),
    );
    let url = format!("https://www.youtube.com/watch?v={clean_id}");

    let mut args = ytdlp::os_args(["-f", "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio/best", "-o"]);
    args.push(out_template.into());
    args.extend(ytdlp::os_args([
        "--no-playlist",
        "--no-warnings",
        "--socket-timeout",
        "30",
        "--print",
        "after_move:filepath",
        url.as_str(),
    ]));
    let out = ytdlp::run_yt_dlp(&args, ytdlp::DOWNLOAD_TIMEOUT)
        .await
        .context("Error ejecutando yt-dlp para descarga")?;

    if !out.status.success() {
        bail!(
            "Error descargando audio de YouTube: {}",
            ytdlp::stderr_text(&out)
        );
    }

    let final_path = locate_downloaded_file(&ytdlp::stdout_text(&out), &dest_dir, &safe_name)
        .with_context(|| {
            format!(
                "yt-dlp terminó pero no se encontró el archivo descargado en '{}'",
                dest_dir.display()
            )
        })?;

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

/// Localiza el archivo final: primero la ruta impresa por `--print after_move:filepath`
/// (que existe en disco) y, si no, `{safe_name}.{ext}` en la carpeta de destino.
/// Devuelve `None` si no existe ninguno (no se debe informar éxito con una ruta inventada).
pub(crate) fn locate_downloaded_file(
    stdout: &str,
    dest_dir: &Path,
    safe_name: &str,
) -> Option<PathBuf> {
    stdout
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && Path::new(l).exists())
        .map(PathBuf::from)
        .or_else(|| {
            [".m4a", ".mp3", ".opus", ".webm", ".aac"]
                .iter()
                .map(|ext| dest_dir.join(format!("{safe_name}{ext}")))
                .find(|p| p.exists())
        })
}

/// Longitud máxima (en caracteres) del nombre de archivo, sin extensión.
const MAX_FILENAME_CHARS: usize = 120;

/// Nombres reservados de dispositivos en Windows (con cualquier extensión).
fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

pub(crate) fn sanitize_filename(raw: &str, fallback_id: &str) -> String {
    static BAD_CHARS: OnceLock<Regex> = OnceLock::new();
    let re = BAD_CHARS.get_or_init(|| Regex::new(r#"[\\/*?:"<>|]"#).unwrap());
    let no_bad = re.replace_all(raw, "");
    let no_ctrl: String = no_bad.chars().filter(|c| !c.is_control()).collect();
    // Longitud acotada por caracteres y sin puntos/espacios finales (inválidos en Windows).
    let truncated: String = no_ctrl.trim().chars().take(MAX_FILENAME_CHARS).collect();
    let cleaned = truncated.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if cleaned.is_empty() {
        format!("youtube_{fallback_id}")
    } else if is_reserved_windows_name(cleaned) {
        format!("_{cleaned}")
    } else {
        cleaned.to_string()
    }
}

fn resolve_download_folder(target: Option<&Path>) -> Result<PathBuf> {
    if let Some(dir) = target {
        if dir.is_dir() {
            return Ok(dir.to_path_buf());
        }
        // Carpeta pedida explícitamente que no existe: se crea; si no se puede, es un error
        // (antes se ignoraba en silencio y se descargaba en otra carpeta).
        fs::create_dir_all(dir).with_context(|| {
            format!("No se pudo crear la carpeta de descarga '{}'", dir.display())
        })?;
        return Ok(dir.to_path_buf());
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

#[cfg(test)]
mod tests;
