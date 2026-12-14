// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Módulo de YouTube / YouTube Music 100 % libre de Python.
//! Invoca el binario standalone oficial de `yt-dlp` y mantiene fallback `oEmbed` en `reqwest`.

pub mod downloader;
pub mod extractor;
pub mod search;
pub mod ytdlp;

use std::env;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use downloader::{download_youtube_audio_track, get_youtube_audio_stream_url};
pub use extractor::{extract_youtube_metadata, normalize_yt_url};
pub use search::{search_youtube_tracks, DEFAULT_SEARCH_RESULTS};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YouTubeUrlKind {
    Playlist,
    Video,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouTubeTrack {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub thumbnail: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouTubeMetadataResult {
    pub success: bool,
    pub kind: String,
    pub canonical_id: String,
    pub canonical_url: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<String>,
    pub total_tracks: usize,
    pub tracks: Vec<YouTubeTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouTubeStreamResult {
    pub success: bool,
    pub video_id: String,
    pub stream_url: String,
    pub title: String,
    pub duration: u64,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouTubeDownloadResult {
    pub success: bool,
    pub video_id: String,
    pub file_path: String,
    pub filename: String,
    pub target_folder: String,
    pub file_size: u64,
    pub duration_ms: u64,
    pub title: String,
    pub artist: String,
}

/// Resuelve la ruta del binario standalone `yt-dlp` (`YT_DLP_PATH`, `bin/` junto al
/// ejecutable o `PATH` del sistema).
pub fn resolve_yt_dlp_binary() -> Option<PathBuf> {
    if let Ok(env_bin) = env::var("YT_DLP_PATH") {
        let p = PathBuf::from(env_bin.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    let exe_name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in [
                PathBuf::from(exe_name),
                PathBuf::from("bin").join(exe_name),
                PathBuf::from("backend").join("bin").join(exe_name),
            ] {
                let cand = dir.join(rel);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }

    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let cand = dir.join(exe_name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    None
}
