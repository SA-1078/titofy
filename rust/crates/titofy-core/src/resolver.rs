// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Orquestador híbrido asíncrono de 3 niveles para resolución de letras.
//! Port completo de `backend/lyrics/resolver.py`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::metadata::identify_local_tags;
use crate::models::LyricData;
use crate::normalizer::{
    clean_query, clean_song_metadata, extract_artist_title_from_filename, round_duration,
};
use crate::providers::{
    build_http_client, save_lrc_if_requested, search_plain_online, search_synced_online,
};
use crate::whisper::align::{align_plain_lyrics, calibrate_synced_lyrics};
use crate::whisper::engine::{TranscriptionConfig, WhisperManager};
use crate::whisper::models::{get_best_available_model, is_any_model_downloaded};

/// Modos soportados por el orquestador híbrido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolveMode {
    Auto,
    OnlineOnly,
    OnlineAlign,
    Hybrid,
    AiOnly,
    Offline,
}

impl ResolveMode {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "online_only" => Self::OnlineOnly,
            "online_align" => Self::OnlineAlign,
            "hybrid" => Self::Hybrid,
            "ai_only" => Self::AiOnly,
            "offline" => Self::Offline,
            _ => Self::Auto,
        }
    }
}

/// Petición de resolución de letras equivalente a `ResolveLyricsRequest`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolveRequest {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub duration: Option<f64>,
    pub audio_path: Option<PathBuf>,
    pub mode: ResolveMode,
    pub model_name: String,
    pub language: String,
    pub output_lrc: Option<PathBuf>,
    pub force: bool,
}

impl Default for ResolveRequest {
    fn default() -> Self {
        Self {
            artist: None,
            title: None,
            duration: None,
            audio_path: None,
            mode: ResolveMode::Auto,
            model_name: "small".to_string(),
            language: "auto".to_string(),
            output_lrc: None,
            force: false,
        }
    }
}

/// Orquestador híbrido de letras (Paso 0 `lofty` → Nivel 1 → Nivel 2 + Align → Nivel 3 Whisper).
pub struct LyricsResolver {
    client: Client,
    whisper: Arc<WhisperManager>,
    cache_dirs: Vec<PathBuf>,
}

impl LyricsResolver {
    pub fn new(whisper: Arc<WhisperManager>, cache_dirs: Vec<PathBuf>) -> Self {
        Self {
            client: build_http_client(6),
            whisper,
            cache_dirs,
        }
    }

