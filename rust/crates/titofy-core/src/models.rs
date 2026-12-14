// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Modelos y contratos de datos para letras sincronizadas (`.lrc`) y transcripciones.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod lrc_parse;
pub(crate) use lrc_parse::parse_lrc_text;

/// Origen de una letra resuelta por el motor híbrido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricSource {
    OnlineSynced,
    OnlineAligned,
    AiGenerated,
    Cache,
}

impl LyricSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OnlineSynced => "online_synced",
            Self::OnlineAligned => "online_aligned",
            Self::AiGenerated => "ai_generated",
            Self::Cache => "cache",
        }
    }
}

/// Palabra individual con marcas de tiempo (en segundos).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// Línea de letra con timestamp opcional y palabras opcionales.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub text: String,
    pub start: Option<f64>,
    pub end: Option<f64>,
    #[serde(default)]
    pub words: Vec<LyricWord>,
}

/// Resultado completo de una letra lista para reproducción o exportación `.lrc`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricData {
    pub title: String,
    pub artist: String,
    pub duration: Option<i32>,
    pub language: Option<String>,
    pub source: LyricSource,
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
    pub album: Option<String>,
    pub provider: Option<String>,
    #[serde(default)]
    pub metadata: HashMap<String, Value>,
}

/// Formatea segundos en marca de tiempo estándar LRC `MM:SS.xx`.
pub fn to_lrc_timestamp(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let total_cs = (clamped * 100.0).round() as u64;
    let mins = total_cs / 6000;
    let secs = (total_cs % 6000) / 100;
    let cs = total_cs % 100;
    format!("{mins:02}:{secs:02}.{cs:02}")
}

impl LyricData {
    /// Indica si la letra contiene timestamps válidos mayores a 0.0 s.
    pub fn is_synced(&self) -> bool {
        self.lines.iter().any(|l| l.start.is_some_and(|s| s > 0.0))
    }

    /// Devuelve la letra en texto plano.
    pub fn get_plain_text(&self) -> String {
        if let Some(ref plain) = self.plain_lyrics {
            if !plain.trim().is_empty() {
                return plain.clone();
            }
        }
        self.lines
            .iter()
            .map(|l| l.text.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Serializa la letra a formato estándar `.lrc`.
    pub fn to_lrc(&self) -> String {
        let mut out = Vec::new();
        if !self.title.is_empty() {
            out.push(format!("[ti:{}]", self.title));
        }
        if !self.artist.is_empty() {
            out.push(format!("[ar:{}]", self.artist));
        }
        if let Some(ref album) = self.album {
            if !album.is_empty() {
                out.push(format!("[al:{album}]"));
            }
        }
        out.push(format!("[by:Titofy ({})]", self.source.as_str()));

        for line in &self.lines {
            let text = line.text.trim();
            if text.is_empty() {
                continue;
            }
            if let Some(start) = line.start {
                out.push(format!("[{}]{text}", to_lrc_timestamp(start)));
            } else {
                out.push(text.to_string());
            }
        }

        out.join("\n")
    }

    /// Parsea una cadena `.lrc` estándar a `LyricData`, calculando los `end` de cada línea.
    pub fn from_lrc_string(
        lrc_text: &str,
        title: &str,
        artist: &str,
        duration: Option<i32>,
        source: LyricSource,
        language: Option<String>,
        album: Option<String>,
        provider: Option<String>,
    ) -> Self {
        let parsed = parse_lrc_text(lrc_text);
        let parsed_title = if title.is_empty() {
            parsed.title.unwrap_or_default()
        } else {
            title.to_string()
        };
        let parsed_artist = if artist.is_empty() {
            parsed.artist.unwrap_or_default()
        } else {
            artist.to_string()
        };
        let parsed_album = album.or(parsed.album);

        let mut lines: Vec<LyricLine> = parsed
            .entries
            .into_iter()
            .map(|e| LyricLine {
                text: e.text,
                start: e.start,
                end: None,
                words: Vec::new(),
            })
            .collect();

        let len = lines.len();
        for i in 0..len {
            if let Some(curr_start) = lines[i].start {
                let next_start = if i + 1 < len { lines[i + 1].start } else { None };
                lines[i].end = if let Some(ns) = next_start {
                    Some(ns)
                } else if let Some(dur) = duration {
                    if (dur as f64) > curr_start {
                        Some(dur as f64)
                    } else {
                        Some(curr_start + 4.0)
                    }
                } else {
                    Some(curr_start + 4.0)
                };
            }
        }

        Self {
            title: parsed_title,
            artist: parsed_artist,
            duration,
            language,
            source,
            lines,
            plain_lyrics: None,
            album: parsed_album,
            provider,
            metadata: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests;
