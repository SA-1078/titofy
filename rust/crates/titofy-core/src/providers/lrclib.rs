// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Proveedor Nivel 1: LRCLIB (`https://lrclib.net/api`).
//! Port asíncrono de `backend/lyrics/providers/lrclib.py`.

use reqwest::Client;
use serde::Deserialize;

use crate::fuzzy;
use crate::models::{LyricData, LyricLine, LyricSource};
use crate::normalizer::{
    clean_query, generate_search_variations, is_artist_compatible, is_lyrics_script_compatible,
    normalize_for_match, round_duration,
};

const BASE_URL: &str = "https://lrclib.net/api";
const PROVIDER_NAME: &str = "Fuente 1";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibRecord {
    track_name: Option<String>,
    name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    duration: Option<f64>,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

/// Busca letras sincronizadas o planas en LRCLIB probando permutaciones de artista/título.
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
        if !var.artist.is_empty() {
            if let Some(rec) = fetch_get(client, &var.artist, &var.title, duration).await {
                let fallback_artist = if clean_artist.is_empty() { &var.artist } else { &clean_artist };
                if let Some(parsed) = parse_record(rec, &clean_title, fallback_artist, duration) {
                    return Some(parsed);
                }
            }
        }

        if let Some(rec) = fetch_search(client, &var.artist, &var.title, duration, &var.query).await {
            let fallback_artist = if clean_artist.is_empty() { &var.artist } else { &clean_artist };
            if let Some(parsed) = parse_record(rec, &clean_title, fallback_artist, duration) {
                return Some(parsed);
            }
        }
    }

    None
}

async fn fetch_get(
    client: &Client,
    artist: &str,
    title: &str,
    duration: Option<i32>,
) -> Option<LrclibRecord> {
    let mut query: Vec<(&str, String)> = vec![
        ("track_name", title.to_string()),
        ("artist_name", artist.to_string()),
    ];
    if let Some(dur) = duration {
        query.push(("duration", dur.to_string()));
    }

    let resp = client.get(format!("{BASE_URL}/get")).query(&query).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let rec: LrclibRecord = resp.json().await.ok()?;
    if rec.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
        || rec.plain_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
    {
        Some(rec)
    } else {
        None
    }
}

async fn fetch_search(
    client: &Client,
    artist: &str,
    title: &str,
    duration: Option<i32>,
    query_text: &str,
) -> Option<LrclibRecord> {
    let mut params: Vec<(&str, String)> = vec![("track_name", title.to_string())];
    if !artist.is_empty() {
        params.push(("artist_name", artist.to_string()));
    }

    let mut results = fetch_search_list(client, &params).await;
    if results.is_empty() {
        let q = if !query_text.is_empty() {
            query_text.to_string()
        } else {
            format!("{artist} {title}").trim().to_string()
        };
        results = fetch_search_list(client, &[("q", q)]).await;
    }

    pick_best_candidate(results, artist, title, duration)
}

async fn fetch_search_list(client: &Client, params: &[(&str, String)]) -> Vec<LrclibRecord> {
    let Ok(resp) = client.get(format!("{BASE_URL}/search")).query(params).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    resp.json::<Vec<LrclibRecord>>().await.unwrap_or_default()
}

fn pick_best_candidate(
    results: Vec<LrclibRecord>,
    artist: &str,
    title: &str,
    duration: Option<i32>,
) -> Option<LrclibRecord> {
    let target_title_norm = normalize_for_match(Some(title));
    let target_artist_norm = normalize_for_match(if artist.is_empty() { None } else { Some(artist) });

    let mut best_candidate: Option<LrclibRecord> = None;
    let mut best_score = -1.0_f64;

    for cand in results {
        let has_synced = cand.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_plain = cand.plain_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty());
        if !has_synced && !has_plain {
            continue;
        }

        let c_title = cand.track_name.as_deref().or(cand.name.as_deref()).unwrap_or("");
        let c_artist = cand.artist_name.as_deref().unwrap_or("");

        if !artist.is_empty() && !is_artist_compatible(Some(artist), Some(c_artist)) {
            continue;
        }

        let c_title_norm = normalize_for_match(Some(c_title));
        let c_artist_norm = normalize_for_match(Some(c_artist));

        let title_sim = fuzzy::ratio(&target_title_norm, &c_title_norm)
            .max(fuzzy::token_set_ratio(&target_title_norm, &c_title_norm))
            .max(fuzzy::partial_ratio(&target_title_norm, &c_title_norm));

        let artist_sim = if !target_artist_norm.is_empty() {
            fuzzy::ratio(&target_artist_norm, &c_artist_norm)
                .max(fuzzy::token_set_ratio(&target_artist_norm, &c_artist_norm))
        } else {
            100.0
        };

        let text_score = title_sim * 0.6 + artist_sim * 0.4;
        if text_score < 55.0 {
            continue;
        }

        let dur_score = match (duration, cand.duration) {
            (Some(d), Some(cd)) => {
                let diff = (cd - d as f64).abs();
                if diff <= 3.0 {
                    100.0
                } else if diff <= 8.0 {
                    80.0
                } else if diff <= 18.0 {
                    50.0
                } else {
                    20.0
                }
            }
            _ => 100.0,
        };

        let bonus = if has_synced { 20.0 } else { 0.0 };
        let total = text_score * 0.6 + dur_score * 0.3 + bonus;

        if total > best_score {
            best_score = total;
            best_candidate = Some(cand);
        }
    }

    if best_score >= 65.0 {
        best_candidate
    } else {
        None
    }
}

fn parse_record(
    rec: LrclibRecord,
    fallback_title: &str,
    fallback_artist: &str,
    fallback_duration: Option<i32>,
) -> Option<LyricData> {
    let title = rec
        .track_name
        .or(rec.name)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback_title.to_string());
    let artist = rec
        .artist_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback_artist.to_string());
    let duration = round_duration(rec.duration).or(fallback_duration);

    let to_check = rec
        .synced_lyrics
        .as_deref()
        .or(rec.plain_lyrics.as_deref())
        .unwrap_or("");
    if !is_lyrics_script_compatible(&format!("{artist} {title}"), to_check) {
        return None;
    }

    if let Some(ref synced) = rec.synced_lyrics {
        if !synced.trim().is_empty() {
            let mut data = LyricData::from_lrc_string(
                synced,
                &title,
                &artist,
                duration,
                LyricSource::OnlineSynced,
                None,
                rec.album_name,
                Some(PROVIDER_NAME.to_string()),
            );
            data.plain_lyrics = rec.plain_lyrics.or_else(|| Some(data.get_plain_text()));
            return Some(data);
        }
    }

    let plain = rec.plain_lyrics?;
    let lines: Vec<LyricLine> = plain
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
        title,
        artist,
        duration,
        language: None,
        source: LyricSource::OnlineAligned,
        lines,
        plain_lyrics: Some(plain),
        album: rec.album_name,
        provider: Some(PROVIDER_NAME.to_string()),
        metadata: Default::default(),
    })
}
