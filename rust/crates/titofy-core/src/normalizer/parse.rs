// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Extracción y separación de artista/título desde nombres de archivo o títulos de vídeo.

use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use super::clean::clean_query;

/// Extrae `(artista, título)` a partir de un nombre de archivo o ruta.
pub fn extract_artist_title_from_filename(filepath_or_name: &str) -> (Option<String>, String) {
    static TRACK_NUM_RE: OnceLock<Regex> = OnceLock::new();
    let track_re = TRACK_NUM_RE.get_or_init(|| Regex::new(r"^\s*\d{1,3}\s*[-._\s]\s*").unwrap());

    let path = Path::new(filepath_or_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filepath_or_name);

    let name_cleaned = track_re.replace(stem, "").into_owned();
    split_artist_title(&name_cleaned)
}

/// Extrae `(artista, título)` de un **título de vídeo** (YouTube, oEmbed...).
///
/// A diferencia de [`extract_artist_title_from_filename`] no trata el texto como
/// una ruta ni quita números iniciales: "Mr. Brightside", "7 Rings" o
/// "AC/DC - Back in Black" se conservan completos.
pub fn parse_video_title(raw_title: &str) -> (Option<String>, String) {
    split_artist_title(raw_title.trim())
}

fn split_artist_title(name: &str) -> (Option<String>, String) {
    for sep in [" - ", " _ "] {
        if let Some((left, right)) = name.split_once(sep) {
            let artist = clean_query(Some(left));
            let title = clean_query(Some(right));
            let artist_opt = if artist.is_empty() { None } else { Some(artist) };
            let final_title = if title.is_empty() { name.to_string() } else { title };
            return (artist_opt, final_title);
        }
    }

    let title = clean_query(Some(name));
    (None, if title.is_empty() { name.to_string() } else { title })
}

/// Separa múltiples artistas colaboradores (`_`, `,`, `/`, `|`, `&`, `and`, `y`, `x`, `feat.`, `ft.`).
pub fn split_artists(raw_artist: Option<&str>) -> Vec<String> {
    let Some(raw) = raw_artist else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    static SPLIT_RE: OnceLock<Regex> = OnceLock::new();
    let split_re = SPLIT_RE.get_or_init(|| {
        Regex::new(r"(?i)[,_/|]|\s+(?:&|and|y|x|feat\.?|ft\.?|featuring|with)\s+").unwrap()
    });

    // Preservar '_' como separador de artistas antes de clean_query si aparece junto a espacio
    let cleaned = clean_query(Some(raw));
    split_re
        .split(&cleaned)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}
