// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Métricas de similitud difusa en escala 0.0..=100.0 equivalentes a `rapidfuzz.fuzz` de Python.

use std::collections::BTreeSet;

use rapidfuzz::fuzz;

/// Similitud estándar de Levenshtein normalizada (`0.0..=100.0`).
pub fn ratio(a: &str, b: &str) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 100.0;
    }
    fuzz::ratio(a.chars(), b.chars()) * 100.0
}

/// Similitud parcial deslizando la cadena más corta sobre la más larga (`0.0..=100.0`).
pub fn partial_ratio(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let (shorter, longer) = if a_chars.len() <= b_chars.len() {
        (&a_chars, &b_chars)
    } else {
        (&b_chars, &a_chars)
    };

    let win = shorter.len();
    if win == longer.len() {
        return fuzz::ratio(shorter.iter().copied(), longer.iter().copied()) * 100.0;
    }

    let mut best = 0.0_f64;
    for start in 0..=(longer.len() - win) {
        let score =
            fuzz::ratio(shorter.iter().copied(), longer[start..start + win].iter().copied())
                * 100.0;
        if score > best {
            best = score;
            if best >= 99.9 {
                break;
            }
        }
    }
    best
}

/// Ordena alfabéticamente las palabras de ambas cadenas antes de comparar (`0.0..=100.0`).
pub fn token_sort_ratio(a: &str, b: &str) -> f64 {
    let mut ta: Vec<&str> = a.split_whitespace().collect();
    let mut tb: Vec<&str> = b.split_whitespace().collect();
    ta.sort_unstable();
    tb.sort_unstable();
    ratio(&ta.join(" "), &tb.join(" "))
}

/// Compara conjuntos de tokens ignorando duplicados y palabras extra (`0.0..=100.0`).
pub fn token_set_ratio(a: &str, b: &str) -> f64 {
    let set_a: BTreeSet<&str> = a.split_whitespace().collect();
    let set_b: BTreeSet<&str> = b.split_whitespace().collect();

    if set_a.is_empty() && set_b.is_empty() {
        return 100.0;
    }
    if set_a.is_empty() || set_b.is_empty() {
        return 0.0;
    }

    let inter: Vec<&str> = set_a.intersection(&set_b).copied().collect();
    let diff_ab: Vec<&str> = set_a.difference(&set_b).copied().collect();
    let diff_ba: Vec<&str> = set_b.difference(&set_a).copied().collect();

    let sect = inter.join(" ");
    let comb_a = if sect.is_empty() {
        diff_ab.join(" ")
    } else if diff_ab.is_empty() {
        sect.clone()
    } else {
        format!("{sect} {}", diff_ab.join(" "))
    };
    let comb_b = if sect.is_empty() {
        diff_ba.join(" ")
    } else if diff_ba.is_empty() {
        sect.clone()
    } else {
        format!("{sect} {}", diff_ba.join(" "))
    };

    if sect.is_empty() {
        ratio(&comb_a, &comb_b)
    } else {
        ratio(&sect, &comb_a)
            .max(ratio(&sect, &comb_b))
            .max(ratio(&comb_a, &comb_b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_metrics_match_expected_ranges() {
        assert!((ratio("silvestre dangond", "silvestre dangond") - 100.0).abs() < 0.01);
        assert!(partial_ratio("dangond", "silvestre dangond y nicky jam") > 99.0);
        assert!(token_sort_ratio("jam nicky", "nicky jam") > 99.0);
        assert!(token_set_ratio("silvestre dangond", "silvestre dangond nicky jam") > 99.0);
    }
}
