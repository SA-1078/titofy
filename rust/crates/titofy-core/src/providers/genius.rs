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
        let Some(hit) = search_song(client, &query, &var.artist).await else {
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

async fn search_song(client: &Client, query: &str, expected_artist: &str) -> Option<SongHit> {
    let resp = client
        .get(SEARCH_URL)
        .query(&[("q", query)])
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
    static CONTAINER_RE: OnceLock<Regex> = OnceLock::new();
    static LEGACY_RE: OnceLock<Regex> = OnceLock::new();
    static BR_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();

    let container_re = CONTAINER_RE
        .get_or_init(|| Regex::new(r#"(?s)<div[^>]*data-lyrics-container="true"[^>]*>(.*?)</div>"#).unwrap());
    let legacy_re =
        LEGACY_RE.get_or_init(|| Regex::new(r#"(?s)<div[^>]*class="lyrics"[^>]*>(.*?)</div>"#).unwrap());
    let br_re = BR_RE.get_or_init(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());

    let mut chunks: Vec<&str> = container_re
        .captures_iter(raw_html)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    if chunks.is_empty() {
        chunks = legacy_re
            .captures_iter(raw_html)
            .filter_map(|c| c.get(1).map(|m| m.as_str()))
            .collect();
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
mod tests {
    use super::*;

    #[test]
    fn extracts_and_cleans_genius_html_containers() {
        let html = r#"<div data-lyrics-container="true">[Coro]<br/>Cásate conmigo &amp; sé feliz<br>Por siempre</div>"#;
        let raw = extract_lyrics_from_html(html).unwrap();
        let lines = clean_genius_lines(&raw);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Cásate conmigo & sé feliz");
        assert_eq!(lines[1].text, "Por siempre");
    }
}
