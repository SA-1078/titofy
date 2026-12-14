// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Agrupación de sub-tokens BPE de `whisper.cpp` en palabras con marcas de tiempo.
//!
//! Función pura (sin dependencia de `whisper-rs`) para poder probarla: trabaja sobre
//! los **bytes** de cada token, porque un carácter UTF-8 multibyte (CJK, emoji, tildes
//! raras) puede quedar partido entre dos tokens y decodificar cada token por separado
//! produciría `U+FFFD`.

use crate::postprocess::TranscriptWord;

/// Duración (s) asumida para un token sin `t1` válido.
const FALLBACK_TOKEN_DURATION: f64 = 0.15;
/// Unidad de tiempo de `whisper.cpp` para `t0`/`t1`: centésimas de segundo.
const TICKS_PER_SECOND: f64 = 100.0;

/// Token crudo de Whisper: bytes del texto, tiempos en centésimas y probabilidad.
#[derive(Debug, Clone)]
pub(super) struct RawToken {
    pub bytes: Vec<u8>,
    pub t0: i64,
    pub t1: i64,
    pub prob: f64,
}

struct WordAcc {
    bytes: Vec<u8>,
    start: f64,
    end: f64,
    probability: f64,
}

fn trim_ascii_ws(bytes: &[u8]) -> &[u8] {
    let is_ws = |b: &u8| b.is_ascii_whitespace();
    let start = bytes.iter().position(|b| !is_ws(b)).unwrap_or(bytes.len());
    let end = bytes.iter().rposition(|b| !is_ws(b)).map_or(start, |i| i + 1);
    &bytes[start..end]
}

fn is_special(bytes: &[u8]) -> bool {
    bytes.is_empty()
        || (bytes.starts_with(b"[") && bytes.ends_with(b"]"))
        || bytes.starts_with(b"<|")
}

/// Agrupa tokens en palabras. Garantiza `seg_start <= start <= end <= seg_end`
/// (siempre que `seg_start <= seg_end`) y texto sin `U+FFFD` por particiones BPE.
pub(super) fn group_tokens_into_words(
    tokens: &[RawToken],
    seg_start: f64,
    seg_end: f64,
) -> Vec<TranscriptWord> {
    let hi = seg_end.max(seg_start);
    let mut accs: Vec<WordAcc> = Vec::new();

    for tok in tokens {
        let piece = trim_ascii_ws(&tok.bytes);
        if is_special(piece) {
            continue;
        }

        let raw_start = if tok.t0 >= 0 {
            tok.t0 as f64 / TICKS_PER_SECOND
        } else {
            seg_start
        };
        let raw_end = if tok.t1 >= tok.t0 && tok.t1 > 0 {
            tok.t1 as f64 / TICKS_PER_SECOND
        } else {
            raw_start + FALLBACK_TOKEN_DURATION
        };
        let start = raw_start.clamp(seg_start, hi);
        let end = raw_end.clamp(start, hi);

        let starts_new_word = tok.bytes[0].is_ascii_whitespace() || accs.is_empty();
        if starts_new_word {
            accs.push(WordAcc {
                bytes: piece.to_vec(),
                start,
                end,
                probability: tok.prob,
            });
        } else if let Some(last) = accs.last_mut() {
            last.bytes.extend_from_slice(piece);
            last.end = end.max(last.end).min(hi);
            last.probability = (last.probability + tok.prob) * 0.5;
        }
    }

    accs.into_iter()
        .map(|a| TranscriptWord {
            word: String::from_utf8_lossy(&a.bytes).into_owned(),
            start: a.start,
            end: a.end.max(a.start),
            probability: a.probability,
        })
        .collect()
}

#[cfg(test)]
mod tests;
