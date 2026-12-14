// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedor Nivel 1: NetEase Cloud Music (`https://music.163.com`).
//! Port asíncrono de `backend/lyrics/providers/netease.py`.

use reqwest::Client;
use serde::{Deserialize, Deserializer};

use crate::fuzzy;
use crate::models::{LyricData, LyricSource};
use crate::normalizer::{
    clean_query, generate_search_variations, is_artist_compatible, is_lyrics_script_compatible,
    normalize_for_match,
};

const CLOUD_SEARCH_URL: &str = "https://music.163.com/api/cloudsearch/pc";
const LYRIC_URL: &str = "https://music.163.com/api/song/lyric";
const PROVIDER_NAME: &str = "Fuente 2";

/// Deserializa un valor tolerando `null` (`#[serde(default)]` solo cubre campos ausentes).
fn null_as_default<'de, D, T>(de: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(de)?.unwrap_or_default())
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    result: Option<SearchResult>,
}

#[derive(Debug, Deserialize)]
struct SearchResult {
    #[serde(default, deserialize_with = "null_as_default")]
    songs: Vec<NeteaseSong>,
}

#[derive(Debug, Clone, Deserialize)]
struct NeteaseSong {
    id: i64,
    #[serde(default, deserialize_with = "null_as_default")]
    name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    dt: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    ar: Vec<NeteaseArtist>,
}

#[derive(Debug, Clone, Deserialize)]
struct NeteaseArtist {
    #[serde(default, deserialize_with = "null_as_default")]
    name: String,
}

#[derive(Debug, Deserialize)]
struct LyricResponse {
    lrc: Option<LrcField>,
}

#[derive(Debug, Deserialize)]
struct LrcField {
    lyric: Option<String>,
}

/// Busca letras sincronizadas en NetEase Cloud Music.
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
        if var.query.is_empty() {
            continue;
        }
        let songs = cloud_search(client, &var.query, 5).await;
        if songs.is_empty() {
            continue;
        }

        if let Some(best) = pick_best_song(&songs, &clean_artist, &clean_title, duration) {
            let song_name = if best.name.is_empty() {
                clean_title.clone()
            } else {
                best.name.clone()
            };
            let artists_joined: String = best
                .ar
                .iter()
                .map(|a| a.name.as_str())
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            let artist_name = if artists_joined.is_empty() {
                clean_artist.clone()
            } else {
                artists_joined
            };

            if let Some(data) = fetch_lyrics(client, best.id, &song_name, &artist_name, duration).await {
                if data.is_synced() {
                    return Some(data);
                }
            }
        }
    }

    None
}

async fn cloud_search(client: &Client, query: &str, limit: usize) -> Vec<NeteaseSong> {
    let Ok(resp) = client
        .get(CLOUD_SEARCH_URL)
        .header(reqwest::header::USER_AGENT, super::BROWSER_USER_AGENT)
        .header("Referer", "https://music.163.com/")
        .header("Cookie", "os=pc")
        .query(&[
            ("s", query),
            ("type", "1"),
            ("offset", "0"),
            ("limit", &limit.to_string()),
        ])
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    resp.json::<SearchResponse>()
        .await
        .ok()
        .and_then(|r| r.result)
        .map(|r| r.songs)
        .unwrap_or_default()
}

async fn fetch_lyrics(
    client: &Client,
    song_id: i64,
    title: &str,
    artist: &str,
    duration: Option<i32>,
) -> Option<LyricData> {
    let resp = client
        .get(LYRIC_URL)
        .header(reqwest::header::USER_AGENT, super::BROWSER_USER_AGENT)
        .header("Referer", "https://music.163.com/")
        .header("Cookie", "os=pc")
        .query(&[
            ("os", "pc"),
            ("id", &song_id.to_string()),
            ("lv", "-1"),
            ("kv", "-1"),
            ("tv", "-1"),
        ])
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let lrc_text = resp.json::<LyricResponse>().await.ok()?.lrc?.lyric?;
    if !lrc_text.contains('[')
        || !is_lyrics_script_compatible(&format!("{artist} {title}"), &lrc_text)
    {
        return None;
    }

    Some(LyricData::from_lrc_string(
        &lrc_text,
        title,
        artist,
        duration,
        LyricSource::OnlineSynced,
        None,
        None,
        Some(PROVIDER_NAME.to_string()),
    ))
}

fn pick_best_song<'a>(
    songs: &'a [NeteaseSong],
    artist: &str,
    title: &str,
    duration: Option<i32>,
) -> Option<&'a NeteaseSong> {
    let norm_title = normalize_for_match(Some(title));
    let norm_artist = normalize_for_match(if artist.is_empty() { None } else { Some(artist) });

    let mut best_score = -1.0_f64;
    let mut best_song: Option<&NeteaseSong> = None;

    for song in songs {
        let s_artist_combined = song
            .ar
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        if !artist.is_empty() && !is_artist_compatible(Some(artist), Some(&s_artist_combined)) {
            continue;
        }

        let s_norm_title = normalize_for_match(Some(&song.name));
        let s_norm_artist = normalize_for_match(Some(&s_artist_combined));

        let title_sim = fuzzy::token_sort_ratio(&norm_title, &s_norm_title);
        if title_sim < 60.0 {
            continue;
        }
        let artist_sim = if !norm_artist.is_empty() {
            fuzzy::token_sort_ratio(&norm_artist, &s_norm_artist)
        } else {
            80.0
        };

        let mut score = title_sim * 0.6 + artist_sim * 0.4;
        let s_dur = (song.dt as f64 / 1000.0).round() as i32;
        if let Some(target_dur) = duration {
            if s_dur > 0 {
                let diff = (target_dur - s_dur).abs();
                if diff <= 3 {
                    score += 20.0;
                } else if diff <= 6 {
                    score += 10.0;
                } else if diff > 15 {
                    score -= 25.0;
                }
            }
        }

        if score > best_score {
            best_score = score;
            best_song = Some(song);
        }
    }

    if best_score >= 50.0 {
        best_song
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