    pub async fn resolve(&self, req: ResolveRequest) -> Result<Option<LyricData>> {
        let mut artist = req.artist.clone();
        let mut title = req.title.clone();
        let mut dur_int = round_duration(req.duration);
        let audio_path = req.audio_path.as_deref();
        // `Path::exists` es E/S síncrona: se hace en un hilo bloqueante, no en el worker async.
        let has_local_audio = match req.audio_path.clone() {
            Some(p) => tokio::task::spawn_blocking(move || p.exists())
                .await
                .unwrap_or(false),
            None => false,
        };

        // ── PASO 0: Identificación por tags embebidos (`lofty`) + nombre de archivo ──
        if let Some(path) = audio_path.filter(|_| has_local_audio) {
            let need_artist = artist.as_deref().map(|a| clean_query(Some(a)).is_empty()).unwrap_or(true);
            let need_title = title.as_deref().map(|t| clean_query(Some(t)).is_empty()).unwrap_or(true);

            if need_artist || need_title {
                // Lectura de tags (lofty) = E/S de disco: fuera del worker async.
                let tags_path = path.to_path_buf();
                let (tag_artist, tag_title, tag_dur) =
                    tokio::task::spawn_blocking(move || identify_local_tags(&tags_path))
                        .await
                        .unwrap_or((None, None, None));
                if need_artist {
                    artist = tag_artist.or(artist);
                }
                if need_title {
                    title = tag_title.or(title);
                }
                if dur_int.is_none() {
                    dur_int = tag_dur;
                }
            }

            let still_need_artist = artist.as_deref().map(|a| clean_query(Some(a)).is_empty()).unwrap_or(true);
            let still_need_title = title.as_deref().map(|t| clean_query(Some(t)).is_empty()).unwrap_or(true);
            if still_need_artist || still_need_title {
                let path_str = path.to_string_lossy();
                let (fn_artist, fn_title) = extract_artist_title_from_filename(&path_str);
                if still_need_artist {
                    artist = fn_artist.or(artist);
                }
                if still_need_title && !fn_title.is_empty() {
                    title = Some(fn_title);
                }
            }
        }

        let (clean_artist, mut clean_title) =
            clean_song_metadata(artist.as_deref(), title.as_deref());
        if clean_title.is_empty() {
            clean_title = "Unknown Title".to_string();
        }
        let artist_opt = if clean_artist.is_empty() {
            None
        } else {
            Some(clean_artist.as_str())
        };

        let cache_refs: Vec<&Path> = self.cache_dirs.iter().map(PathBuf::as_path).collect();
        let save = |data: &LyricData| {
            save_lrc_if_requested(
                data,
                &cache_refs,
                req.output_lrc.as_deref(),
                audio_path,
                req.force,
            );
        };

        // ── FASE 1 y 2: Proveedores Online (Nivel 1 sincronizado → Nivel 2 texto + Align) ──
        if matches!(
            req.mode,
            ResolveMode::Auto | ResolveMode::OnlineOnly | ResolveMode::OnlineAlign | ResolveMode::Hybrid
        ) {
            if let Some(mut synced) =
                search_synced_online(&self.client, artist_opt, &clean_title, dur_int).await
            {
                if synced.is_synced() {
                    let should_align = matches!(req.mode, ResolveMode::OnlineAlign | ResolveMode::Hybrid)
                        || (req.mode == ResolveMode::Auto && is_any_model_downloaded());

                    if should_align && has_local_audio {
                        let audio = audio_path.unwrap().to_path_buf();
                        let eff_model = get_best_available_model(&req.model_name).to_string();
                        let lang = req.language.clone();
                        let whisper = Arc::clone(&self.whisper);
                        let orig_title = synced.title.clone();
                        let orig_artist = synced.artist.clone();

                        // Si la calibración falla (panic en spawn_blocking), se conserva la
                        // letra sincronizada online ya encontrada en lugar de perderla.
                        let online_copy = synced.clone();
                        let calibrated = match tokio::task::spawn_blocking(move || {
                            calibrate_synced_lyrics(&whisper, synced, &audio, &eff_model, &lang)
                        })
                        .await
                        {
                            Ok(data) => data,
                            Err(e) => {
                                log::warn!("Calibración con Whisper falló ({e}); se usa la letra online sin calibrar");
                                save(&online_copy);
                                return Ok(Some(online_copy));
                            }
                        };

                        let mut final_data = calibrated;
                        if final_data.title.is_empty() {
                            final_data.title = if orig_title.is_empty() { clean_title.clone() } else { orig_title };
                        }
                        if final_data.artist.is_empty() {
                            final_data.artist = if orig_artist.is_empty() { clean_artist.clone() } else { orig_artist };
                        }
                        save(&final_data);
                        return Ok(Some(final_data));
                    }

                    save(&synced);
                    return Ok(Some(synced));
                }

                // Si LRCLIB solo devolvió texto plano, alinearlo si aplica
                if !synced.get_plain_text().is_empty() {
                    let should_align = matches!(req.mode, ResolveMode::OnlineAlign | ResolveMode::Hybrid)
                        || (req.mode == ResolveMode::Auto && is_any_model_downloaded());
                    if should_align && has_local_audio {
                        let audio = audio_path.unwrap().to_path_buf();
                        let eff_model = get_best_available_model(&req.model_name).to_string();
                        let lang = req.language.clone();
                        let whisper = Arc::clone(&self.whisper);
                        let cloned = synced.clone();
                        if let Ok(Ok(mut aligned)) = tokio::task::spawn_blocking(move || {
                            align_plain_lyrics(&whisper, &cloned, &audio, &eff_model, &lang)
                        })
                        .await
                        {
                            if aligned.is_synced() && !aligned.lines.is_empty() {
                                let base = synced.provider.as_deref().unwrap_or("Online");
                                aligned.provider = Some(format!("{base} · Alineada con Audio"));
                                save(&aligned);
                                return Ok(Some(aligned));
                            }
                        }
                    }
                    if req.mode != ResolveMode::OnlineAlign {
                        synced.title = if synced.title.is_empty() { clean_title.clone() } else { synced.title };
                        save(&synced);
                        return Ok(Some(synced));
                    }
                }
            }

            // Nivel 2: Proveedores texto plano (Genius + Lyrist + Lyrics.ovh)
            if let Some(plain) =
                search_plain_online(&self.client, artist_opt, &clean_title, dur_int).await
            {
                let should_align = matches!(req.mode, ResolveMode::OnlineAlign | ResolveMode::Hybrid)
                    || (req.mode == ResolveMode::Auto && is_any_model_downloaded());

                if should_align && has_local_audio {
                    let audio = audio_path.unwrap().to_path_buf();
                    let eff_model = get_best_available_model(&req.model_name).to_string();
                    let lang = req.language.clone();
                    let whisper = Arc::clone(&self.whisper);
                    let cloned = plain.clone();

                    if let Ok(Ok(mut aligned)) = tokio::task::spawn_blocking(move || {
                        align_plain_lyrics(&whisper, &cloned, &audio, &eff_model, &lang)
                    })
                    .await
                    {
                        if aligned.is_synced() && !aligned.lines.is_empty() {
                            let base = plain.provider.as_deref().unwrap_or("Fuente 3");
                            aligned.provider = Some(format!("{base} · Alineada con Audio"));
                            save(&aligned);
                            return Ok(Some(aligned));
                        }
                    }

                    if req.mode == ResolveMode::OnlineAlign {
                        return Ok(None);
                    }
                }

                save(&plain);
                return Ok(Some(plain));
            }
        }

        if matches!(req.mode, ResolveMode::OnlineOnly | ResolveMode::Auto | ResolveMode::Offline) {
            return Ok(None);
        }

        // ── FASE 3 (Nivel 3): Whisper Local Offline ──
        if matches!(req.mode, ResolveMode::AiOnly | ResolveMode::Hybrid) {
            let Some(audio) = audio_path.filter(|_| has_local_audio) else {
                if req.mode == ResolveMode::Hybrid {
                    return Ok(None);
                }
                bail!(
                    "No se proporcionó archivo de audio local válido para transcripción: '{clean_artist} - {clean_title}'"
                );
            };

            let audio_owned = audio.to_path_buf();
            let title_owned = clean_title.clone();
            let artist_owned = clean_artist.clone();
            let model_owned = req.model_name.clone();
            let lang_owned = req.language.clone();
            let whisper = Arc::clone(&self.whisper);

            let generated = tokio::task::spawn_blocking(move || {
                whisper.transcribe_to_lyric_data(
                    &audio_owned,
                    &title_owned,
                    &artist_owned,
                    dur_int,
                    &model_owned,
                    &lang_owned,
                    &TranscriptionConfig::default(),
                    |_| {},
                )
            })
            .await??;

            save(&generated);
            return Ok(Some(generated));
        }

        Ok(None)
    }
}
