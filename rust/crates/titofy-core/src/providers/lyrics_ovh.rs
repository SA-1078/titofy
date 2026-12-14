// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedor Nivel 2: Lyrics.ovh (`https://api.lyrics.ovh`).
//! Port asíncrono de `backend/lyrics/providers/lyrics_ovh.py`.

use reqwest::Client;
use serde::Deserialize;

use crate::fuzzy;
use crate::models::{LyricData, LyricLine, LyricSource};
use crate::normalizer::{
    clean_query, generate_search_variations, is_lyrics_script_compatible, normalize_for_match,
};

const BASE_URL: &str = "https://api.lyrics.ovh";
const PROVIDER_NAME: &str = "Fuente 3";

#[derive(Debug, Deserialize)]
struct V1Response {
    lyrics: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SuggestResponse {
    #[serde(default)]
    data: Vec<SuggestItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct SuggestItem {
    #[serde(default)]
    title: String,
    artist: Option<SuggestArtist>,
}

#[derive(Debug, Clone, Deserialize)]
struct SuggestArtist {
    #[serde(default)]
    name: String,
}

/// Busca letras en texto plano en Lyrics.ovh (`/v1/{artist}/{title}` y fallback `/suggest/{query}`).
pub async fn search(
    client: &Client,
    artist: Option<&str>,
    title: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let clean_artist = clean_query(artist);
    let clean_title = clean_query(Some(title));
    if clean_title.is_empty() {
        return None;
    }

    let variations = generate_search_variations(artist, title);
    for var in variations {
        let fallback_artist = if clean_artist.is_empty() { &var.artist } else { &clean_artist };

        if !var.artist.is_empty() {
            if let Some(lyrics) = fetch_v1(client, &var.artist, &var.title).await {
                if let Some(data) = build_lyric_data(&clean_title, fallback_artist, &lyrics, duration) {
                    return Some(data);
                }
            }
        }

        if let Some((s_artist, s_title)) =
            fetch_suggest(client, &var.query, &clean_title, fallback_artist).await
        {
            if let Some(lyrics) = fetch_v1(client, &s_artist, &s_title).await {
                if let Some(data) = build_lyric_data(&s_title, &s_artist, &lyrics, duration) {
                    return Some(data);
                }
            }
        }
    }

    None
}

async fn fetch_v1(client: &Client, artist: &str, title: &str) -> Option<String> {
    let enc_a = urlencoding::encode(artist);
    let enc_t = urlencoding::encode(title);
    let url = format!("{BASE_URL}/v1/{enc_a}/{enc_t}");

    let resp = client.get(&url).header("Accept", "application/json").send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: V1Response = resp.json().await.ok()?;
    data.lyrics
        .map(|s| strip_ovh_header(&s))
        .filter(|s| !s.is_empty())
}

/// Quita la primera línea de relleno "Paroles de la chanson X par Y" que Lyrics.ovh antepone
/// a muchas letras (no forma parte de la canción).
pub(crate) fn strip_ovh_header(raw: &str) -> String {
    let trimmed = raw.trim();
    let (first, rest) = match trimmed.split_once('\n') {
        Some((f, r)) => (f, r),
        None => (trimmed, ""),
    };
    let low = first.trim().to_lowercase();
    if low.starts_with("paroles de la chanson") && low.contains(" par ") {
        rest.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

async fn fetch_suggest(
    client: &Client,
    query: &str,
    target_title: &str,
    target_artist: &str,
) -> Option<(String, String)> {
    let enc_q = urlencoding::encode(query);
    let url = format!("{BASE_URL}/suggest/{enc_q}");

    let resp = client.get(&url).header("Accept", "application/json").send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: SuggestResponse = resp.json().await.ok()?;
    if data.data.is_empty() {
        return None;
    }

    let target_title_norm = normalize_for_match(Some(target_title));
    let target_artist_norm = normalize_for_match(if target_artist.is_empty() {
        None
    } else {
        Some(target_artist)
    });

    let mut best: Option<(String, String)> = None;
    let mut best_score = -1.0_f64;

    for item in data.data.into_iter().take(6) {
        let item_artist = item.artist.map(|a| a.name).unwrap_or_default();
        let it_norm = normalize_for_match(Some(&item.title));
        let ia_norm = normalize_for_match(Some(&item_artist));

        let title_sim = fuzzy::ratio(&target_title_norm, &it_norm)
            .max(fuzzy::token_set_ratio(&target_title_norm, &it_norm));
        let artist_sim = if !target_artist_norm.is_empty() {
            fuzzy::ratio(&target_artist_norm, &ia_norm)
                .max(fuzzy::token_set_ratio(&target_artist_norm, &ia_norm))
        } else {
            100.0
        };

        let score = title_sim * 0.6 + artist_sim * 0.4;
        if score > best_score && score >= 60.0 {
            best_score = score;
            best = Some((
                if item_artist.is_empty() {
                    target_artist.to_string()
                } else {
                    item_artist
                },
                if item.title.is_empty() {
                    target_title.to_string()
                } else {
                    item.title
                },
            ));
        }
    }

    best
}

fn build_lyric_data(
    title: &str,
    artist: &str,
    plain_lyrics: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    if !is_lyrics_script_compatible(&format!("{artist} {title}"), plain_lyrics) {
        return None;
    }

    let lines: Vec<LyricLine> = plain_lyrics
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| LyricLine {
            text: l.to_string(),
            start: None,
            end: None,
            words: Vec::new(),
        })
        .collect();
    if lines.is_empty() {
        return None;
    }

    Some(LyricData {
        title: title.to_string(),
        artist: artist.to_string(),
        duration,
        language: None,
        source: LyricSource::OnlineAligned,
        lines,
        plain_lyrics: Some(plain_lyrics.to_string()),
        album: None,
        provider: Some(PROVIDER_NAME.to_string()),
        metadata: Default::default(),
    })
}

#[cfg(test)]
mod tests;
