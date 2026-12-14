// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Validación de compatibilidad de artista y alfabeto entre consulta y resultado.

use std::collections::HashSet;

use super::clean::{clean_query, normalize_for_match};
use crate::fuzzy;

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

    let tokens_exp: Vec<&str> = norm_exp.split_whitespace().filter(|t| t.chars().count() > 2).collect();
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

/// Verifica que el título devuelto por un proveedor corresponde al buscado (evita que
/// Genius/Lyrist devuelvan *otra* canción del mismo artista). Acepta igualdad, contención
/// ("Hello" vs "Hello (Remastered)") o alta similitud; si el candidato no trae título no
/// hay forma de validar y se acepta.
pub fn is_title_compatible(expected_title: &str, candidate_title: &str) -> bool {
    let norm_exp = normalize_for_match(Some(expected_title));
    let norm_cand = normalize_for_match(Some(candidate_title));
    if norm_exp.is_empty() || norm_cand.is_empty() {
        return true;
    }
    if norm_exp == norm_cand {
        return true;
    }
    let (short, long) = if norm_exp.len() <= norm_cand.len() {
        (&norm_exp, &norm_cand)
    } else {
        (&norm_cand, &norm_exp)
    };
    // Contención por palabras completas (no "art" dentro de "party").
    let padded_long = format!(" {long} ");
    if short.chars().count() >= 3 && padded_long.contains(&format!(" {short} ")) {
        return true;
    }
    fuzzy::ratio(&norm_exp, &norm_cand) >= 70.0
        || fuzzy::token_set_ratio(&norm_exp, &norm_cand) >= 90.0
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
