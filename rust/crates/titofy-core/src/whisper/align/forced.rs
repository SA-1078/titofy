// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Forced Alignment de letras de texto plano contra el audio local.

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use super::mapping::map_words_to_original_lines;
use super::tokens::{clean_token, is_vocal_text};
use crate::models::{to_lrc_timestamp, LyricData, LyricSource};
use crate::postprocess::{TranscriptSegment, TranscriptWord};
use crate::whisper::engine::{TranscriptionConfig, WhisperManager};

/// Ejecuta Forced Alignment completo de texto plano contra el audio local y guarda `.lrc` opcional.
pub fn align_lyrics_text<F>(
    manager: &WhisperManager,
    audio_path: &Path,
    lyrics_text: &str,
    output_path: Option<&Path>,
    model_name: &str,
    language: &str,
    on_progress: F,
) -> Result<String>
where
    F: FnMut(i32) + 'static,
{
    if lyrics_text.trim().is_empty() {
        bail!("Texto de letra vacío para alineación");
    }

    let cfg = TranscriptionConfig {
        postprocess: false,
        classify_music_sections: false,
        ..Default::default()
    };
    let (segments, _, _, model_used, _) =
        manager.run_raw_inference(audio_path, model_name, language, &cfg, on_progress)?;

    let title = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Desconocido");
    let content = build_alignment_lrc(&segments, lyrics_text, title, &model_used, language);
    if let Some(out) = output_path {
        if let Some(dir) = out.parent() {
            let _ = fs::create_dir_all(dir);
        }
        fs::write(out, &content)?;
    }

    Ok(content)
}

/// Palabras con voz real de los segmentos (descarta etiquetas musicales/alucinaciones y
/// tokens vacíos); si un segmento no trae palabras se reparte su duración entre sus tokens.
pub(super) fn collect_vocal_words(segments: &[TranscriptSegment]) -> Vec<TranscriptWord> {
    let mut all_words: Vec<TranscriptWord> = Vec::new();
    for seg in segments {
        if !is_vocal_text(&seg.text) {
            continue;
        }
        if !seg.words.is_empty() {
            all_words.extend(
                seg.words
                    .iter()
                    .filter(|w| !clean_token(&w.word).is_empty())
                    .cloned(),
            );
        } else {
            let tokens: Vec<&str> = seg.text.split_whitespace().collect();
            if !tokens.is_empty() {
                let dur = (seg.end - seg.start).max(0.2);
                let step = dur / tokens.len() as f64;
                for (idx, tok) in tokens.into_iter().enumerate() {
                    all_words.push(TranscriptWord {
                        word: tok.to_string(),
                        start: seg.start + step * idx as f64,
                        end: seg.start + step * (idx + 1) as f64,
                        probability: 0.9,
                    });
                }
            }
        }
    }
    all_words
}

/// Construye el `.lrc` alineado a partir de segmentos ya inferidos (sin volver a ejecutar
/// Whisper): lo reutilizan `align_lyrics_text` y la calibración (evita la doble inferencia).
pub(super) fn build_alignment_lrc(
    segments: &[TranscriptSegment],
    lyrics_text: &str,
    title: &str,
    model_used: &str,
    language: &str,
) -> String {
    let all_words = collect_vocal_words(segments);
    let mut lrc_lines = vec![
        format!("[ti:{title}]"),
        format!("[by:Titofy — Forced Alignment ({model_used}) | lang:{language}]"),
        String::new(),
    ];

    let orig_lines: Vec<String> = lyrics_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToString::to_string)
        .collect();

    if !all_words.is_empty() && !orig_lines.is_empty() {
        lrc_lines.extend(map_words_to_original_lines(&orig_lines, &all_words));
    } else {
        for seg in segments {
            let text = seg.text.trim();
            if !text.is_empty() {
                lrc_lines.push(format!("[{}]{text}", to_lrc_timestamp(seg.start)));
            }
        }
    }
    lrc_lines.join("\n")
}

/// Alinea `LyricData` desde segmentos ya inferidos (sin segunda inferencia de Whisper).
pub(super) fn align_plain_lyrics_from_segments(
    data: &LyricData,
    segments: &[TranscriptSegment],
    audio_path: &Path,
    model_used: &str,
    language: &str,
) -> LyricData {
    let plain = data.get_plain_text();
    let effective_lang = effective_language(data, language);
    let title = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Desconocido");
    let lrc = build_alignment_lrc(segments, &plain, title, model_used, effective_lang);
    lyric_data_from_alignment(data, &lrc, plain, effective_lang)
}

fn effective_language<'a>(data: &'a LyricData, language: &'a str) -> &'a str {
    data.language
        .as_deref()
        .filter(|l| !l.is_empty() && *l != "auto")
        .unwrap_or(if language == "auto" { "es" } else { language })
}

fn lyric_data_from_alignment(
    data: &LyricData,
    lrc_content: &str,
    plain: String,
    effective_lang: &str,
) -> LyricData {
    let mut aligned = LyricData::from_lrc_string(
        lrc_content,
        &data.title,
        &data.artist,
        data.duration,
        LyricSource::OnlineAligned,
        Some(effective_lang.to_string()),
        data.album.clone(),
        data.provider.clone(),
    );
    aligned.plain_lyrics = Some(plain);
    aligned
}

/// Alinea `LyricData` de texto plano devolviendo `LyricData` sincronizada (`OnlineAligned`).
pub fn align_plain_lyrics(
    manager: &WhisperManager,
    data: &LyricData,
    audio_path: &Path,
    model_name: &str,
    language: &str,
) -> Result<LyricData> {
    let plain = data.get_plain_text();
    let effective_lang = effective_language(data, language);

    let lrc_content = align_lyrics_text(
        manager,
        audio_path,
        &plain,
        None,
        model_name,
        effective_lang,
        |_| {},
    )?;

    Ok(lyric_data_from_alignment(data, &lrc_content, plain, effective_lang))
}

#[cfg(test)]
mod tests;
