// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Lectura nativa de metadatos de audio y carátulas embebidas mediante `lofty`.
//! Reemplaza tanto a `ffprobe` en `backend/lyrics/fingerprint.py` como a `metadata_god` en Flutter.

use std::path::Path;

use anyhow::{Context, Result};
use lofty::picture::{Picture, PictureType};
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use serde::{Deserialize, Serialize};

use crate::normalizer::clean_song_metadata;

/// Metadatos extraídos de un archivo de audio local (MP3, FLAC, M4A, OGG, WAV, Opus).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u32>,
    pub track_number: Option<u32>,
    pub genre: Option<String>,
    /// Duración total en milisegundos.
    pub duration_ms: u64,
    /// Bytes crudos de la portada embebida (JPEG / PNG), si existe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture_bytes: Option<Vec<u8>>,
    /// Tipo MIME de la portada (ej. `image/jpeg`, `image/png`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture_mime: Option<String>,
}

/// Lee etiquetas y carátula embebida de un archivo de audio sin lanzar procesos externos.
pub fn read_audio_metadata<P: AsRef<Path>>(audio_path: P, include_picture: bool) -> Result<AudioMetadata> {
    let path = audio_path.as_ref();
    let tagged_file = Probe::open(path)
        .with_context(|| format!("No se pudo abrir archivo de audio: {}", path.display()))?
        // Detecta el formato por el contenido (no solo por la extensión): archivos mal nombrados.
        .guess_file_type()
        .with_context(|| format!("No se pudo detectar el formato de: {}", path.display()))?
        .read()
        .with_context(|| format!("No se pudieron leer metadatos de: {}", path.display()))?;

    let duration_ms = tagged_file.properties().duration().as_millis() as u64;
    let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag());

    let mut meta = AudioMetadata {
        duration_ms,
        ..Default::default()
    };

    if let Some(t) = tag {
        meta.title = t.title().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        meta.artist = t.artist().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        meta.album = t.album().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        meta.year = t.year();
        meta.track_number = t.track();
        meta.genre = t.genre().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        if include_picture {
            if let Some(pic) = pick_cover(t.pictures()) {
                meta.picture_bytes = Some(pic.data().to_vec());
                meta.picture_mime = pic.mime_type().map(|m| m.as_str().to_string());
            }
        }
    }

    Ok(meta)
}

/// Elige la portada preferida: `CoverFront` si existe y, si no, la primera imagen.
pub(crate) fn pick_cover(pictures: &[Picture]) -> Option<&Picture> {
    pictures
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures.first())
}

/// Paso 0 de identificación: lee tags locales limpios `(artist, title, duration_secs)`.
pub fn identify_local_tags<P: AsRef<Path>>(audio_path: P) -> (Option<String>, Option<String>, Option<i32>) {
    let Ok(meta) = read_audio_metadata(audio_path, false) else {
        return (None, None, None);
    };

    let dur = if meta.duration_ms > 0 {
        Some((meta.duration_ms as f64 / 1000.0).round() as i32)
    } else {
        None
    };

    let (clean_a, clean_t) = clean_song_metadata(meta.artist.as_deref(), meta.title.as_deref());
    let artist = if clean_a.is_empty() { None } else { Some(clean_a) };
    let title = if clean_t.is_empty() { None } else { Some(clean_t) };
    (artist, title, dur)
}

#[cfg(test)]
mod tests;
