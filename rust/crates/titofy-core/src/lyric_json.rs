// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Serialización JSON única de `LyricData` compartida por el FFI (Flutter) y el servidor HTTP,
//! para que ambos entreguen exactamente el mismo contrato (incluidas `words` y `metadata`).

use serde_json::{json, Value};

use crate::models::LyricData;

/// Redondea a milisegundos.
fn round_ms(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Serializa `LyricData` al contrato JSON que consumen `LyricsService` y `StudioPage`.
pub fn lyric_data_to_json(data: &LyricData) -> Value {
    let lines: Vec<Value> = data
        .lines
        .iter()
        .map(|line| {
            let sec = line.start.map(round_ms);
            let end_sec = line.end.map(round_ms);
            let words: Vec<Value> = line
                .words
                .iter()
                .map(|w| {
                    json!({
                        "text": w.text,
                        "start": round_ms(w.start),
                        "end": round_ms(w.end),
                    })
                })
                .collect();
            json!({
                "text": line.text,
                "start": sec,
                "time": sec.unwrap_or(0.0),
                "end": end_sec,
                "words": words,
            })
        })
        .collect();

    json!({
        "title": data.title,
        "artist": data.artist,
        "duration": data.duration,
        "language": data.language,
        "source": data.source.as_str(),
        "lines": lines,
        "plain_lyrics": data.plain_lyrics.clone().unwrap_or_else(|| data.get_plain_text()),
        "album": data.album,
        "provider": data.provider,
        "metadata": data.metadata,
        "is_synced": data.is_synced(),
        "raw_lrc": data.to_lrc(),
    })
}

#[cfg(test)]
mod tests;
