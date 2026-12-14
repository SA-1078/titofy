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
            r"(?i)^gracias por ver$",
            r"(?i)^thanks for watching$",
            r"(?i)^thank you for watching$",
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

/// Detecta repeticiones excesivas de una misma palabra al inicio (equivalente a `^(\w+\s*)\1{3,}`).
fn has_quad_word_prefix(text: &str) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .take(4)
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    words.len() >= 4 && words[0] == words[1] && words[1] == words[2] && words[2] == words[3]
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
mod tests {
    use super::*;

    #[test]
    fn filters_known_hallucinations() {
        assert!(is_hallucination("Gracias por ver"));
        assert!(is_hallucination("Subtítulos por Amara.org"));
        assert!(is_hallucination("la la la la la"));
        assert!(is_hallucination("♪ ♫ ♪"));
        assert!(!is_hallucination("Quiero decirte que te amo"));
    }

    #[test]
    fn detects_short_lines() {
        assert!(is_too_short("♪ a", 2));
        assert!(!is_too_short("Hola", 2));
    }
}
