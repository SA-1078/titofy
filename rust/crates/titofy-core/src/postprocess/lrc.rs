// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Lectura y escritura de archivos `.lrc`.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::types::TranscriptSegment;
use crate::models::{parse_lrc_text, to_lrc_timestamp};

/// Parsea un archivo `.lrc` del disco en segmentos temporales (multi-marca, `[offset:]`,
/// `[mm:ss:xx]`, minutos de 3 dígitos; ordenados por tiempo y sin créditos JSON).
pub fn parse_lrc_file<P: AsRef<Path>>(lrc_path: P) -> Result<Vec<TranscriptSegment>> {
    let content = fs::read_to_string(lrc_path.as_ref())
        .with_context(|| format!("No se pudo leer LRC: {}", lrc_path.as_ref().display()))?;

    Ok(parse_lrc_text(&content)
        .entries
        .into_iter()
        .filter_map(|e| {
            e.start
                .map(|start| TranscriptSegment::simple(start, start + 3.0, e.text))
        })
        .collect())
}

/// Serializa una lista de segmentos a contenido `.lrc`.
pub fn segments_to_lrc(segments: &[TranscriptSegment], title: &str, by: &str) -> String {
    let mut lines = vec![format!("[ti:{title}]"), format!("[by:{by}]"), String::new()];
    for seg in segments {
        lines.push(format!("[{}]{}", to_lrc_timestamp(seg.start), seg.text));
    }
    lines.join("\n")
}
