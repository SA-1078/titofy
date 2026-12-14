// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Normalización y limpieza de texto transcrito.

use std::sync::OnceLock;

use regex::Regex;

/// Normaliza texto para comparación de duplicados: minúsculas y sin puntuación extra.
pub fn normalize_text(text: &str) -> String {
    static PUNCT_RE: OnceLock<Regex> = OnceLock::new();
    let punct_re = PUNCT_RE.get_or_init(|| Regex::new(r#"[¿¡!?,.:;"'…\-–—]"#).unwrap());

    let lowered = text.to_lowercase();
    let stripped = punct_re.replace_all(lowered.trim(), "");
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Elimina repeticiones excesivas dentro de un mismo segmento (3+ veces consecutivas).
pub fn clean_intra_repetition(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 6 {
        return text.to_string();
    }

    let lower_full = text.to_lowercase();
    let max_phrase = 9.min(words.len() / 2 + 1);
    let mut best_phrase: Option<String> = None;
    let mut best_coverage = 0.0_f64;

    for phrase_len in 2..max_phrase {
        let phrase = words[..phrase_len].join(" ");
        let phrase_lower = phrase.to_lowercase();
        let needle = phrase_lower.trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace());
        if needle.is_empty() {
            continue;
        }

        let mut count = 0usize;
        let mut pos = 0usize;
        while let Some(idx) = lower_full[pos..].find(needle) {
            count += 1;
            pos += idx + needle.len();
        }

        if count >= 3 {
            let coverage = (count * needle.len()) as f64 / lower_full.len().max(1) as f64;
            if coverage > 0.5 && coverage > best_coverage {
                best_phrase = Some(
                    phrase
                        .trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace())
                        .to_string(),
                );
                best_coverage = coverage;
            }
        }
    }

    best_phrase.unwrap_or_else(|| text.to_string())
}

/// Símbolos musicales que Whisper emite alrededor de la letra cantada.
const MUSIC_SYMBOLS: [char; 4] = ['♪', '♫', '🎵', '🎶'];

/// Normaliza una línea que es *únicamente* una etiqueta musical a `(música)`.
///
/// Solo se considera etiqueta cuando la línea completa es la palabra
/// "music"/"música" (con o sin signos/corchetes alrededor) o solo símbolos
/// musicales. Una línea de letra que contiene la palabra (p. ej. "La música es
/// mi vida") se conserva intacta.
pub fn normalize_music_tags(text: &str) -> String {
    static SYMBOLS_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    let symbols_re = SYMBOLS_RE.get_or_init(|| Regex::new(r"^[♪♫🎵🎶\s\-–—\.]+$").unwrap());
    let tag_re = TAG_RE.get_or_init(|| {
        Regex::new(r"(?i)^[^\p{L}\p{N}]*(?:music|m[uú]sica)[^\p{L}\p{N}]*$").unwrap()
    });

    let stripped = text.trim();
    if tag_re.is_match(stripped) || symbols_re.is_match(stripped) {
        return "(música)".to_string();
    }
    text.to_string()
}

/// Limpia el texto transcrito normalizando etiquetas musicales y descartando scripts ajenos.
pub fn clean_transcribed_text(text: &str, lang: &str) -> String {
    static MUSIC_RE: OnceLock<Regex> = OnceLock::new();
    static MUSIC_DESC_RE: OnceLock<Regex> = OnceLock::new();
    static RESIDUAL_RE: OnceLock<Regex> = OnceLock::new();
    static BRACKETS_RE: OnceLock<Regex> = OnceLock::new();
    static FOREIGN_RE: OnceLock<Regex> = OnceLock::new();

    let music_re = MUSIC_RE.get_or_init(|| {
        Regex::new(r"(?i)(\[\s*music\s*\]|\(\s*music\s*\)|\(\s*música\s*\)|\[\s*música\s*\])")
            .unwrap()
    });
    let music_desc_re = MUSIC_DESC_RE.get_or_init(|| {
        Regex::new(r"(?i)\(música\)\s*(?:de\s+cierre|instrumental|de\s+fondo|de\s+salida|de\s+entrada|de\s+intro|de\s+outro|de\s+apertura|de\s+transición|suave|lenta|rápida|alegre|triste)[.!,;]*")
            .unwrap()
    });
    let residual_re =
        RESIDUAL_RE.get_or_init(|| Regex::new(r"(?i)^\s*\(música\)\s+(.{1,20})\s*$").unwrap());
    let brackets_re = BRACKETS_RE.get_or_init(|| Regex::new(r"\[[^\]]*\]").unwrap());
    let foreign_re = FOREIGN_RE
        .get_or_init(|| Regex::new(r"[\u{4e00}-\u{9fff}\u{3040}-\u{30ff}\u{ac00}-\u{d7af}\u{0400}-\u{04ff}]").unwrap());

    let mut out = music_re.replace_all(text, "(música)").into_owned();

    // `♪ letra ♪`: los símbolos rodean la letra cantada. Se eliminan y se
    // conserva el texto; solo si no queda nada alfanumérico es una etiqueta.
    if out.chars().any(|c| MUSIC_SYMBOLS.contains(&c)) {
        let without_symbols: String =
            out.chars().filter(|c| !MUSIC_SYMBOLS.contains(c)).collect();
        out = if without_symbols.chars().any(|c| c.is_alphanumeric()) {
            without_symbols
        } else {
            "(música)".to_string()
        };
    }

    out = music_desc_re.replace_all(&out, "(música)").into_owned();

    if let Some(caps) = residual_re.captures(&out) {
        let residual = caps[1].trim().trim_end_matches('.');
        if residual.split_whitespace().count() <= 3 {
            out = "(música)".to_string();
        }
    }

    out = brackets_re
        .replace_all(&out, |caps: &regex::Captures<'_>| {
            let inner = caps[0].trim_matches(|c| c == '[' || c == ']').trim().to_lowercase();
            if inner == "música" {
                caps[0].to_string()
            } else {
                String::new()
            }
        })
        .into_owned();

    if matches!(lang, "es" | "en" | "pt" | "fr" | "it" | "de" | "auto") {
        out = foreign_re.replace_all(&out, "").into_owned();
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
