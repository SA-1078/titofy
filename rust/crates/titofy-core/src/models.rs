// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Modelos y contratos de datos para letras sincronizadas (`.lrc`) y transcripciones.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
        static TS_RE: OnceLock<Regex> = OnceLock::new();
        static TAG_RE: OnceLock<Regex> = OnceLock::new();

        let ts_re = TS_RE.get_or_init(|| {
            Regex::new(r"^\[(\d{1,2}):(\d{2}(?:\.\d{1,3})?)\](.*)$").unwrap()
        });
        let tag_re = TAG_RE.get_or_init(|| Regex::new(r"^\[([a-zA-Z]+):(.*)\]$").unwrap());

        let mut lines = Vec::new();
        let mut parsed_title = title.to_string();
        let mut parsed_artist = artist.to_string();
        let mut parsed_album = album;

        for raw in lrc_text.lines() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(caps) = tag_re.captures(trimmed) {
                let tag = caps[1].to_ascii_lowercase();
                let val = caps[2].trim().to_string();
                match tag.as_str() {
                    "ti" if parsed_title.is_empty() => parsed_title = val,
                    "ar" if parsed_artist.is_empty() => parsed_artist = val,
                    "al" if parsed_album.is_none() => parsed_album = Some(val),
                    _ => {}
                }
                continue;
            }

            if let Some(caps) = ts_re.captures(trimmed) {
                let mins: f64 = caps[1].parse().unwrap_or(0.0);
                let secs: f64 = caps[2].parse().unwrap_or(0.0);
                let start_sec = mins * 60.0 + secs;
                let text = caps[3].trim().to_string();
                lines.push(LyricLine {
                    text,
                    start: Some(start_sec),
                    end: None,
                    words: Vec::new(),
                });
            } else {
                lines.push(LyricLine {
                    text: trimmed.to_string(),
                    start: None,
                    end: None,
                    words: Vec::new(),
                });
            }
        }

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
mod tests {
    use super::*;

    #[test]
    fn formats_and_parses_lrc_roundtrip() {
        let sample = "[ti:Cásate Conmigo]\n[ar:Silvestre Dangond]\n[00:00.00](intro)\n[00:14.50]Quiero decirte hoy\n[00:19.25]Que eres mi amor\n";
        let data = LyricData::from_lrc_string(
            sample,
            "",
            "",
            Some(210),
            LyricSource::OnlineSynced,
            Some("es".into()),
            None,
            Some("Fuente 1".into()),
        );
        assert_eq!(data.title, "Cásate Conmigo");
        assert_eq!(data.artist, "Silvestre Dangond");
        assert!(data.is_synced());
        assert_eq!(data.lines.len(), 3);
        assert_eq!(data.lines[1].end, Some(19.25));
        assert_eq!(data.lines[2].end, Some(210.0));

        let exported = data.to_lrc();
        assert!(exported.contains("[00:14.50]Quiero decirte hoy"));
        assert!(exported.contains("[00:19.25]Que eres mi amor"));
    }

    #[test]
    fn timestamp_rounds_cleanly() {
        assert_eq!(to_lrc_timestamp(0.0), "00:00.00");
        assert_eq!(to_lrc_timestamp(65.432), "01:05.43");
        assert_eq!(to_lrc_timestamp(59.999), "01:00.00");
    }
}
