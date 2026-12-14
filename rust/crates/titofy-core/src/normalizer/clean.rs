// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Limpieza de títulos/artistas y normalización para comparación.

use std::sync::OnceLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

fn noise_patterns() -> &'static Vec<Regex> {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"(?i)\((?:official\s*(?:video|audio|music\s*video|lyric\s*video|visualizer)|video\s*oficial|audio\s*oficial|video\s*con\s*letra|letra\s*oficial|visualizer|letra|lyrics)\)",
            r"(?i)\[(?:official\s*(?:video|audio|music\s*video|lyric\s*video|visualizer)|video\s*oficial|audio\s*oficial|video\s*con\s*letra|letra\s*oficial|visualizer|letra|lyrics)\]",
            r"(?i)【(?:official\s*(?:video|audio|music\s*video|lyric\s*video)|video\s*oficial|mv|pv|letra)】",
            r"(?i)「(?:official\s*(?:video|audio|music\s*video|lyric\s*video)|video\s*oficial|mv|pv|letra)」",
            r"(?i)\((?:remastered|remaster|remasterizado|anniversary\s*edition|deluxe\s*edition|bonus\s*track|\d{4}\s*remaster)\s*\d*\)",
            r"(?i)\[(?:remastered|remaster|remasterizado|anniversary\s*edition|deluxe\s*edition|bonus\s*track|\d{4}\s*remaster)\s*\d*\]",
            r"(?i)\((?:live|en\s*vivo|acoustic|en\s*directo|acustico|acoustic\s*version|live\s*at\s*[^()\[\]]+)\s*\d*\)",
            r"(?i)\[(?:live|en\s*vivo|acoustic|en\s*directo|acustico|acoustic\s*version|live\s*at\s*[^()\[\]]+)\s*\d*\]",
            r"(?i)\((?:slowed\s*(?:\+|and|&)\s*reverb|sped\s*up|speed\s*up|nightcore)\)",
            r"(?i)\[(?:slowed\s*(?:\+|and|&)\s*reverb|sped\s*up|speed\s*up|nightcore)\]",
            r"(?i)\((?:prod\.?|produced\s*by)\s+[^()\[\]]+\)",
            r"(?i)\[(?:prod\.?|produced\s*by)\s+[^()\[\]]+\]",
            r"(?i)[\(\[](?:mp3|flac|wav|m4a|aac|ogg|wma)[_\-\s]*\d+k?\w*[\)\]]",
            r"(?i)[\(\[]\d+\s*k(?:bps)?[\)\]]",
            r"(?i)[\(\[](?:4k|hd|hq|1080p|720p|480p|360p|audio|video)[_\-\s\w]*[\)\]]",
            r"(?i)[\(\[]\d{3,4}p[_\-\s\w]*[\)\]]",
            r"(?i)-\s*(?:single\s*version|radio\s*edit|album\s*version|original\s*mix|extended\s*mix|deluxe|explicit)",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("regex de ruido inválido"))
        .collect()
    })
}

fn replace_inner_underscores(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    for i in 0..chars.len() {
        if chars[i] == '_'
            && i > 0
            && i + 1 < chars.len()
            && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')
            && (chars[i + 1].is_alphanumeric() || chars[i + 1] == '_')
        {
            out.push(' ');
        } else {
            out.push(chars[i]);
        }
    }
    out
}

/// Limpia un título o artista removiendo tags de YouTube, bitrate (`MP3_160K`), remaster y features.
pub fn clean_query(text: Option<&str>) -> String {
    let Some(raw) = text else {
        return String::new();
    };
    if raw.is_empty() {
        return String::new();
    }

    static PIPE_RE: OnceLock<Regex> = OnceLock::new();
    static FEAT_RE: OnceLock<Regex> = OnceLock::new();
    static EMPTY_BRACKETS_RE: OnceLock<Regex> = OnceLock::new();
    static TRAILING_SEP_RE: OnceLock<Regex> = OnceLock::new();
    static SPACES_RE: OnceLock<Regex> = OnceLock::new();

    let pipe_re = PIPE_RE.get_or_init(|| Regex::new(r"(?i)\s+[|/]{1,2}\s+[^|/]+$").unwrap());
    let feat_re = FEAT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\s*[\(\[]?\s*\b(?:featuring|feat|ft)\b\.?\s+[^()\[\]]+[\)\]]?)").unwrap()
    });
    let empty_brackets =
        EMPTY_BRACKETS_RE.get_or_init(|| Regex::new(r"[\(\[【「]\s*[\)\]】」]").unwrap());
    let trailing_sep = TRAILING_SEP_RE.get_or_init(|| Regex::new(r"[\s\-_/|]+$").unwrap());
    let spaces_re = SPACES_RE.get_or_init(|| Regex::new(r"\s+").unwrap());

    let mut cleaned = pipe_re.replace_all(raw, "").into_owned();
    for pat in noise_patterns() {
        cleaned = pat.replace_all(&cleaned, "").into_owned();
    }
    cleaned = feat_re.replace_all(&cleaned, "").into_owned();
    cleaned = replace_inner_underscores(&cleaned);
    cleaned = empty_brackets.replace_all(&cleaned, "").into_owned();
    cleaned = trailing_sep.replace_all(&cleaned, "").into_owned();
    spaces_re.replace_all(&cleaned, " ").trim().to_string()
}

