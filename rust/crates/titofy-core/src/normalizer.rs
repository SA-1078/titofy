// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Limpieza, normalización de consultas y validación de compatibilidad para proveedores de letras.
//! Port directo con paridad completa de `backend/lyrics/normalizer.py`.
mod clean;
mod compat;
mod parse;
mod search;

pub use clean::{
    clean_artist, clean_query, clean_song_metadata, normalize_for_match, round_duration,
};
pub use compat::{is_artist_compatible, is_lyrics_script_compatible, is_title_compatible};
pub use parse::{
    extract_artist_title_from_filename, parse_video_title, split_artists,
};
pub use search::{generate_search_variations, SearchVariation};

#[cfg(test)]
mod tests;
