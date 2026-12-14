// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Generación de variaciones de consulta para APIs de letras.

use std::collections::HashSet;

use regex::Regex;

use super::clean::clean_query;
use super::parse::split_artists;

/// Variación de consulta optimizada para APIs de letras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchVariation {
    pub artist: String,
    pub title: String,
    pub query: String,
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
