// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Limpieza, normalización de consultas y validación de compatibilidad para proveedores de letras.
//! Port directo con paridad completa de `backend/lyrics/normalizer.py`.

use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::fuzzy;

/// Variación de consulta optimizada para APIs de letras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchVariation {
    pub artist: String,
    pub title: String,
    pub query: String,
}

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

    let pipe_re = PIPE_RE.get_or_init(|| Regex::new(r"(?i)\s*[|/]{1,2}\s*[^|/]+$").unwrap());
    let feat_re = FEAT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\s*[\(\[]?\s*(?:feat\.?|ft\.?|featuring)\s+[^()\[\]]+[\)\]]?)").unwrap()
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

fn is_combining_mark(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

/// Redondea una duración en segundos al entero más cercano si es positiva.
pub fn round_duration(duration: Option<f64>) -> Option<i32> {
    duration.and_then(|d| if d > 0.0 { Some(d.round() as i32) } else { None })
}

/// Extrae `(artista, título)` a partir de un nombre de archivo o ruta.
pub fn extract_artist_title_from_filename(filepath_or_name: &str) -> (Option<String>, String) {
    static TRACK_NUM_RE: OnceLock<Regex> = OnceLock::new();
    let track_re = TRACK_NUM_RE.get_or_init(|| Regex::new(r"^\s*\d{1,3}\s*[-._\s]\s*").unwrap());

    let path = Path::new(filepath_or_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filepath_or_name);

    let name_cleaned = track_re.replace(stem, "").into_owned();

    for sep in [" - ", " _ "] {
        if let Some((left, right)) = name_cleaned.split_once(sep) {
            let artist = clean_query(Some(left));
            let title = clean_query(Some(right));
            let artist_opt = if artist.is_empty() { None } else { Some(artist) };
            let final_title = if title.is_empty() { name_cleaned } else { title };
            return (artist_opt, final_title);
        }
    }

    let title = clean_query(Some(&name_cleaned));
    (None, if title.is_empty() { stem.to_string() } else { title })
}

/// Separa múltiples artistas colaboradores (`_`, `,`, `/`, `|`, `&`, `and`, `y`, `x`, `feat.`, `ft.`).
pub fn split_artists(raw_artist: Option<&str>) -> Vec<String> {
    let Some(raw) = raw_artist else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    static SPLIT_RE: OnceLock<Regex> = OnceLock::new();
    let split_re = SPLIT_RE.get_or_init(|| {
        Regex::new(r"(?i)[,_/|]|\s+(?:&|and|y|x|feat\.?|ft\.?|featuring|with)\s+").unwrap()
    });

    // Preservar '_' como separador de artistas antes de clean_query si aparece junto a espacio
    let cleaned = clean_query(Some(raw));
    split_re
        .split(&cleaned)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Genera permutaciones ordenadas de artista/título para maximizar aciertos en APIs online.
pub fn generate_search_variations(artist: Option<&str>, title: &str) -> Vec<SearchVariation> {
    let clean_t = clean_query(Some(title));
    if clean_t.is_empty() {
        return Vec::new();
    }

    let mut variations = Vec::new();
    let mut seen = HashSet::new();

    let mut add_var = |a: &str, t: &str, q: String| {
        let key = format!("{}::{}::{}", a.to_lowercase(), t.to_lowercase(), q.to_lowercase());
        if seen.insert(key) {
            variations.push(SearchVariation {
                artist: a.to_string(),
                title: t.to_string(),
                query: q,
            });
        }
    };

    let artists = split_artists(artist);
    if !artists.is_empty() {
        let primary = &artists[0];
        add_var(primary, &clean_t, format!("{primary} {clean_t}").trim().to_string());

        if artists.len() > 1 {
            let all_joined = artists.join(", ");
            let amp_joined = artists.join(" & ");
            let space_joined = artists.join(" ");
            add_var(&all_joined, &clean_t, format!("{space_joined} {clean_t}").trim().to_string());
            add_var(&amp_joined, &clean_t, format!("{amp_joined} {clean_t}").trim().to_string());

            for sec in &artists[1..] {
                add_var(sec, &clean_t, format!("{sec} {clean_t}").trim().to_string());
            }
        }

        add_var(primary, &clean_t, format!("{clean_t} {primary}").trim().to_string());

        for a in &artists {
            for word in a.split_whitespace().filter(|w| w.chars().count() >= 4) {
                let esc = regex::escape(word);
                if let Ok(re) = Regex::new(&format!(r"(?i)\s*[-_–/|]\s*{esc}.*$")) {
                    let stripped = re.replace(&clean_t, "").trim().to_string();
                    if stripped.chars().count() >= 2 && stripped != clean_t {
                        add_var(primary, &stripped, format!("{primary} {stripped}").trim().to_string());
                        add_var("", &stripped, stripped.clone());
                    }
                }
            }
        }
    } else {
        add_var("", &clean_t, clean_t.clone());
    }

    variations
}

/// Verifica si un artista candidato corresponde al artista esperado (evita falsos positivos).
pub fn is_artist_compatible(expected_artist: Option<&str>, candidate_artist: Option<&str>) -> bool {
    let Some(exp) = expected_artist else {
        return true;
    };
    if exp.trim().is_empty() {
        return true;
    }

    let clean_exp = clean_query(Some(exp));
    let low_exp = clean_exp.to_lowercase();
    if clean_exp.is_empty()
        || matches!(low_exp.as_str(), "desconocido" | "unknown" | "varios" | "various")
    {
        return true;
    }

    let Some(cand) = candidate_artist else {
        return false;
    };
    if cand.trim().is_empty() {
        return false;
    }

    let norm_exp = normalize_for_match(Some(&clean_exp));
    let norm_cand = normalize_for_match(Some(cand));

    if norm_exp.is_empty() {
        return true;
    }
    if norm_cand.is_empty() {
        return false;
    }

    if norm_exp.contains(&norm_cand) || norm_cand.contains(&norm_exp) {
        return true;
    }

    let tokens_exp: Vec<&str> = norm_exp.split_whitespace().filter(|t| t.len() > 2).collect();
    let tokens_cand: HashSet<&str> = norm_cand.split_whitespace().collect();
    if !tokens_exp.is_empty() {
        let matches = tokens_exp.iter().filter(|t| tokens_cand.contains(**t)).count();
        if matches >= (tokens_exp.len() / 2).max(1) {
            return true;
        }
    }

    let score = fuzzy::ratio(&norm_exp, &norm_cand)
        .max(fuzzy::token_set_ratio(&norm_exp, &norm_cand))
        .max(fuzzy::partial_ratio(&norm_exp, &norm_cand));
    score >= 55.0
}

/// Comprueba que el alfabeto de la letra devuelta sea compatible con el idioma/alfabeto buscado.
pub fn is_lyrics_script_compatible(title_or_artist: &str, lyrics_text: &str) -> bool {
    if lyrics_text.trim().is_empty() {
        return false;
    }

    let is_cyrillic = |c: char| ('\u{0400}'..='\u{04FF}').contains(&c);
    let is_cjk = |c: char| {
        ('\u{4E00}'..='\u{9FFF}').contains(&c)
            || ('\u{3040}'..='\u{30FF}').contains(&c)
            || ('\u{AC00}'..='\u{D7AF}').contains(&c)
    };

    let mut cyrillic_chars = 0usize;
    let mut cjk_chars = 0usize;
    let mut total_alpha = 0usize;

    for c in lyrics_text.chars() {
        if is_cyrillic(c) {
            cyrillic_chars += 1;
            total_alpha += 1;
        } else if is_cjk(c) {
            cjk_chars += 1;
            total_alpha += 1;
        } else if c.is_ascii_alphabetic() {
            total_alpha += 1;
        }
    }

    if total_alpha > 20 {
        let query_has_cyrillic = title_or_artist.chars().any(is_cyrillic);
        let query_has_cjk = title_or_artist.chars().any(is_cjk);

        if !query_has_cyrillic && (cyrillic_chars as f64 / total_alpha as f64) > 0.15 {
            return false;
        }
        if !query_has_cjk && (cjk_chars as f64 / total_alpha as f64) > 0.25 {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_and_bitrate_noise() {
        assert_eq!(
            clean_query(Some("Silvestre Dangond - Cásate Conmigo (Official Video)(MP3_160K)")),
            "Silvestre Dangond - Cásate Conmigo"
        );
        assert_eq!(
            clean_query(Some("Song Name (1080P_HD) | Official Channel")),
            "Song Name"
        );
    }

    #[test]
    fn cleans_redundant_artist_and_descriptors() {
        let (a, t) = clean_song_metadata(Some("Winiaypa Grupo Musical"), Some("Ay Casi Casi - Winiaypa"));
        assert_eq!(a, "Winiaypa");
        assert_eq!(t, "Ay Casi Casi");
    }

    #[test]
    fn extracts_filename_artist_title() {
        let (a, t) = extract_artist_title_from_filename("01 - Corazón Serrano - En qué brazos estará (Video lyric)(MP3_160K).mp3");
        assert_eq!(a.as_deref(), Some("Corazón Serrano"));
        assert_eq!(t, "En qué brazos estará");
    }

    #[test]
    fn rejects_wrong_script_lyrics() {
        let latin = "Silvestre Dangond Casate Conmigo";
        let russian = "Привет мир это длинная песня на русском языке чтобы проверить фильтр алфавита";
        assert!(!is_lyrics_script_compatible(latin, russian));
        assert!(is_lyrics_script_compatible(latin, "Quiero decirte que te amo con todo mi corazón hoy"));
    }

    #[test]
    fn validates_artist_compatibility() {
        assert!(is_artist_compatible(Some("Silvestre Dangond"), Some("Silvestre Dangond & Nicky Jam")));
        assert!(!is_artist_compatible(Some("Silvestre Dangond"), Some("Metallica")));
    }
}
