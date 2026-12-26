// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Forced Alignment y calibración acústica de intros/videoclips.
//! Port directo de `backend/whisper_engine/align.py` y `backend/lyrics/alignment.py`.
mod calibrate;
mod dp;
mod forced;
mod mapping;
mod tokens;

pub use calibrate::calibrate_synced_lyrics;
pub use forced::{align_lyrics_text, align_plain_lyrics};
pub use mapping::map_words_to_original_lines;

#[cfg(test)]
mod tests;
