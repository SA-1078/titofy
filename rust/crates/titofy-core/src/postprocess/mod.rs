// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Pipeline completo de post-procesado, limpieza de texto y formateo LRC.
//! Port de `backend/postprocess/` y `backend/whisper_engine/formatter.py`.

pub mod hallucination;
pub mod music_detector;
mod lrc;
mod pipeline;
mod quality;
mod text;
mod types;

pub use lrc::{parse_lrc_file, segments_to_lrc};
pub use pipeline::{merge_short_lines, postprocess_segments, split_long_segment};
pub use quality::estimate_transcription_quality;
pub use text::{
    clean_intra_repetition, clean_transcribed_text, normalize_music_tags, normalize_text,
};
pub use types::{TranscriptSegment, TranscriptWord, TranscriptionQuality};

#[cfg(test)]
mod tests;
