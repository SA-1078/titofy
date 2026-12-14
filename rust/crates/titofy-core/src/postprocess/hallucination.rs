// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Filtros de alucinaciones conocidas de Whisper.
//! Port de `backend/postprocess/hallucination.py`.

use std::sync::OnceLock;

use regex::Regex;

fn hallucination_regexes() -> &'static Vec<Regex> {
    static REGEXES: OnceLock<Vec<Regex>> = OnceLock::new();
    REGEXES.get_or_init(|| {
        [
            r"(?i)^letra de canci[oó]n",
            r"(?i)^transcripci[oó]n de la voz",
            r"(?i)^voz cantada",
            r"(?i)^paroles de chanson",
            r"(?i)^testo della canzone",
            r"(?i)^song lyrics",
            r"(?i)^precis(?:e|a) transcri",
            r"(?i)^[¡¿\s]*gracias por ver[\s.!¡¿?]*$",
            r"(?i)^thanks for watching[\s.!?]*$",
            r"(?i)^thank you for watching[\s.!?]*$",
            r"(?i)^suscr[ií]bete",
            r"(?i)^subscribe",
            r"(?i)^subtítulos? (?:por|de|realizados)",
            r"(?i)^subtitulado por",
            r"(?i)^subtitles? (?:by|created by)",
            r"(?i)^captions? (?:by|created by)",
            r"(?i)^transcri(?:pc|p)ci[oó]n por",
            r"(?i)^transcribed by",
            r"(?i)^traducci[oó]n por",
            r"(?i)^translated by",
            r"(?i)^copyright",
            r"(?i)^todos los derechos reservados",
            r"(?i)^all rights reserved",
            r"(?i)^www\.",
            r"(?i)^http",
            r"(?i)^visita nuestro canal",
            r"(?i)^s[ií]guenos en",
            r"(?i)^follow us on",
            r"^\.{2,}$",
            r"^\*+$",
            r"^-+$",
            r"^[♪♫🎵🎶\s]+$",
            r"(?i)^¡?suscr[ií]bete",
            r"(?i)^no te olvides de suscribirte",
            r"(?i)^dale like",
            r"(?i)^amigos de youtube",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("regex de alucinación inválido"))
        .collect()
    })
}

/// Número de repeticiones consecutivas de la misma unidad que se considera alucinación.
const REPEAT_PREFIX_COUNT: usize = 4;

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Equivalente exacto de la regex Python `(?i)^(\w+\s*)\1{3,}`: una unidad
/// `\w+\s*` repetida literalmente (sin distinguir mayúsculas) al menos 4 veces
/// seguidas al inicio. Los signos de puntuación rompen la unidad, así que
/// "No, no, no, no, no te vayas" NO coincide, mientras que "lalalala" y
/// "la la la la la" sí.
fn has_quad_word_prefix(text: &str) -> bool {
    let chars: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let word_run = chars.iter().take_while(|c| is_word_char(**c)).count();
    for w in 1..=word_run {
        let space_run = chars[w..].iter().take_while(|c| c.is_whitespace()).count();
        for s in 0..=space_run {
            let unit = &chars[..w + s];
            let needed = unit.len() * REPEAT_PREFIX_COUNT;
            if chars.len() >= needed
                && (1..REPEAT_PREFIX_COUNT).all(|k| &chars[k * unit.len()..(k + 1) * unit.len()] == unit)
            {
                return true;
            }
        }
    }
    false
}

/// Detecta si una línea corresponde a una alucinación típica de Whisper.
pub fn is_hallucination(text: &str) -> bool {
    let clean = text.trim();
    if clean.is_empty() || has_quad_word_prefix(clean) {
        return true;
    }
    hallucination_regexes().iter().any(|re| re.is_match(clean))
}

/// Descarta líneas demasiado cortas que solo contienen símbolos o menos de `min_chars` caracteres.
pub fn is_too_short(text: &str, min_chars: usize) -> bool {
    let count = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '♪' | '♫' | '🎵' | '🎶') && !c.is_whitespace())
        .count();
    count < min_chars
}

#[cfg(test)]
mod tests;
