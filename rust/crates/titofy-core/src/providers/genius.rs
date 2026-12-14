// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedor Nivel 2: Genius (API pública de búsqueda + extracción ligera HTML).
//! Port asíncrono de `backend/lyrics/providers/genius.py`.

use std::sync::OnceLock;

use regex::Regex;
use reqwest::Client;
use serde_json::Value;

use crate::models::{LyricData, LyricLine, LyricSource};
use crate::normalizer::{
    clean_query, generate_search_variations, is_artist_compatible, is_lyrics_script_compatible,
    is_title_compatible,
};

const SEARCH_URL: &str = "https://genius.com/api/search/multi";
const PROVIDER_NAME: &str = "Fuente 3";

struct SongHit {
    url: String,
    title: String,
    artist: String,
}

/// Busca letras en texto plano en Genius para alimentar Forced Alignment (Nivel 2).
pub async fn search(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    if clean_query(Some(title)).is_empty() {
        return None;
    }

    let variations = generate_search_variations(artist, title);
    for var in variations {
        let query = format!("{} {}", var.artist, var.title).trim().to_string();
        let Some(hit) = search_song(client, &query, &var.artist, &var.title).await else {
            continue;
        };

        if let Some(raw_lyrics) = scrape_lyrics(client, &hit.url).await {
            if !is_lyrics_script_compatible(&query, &raw_lyrics) {
                continue;
            }
            let lines = clean_genius_lines(&raw_lyrics);
            if !lines.is_empty() {
                let plain = lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                return Some(LyricData {
                    title: if hit.title.is_empty() { var.title } else { hit.title },
                    artist: if hit.artist.is_empty() { var.artist } else { hit.artist },
                    duration,
                    language: None,
                    source: LyricSource::OnlineAligned,
                    lines,
                    plain_lyrics: Some(plain),
                    album: None,
                    provider: Some(PROVIDER_NAME.to_string()),
                    metadata: Default::default(),
                });
            }
        }
    }

    None
}

async fn search_song(
    client: &Client,
    query: &str,
    expected_artist: &str,
    expected_title: &str,
) -> Option<SongHit> {
    let resp = client
        .get(SEARCH_URL)
        .query(&[("q", query)])
        .header(reqwest::header::USER_AGENT, super::BROWSER_USER_AGENT)
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let data: Value = resp.json().await.ok()?;
    let sections = data.get("response")?.get("sections")?.as_array()?;
    for section in sections {
        if section.get("type").and_then(Value::as_str) != Some("song") {
            continue;
        }
        let Some(hits) = section.get("hits").and_then(Value::as_array) else {
            continue;
        };
        for hit in hits {
            let Some(result) = hit.get("result") else {
                continue;
            };
            let cand_artist = result
                .get("primary_artist")
                .and_then(|a| a.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let cand_title = result.get("title").and_then(Value::as_str).unwrap_or("");
            let url = result.get("url").and_then(Value::as_str).unwrap_or("");

            if url.is_empty() {
                continue;
            }
            if !expected_artist.is_empty()
                && !is_artist_compatible(Some(expected_artist), Some(cand_artist))
            {
                continue;
            }
            if !is_title_compatible(expected_title, cand_title) {
                continue;
            }
            return Some(SongHit {
                url: url.to_string(),
                title: cand_title.to_string(),
                artist: cand_artist.to_string(),
            });
        }
    }
    None
}

async fn scrape_lyrics(client: &Client, page_url: &str) -> Option<String> {
    let resp = client
        .get(page_url)
        .header(reqwest::header::USER_AGENT, super::BROWSER_USER_AGENT)
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let html = resp.text().await.ok()?;
    extract_lyrics_from_html(&html)
}

pub(crate) fn extract_lyrics_from_html(raw_html: &str) -> Option<String> {
    static BR_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();

    let br_re = BR_RE.get_or_init(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());

    let mut chunks = extract_div_contents(raw_html, r#"<div[^>]*data-lyrics-container="true"[^>]*>"#);
    if chunks.is_empty() {
        chunks = extract_div_contents(raw_html, r#"<div[^>]*class="lyrics"[^>]*>"#);
    }
    if chunks.is_empty() {
        return None;
    }

    let combined = chunks.join("\n");
    let with_newlines = br_re.replace_all(&combined, "\n");
    let stripped = tag_re.replace_all(&with_newlines, "");
    let decoded = html_escape::decode_html_entities(&stripped);

    let cleaned: Vec<&str> = decoded
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.join("\n"))
    }
}

/// Devuelve el contenido interior de cada `<div>` que abre con `open_tag_pattern`,
/// contando `<div>` anidados hasta su `</div>` de cierre real (un `.*?</div>` perezoso
/// cortaba la letra en el primer `</div>` interior, p. ej. bloques de anotaciones).
pub(crate) fn extract_div_contents<'a>(html: &'a str, open_tag_pattern: &str) -> Vec<&'a str> {
    static DIV_TAG_RE: OnceLock<Regex> = OnceLock::new();
    let div_re = DIV_TAG_RE.get_or_init(|| Regex::new(r"(?i)<(/?)div\b[^>]*>").unwrap());
    let Ok(open_re) = Regex::new(&format!("(?is){open_tag_pattern}")) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(open) = open_re.find_at(html, pos) {
        let inner_start = open.end();
        let mut depth = 1usize;
        let mut inner_end = None;
        let mut next_pos = html.len();
        for tag in div_re.find_iter(&html[inner_start..]) {
            if tag.as_str().starts_with("</") {
                depth -= 1;
                if depth == 0 {
                    inner_end = Some(inner_start + tag.start());
                    next_pos = inner_start + tag.end();
                    break;
                }
            } else {
                depth += 1;
            }
        }
        // Sin cierre equilibrado: se toma hasta el final del documento.
        out.push(&html[inner_start..inner_end.unwrap_or(html.len())]);
        pos = next_pos;
    }
    out
}

fn clean_genius_lines(raw: &str) -> Vec<LyricLine> {
    static CONTRIB_RE: OnceLock<Regex> = OnceLock::new();
    static LYRICS_HEADER_RE: OnceLock<Regex> = OnceLock::new();
    static NOISE_RE: OnceLock<Regex> = OnceLock::new();

    let contrib_re = CONTRIB_RE.get_or_init(|| Regex::new(r"(?i)^\d+\s*contributors?").unwrap());
    let header_re = LYRICS_HEADER_RE.get_or_init(|| Regex::new(r"(?i)^.*lyrics$").unwrap());
    let noise_re = NOISE_RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:embed|\d+embed|you might also like|share|translations.*)$").unwrap()
    });

    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| !contrib_re.is_match(l) && !header_re.is_match(l) && !noise_re.is_match(l))
        .filter(|l| !(l.starts_with('[') && l.ends_with(']')))
        .map(|l| LyricLine {
            text: l.to_string(),
            start: None,
            end: None,
            words: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
