// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedor Nivel 2: Lyrist REST API (`https://lyrist.vercel.app/api`).
//! Port asíncrono de `backend/lyrics/providers/lyrist.py`.

use reqwest::Client;
use serde::Deserialize;

use crate::models::{LyricData, LyricLine, LyricSource};
use crate::normalizer::{
    clean_query, generate_search_variations, is_artist_compatible, is_lyrics_script_compatible,
    is_title_compatible,
};

const BASE_URL: &str = "https://lyrist.vercel.app/api";
const PROVIDER_NAME: &str = "Fuente 3";

#[derive(Debug, Deserialize)]
struct LyristResponse {
    lyrics: Option<String>,
    title: Option<String>,
    artist: Option<String>,
    error: Option<serde_json::Value>,
}

/// Busca letras en texto plano en Lyrist REST API.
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
        let enc_title = urlencoding::encode(&var.title);
        let url = if !var.artist.is_empty() {
            let enc_artist = urlencoding::encode(&var.artist);
            format!("{BASE_URL}/{enc_title}/{enc_artist}")
        } else {
            format!("{BASE_URL}/{enc_title}")
        };

        if let Some(resp) = fetch_url(client, &url).await {
            if let Some(data) = parse_response(resp, &var.title, &var.artist, duration) {
                return Some(data);
            }
        }
    }

    None
}

async fn fetch_url(client: &Client, url: &str) -> Option<LyristResponse> {
    let resp = client.get(url).header("Accept", "application/json").send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: LyristResponse = resp.json().await.ok()?;
    if data.error.is_some() {
        return None;
    }
    Some(data)
}

pub(crate) fn parse_response(
    data: LyristResponse,
    fallback_title: &str,
    fallback_artist: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let lyrics_text = data.lyrics?.trim().to_string();
    if lyrics_text.is_empty() {
        return None;
    }

    if !is_lyrics_script_compatible(&format!("{fallback_artist} {fallback_title}"), &lyrics_text) {
        return None;
    }

    // Lyrist puede devolver otra canción del mismo artista: se valida el título.
    if let Some(resp_title) = data.title.as_deref() {
        if !is_title_compatible(fallback_title, resp_title) {
            return None;
        }
    }

    let resp_artist = data.artist.unwrap_or_default();
    if !fallback_artist.is_empty() && !is_artist_compatible(Some(fallback_artist), Some(&resp_artist))
    {
        return None;
    }

    let lines: Vec<LyricLine> = lyrics_text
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
        title: data
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| fallback_title.to_string()),
        artist: if resp_artist.trim().is_empty() {
            fallback_artist.to_string()
        } else {
            resp_artist
        },
        duration,
        language: None,
        source: LyricSource::OnlineAligned,
        lines,
        plain_lyrics: Some(lyrics_text),
        album: None,
        provider: Some(PROVIDER_NAME.to_string()),
        metadata: Default::default(),
    })
}

#[cfg(test)]
mod tests;