/// Limpia el nombre del artista eliminando descriptores genéricos (`grupo musical`, `orquesta`, etc.).
pub fn clean_artist(artist: Option<&str>) -> String {
    let Some(raw) = artist else {
        return String::new();
    };
    if raw.is_empty() {
        return String::new();
    }
    static DESC_RE: OnceLock<Regex> = OnceLock::new();
    static SPACES_RE: OnceLock<Regex> = OnceLock::new();

    let desc_re = DESC_RE.get_or_init(|| {
        Regex::new(r"(?i)\s*[-_–,/|]?\s*\b(?:grupo\s+musical|orquesta|banda\s+musical|conjunto|music\s+group|musical\s+group|agrupacion\s+musical|agrupación\s+musical)\b\s*[-_–,/|]?").unwrap()
    });
    let spaces_re = SPACES_RE.get_or_init(|| Regex::new(r"\s+").unwrap());

    let cleaned = clean_query(Some(raw));
    let cleaned = desc_re.replace_all(&cleaned, "");
    spaces_re.replace_all(&cleaned, " ").trim().to_string()
}

/// Normaliza el par `(artista, título)` recortando nombres de artista redundantes dentro del título.
pub fn clean_song_metadata(artist: Option<&str>, title: Option<&str>) -> (String, String) {
    let c_artist = clean_artist(artist);
    let mut c_title = clean_query(title);

    if !c_artist.is_empty() && !c_title.is_empty() {
        let esc = regex::escape(&c_artist);
        if let Ok(re_end) = Regex::new(&format!(r"(?i)\s*[-_–/|:]\s*{esc}\s*$")) {
            c_title = re_end.replace(&c_title, "").trim().to_string();
        }
        if let Ok(re_start) = Regex::new(&format!(r"(?i)^\s*{esc}\s*[-_–/|:]\s*")) {
            c_title = re_start.replace(&c_title, "").trim().to_string();
        }

        if let Some(first_word) = c_artist.split_whitespace().next() {
            if first_word.chars().count() >= 4 {
                let esc_first = regex::escape(first_word);
                if let Ok(re_first) = Regex::new(&format!(r"(?i)\s*[-_–/|:]\s*{esc_first}\s*$")) {
                    c_title = re_first.replace(&c_title, "").trim().to_string();
                }
            }
        }
    }

    (c_artist, c_title)
}

/// Normaliza un texto para comparación: minúsculas, sin acentos ni signos de puntuación.
pub fn normalize_for_match(text: Option<&str>) -> String {
    let cleaned = clean_query(text).to_lowercase();
    if cleaned.is_empty() {
        return String::new();
    }

    let without_accents: String = cleaned
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect();

    without_accents
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Marcas combinantes que se descartan al comparar. Tabla ampliada: además de los
/// diacríticos latinos, cubre cirílico, hebreo (niqqud), árabe (harakat), la
/// dakuten/handakuten japonesa combinante (U+3099/U+309A) y selectores de variación.
pub(crate) fn is_combining_mark(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F        // Diacríticos combinantes
        | 0x0483..=0x0489      // Cirílico combinante
        | 0x0591..=0x05BD      // Hebreo: acentos y puntos
        | 0x05BF
        | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5
        | 0x05C7
        | 0x0610..=0x061A      // Árabe: signos coránicos
        | 0x064B..=0x065F      // Árabe: harakat (fatha, damma, shadda...)
        | 0x0670               // Árabe: alef superscrito
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0x3099..=0x309A      // Japonés: dakuten / handakuten combinantes
        | 0xFE00..=0xFE0F      // Selectores de variación
        | 0xFE20..=0xFE2F
    )
}

/// Redondea una duración en segundos al entero más cercano si es positiva.
pub fn round_duration(duration: Option<f64>) -> Option<i32> {
    duration.and_then(|d| if d > 0.0 { Some(d.round() as i32) } else { None })
}
