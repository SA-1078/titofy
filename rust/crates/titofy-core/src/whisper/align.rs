// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Forced Alignment y calibración acústica de intros/videoclips.
//! Port directo de `backend/whisper_engine/align.py` y `backend/lyrics/alignment.py`.

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use crate::models::{to_lrc_timestamp, LyricData, LyricLine, LyricSource};
use crate::postprocess::TranscriptWord;
use crate::whisper::engine::{TranscriptionConfig, WhisperManager};

fn clean_token(token: &str) -> String {
    token
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Asigna a cada verso original su marca de tiempo exacta a partir de las palabras
/// reconocidas acústicamente por Whisper, conservando 100 % las estrofas originales
/// e insertando `[00:00.00](intro)` si el canto inicia después de 6.0 s.
pub fn map_words_to_original_lines(
    original_lines: &[String],
    words: &[TranscriptWord],
) -> Vec<String> {
    if words.is_empty() || original_lines.is_empty() {
        return Vec::new();
    }

    let mut valid_lines: Vec<String> = Vec::new();
    let mut line_token_list: Vec<Vec<String>> = Vec::new();
    for line in original_lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tokens: Vec<String> = trimmed
            .split_whitespace()
            .map(clean_token)
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            continue;
        }
        valid_lines.push(trimmed.to_string());
        line_token_list.push(tokens);
    }

    if valid_lines.is_empty() {
        return Vec::new();
    }

    let clean_words: Vec<String> = words.iter().map(|w| clean_token(&w.word)).collect();
    let word_starts: Vec<f64> = words.iter().map(|w| w.start).collect();
    let total_words = words.len();

    let mut line_timestamps: Vec<Option<f64>> = vec![None; valid_lines.len()];
    let mut w_cursor = 0usize;

    // 1. Emparejamiento secuencial con ventana deslizante hacia adelante (máx. 60 palabras)
    for (line_idx, tokens) in line_token_list.iter().enumerate() {
        let t_len = tokens.len();
        if t_len == 0 {
            continue;
        }

        let mut best_start: Option<f64> = None;
        let mut best_end_idx: usize = 0;
        let mut best_score = 0.0_f64;

        let search_window_end = total_words.min(w_cursor + 60);
        let loop_end = (w_cursor + 1).max(search_window_end.saturating_sub(t_len) + 1);
        let min_score = if t_len >= 3 { 0.55 } else { 0.80 };

        for s_idx in w_cursor..loop_end.min(total_words) {
            let mut matches = 0usize;
            for (offset, token) in tokens.iter().enumerate() {
                let check_idx = s_idx + offset;
                if check_idx < total_words {
                    let w_tok = &clean_words[check_idx];
                    if w_tok == token
                        || (token.chars().count() >= 4
                            && (w_tok.contains(token.as_str()) || token.contains(w_tok.as_str())))
                    {
                        matches += 1;
                    }
                }
            }

            let score = matches as f64 / t_len as f64;
            if score >= min_score && score > best_score {
                best_score = score;
                best_start = Some(word_starts[s_idx]);
                best_end_idx = (s_idx + t_len).min(total_words - 1);
                if score >= 0.90 {
                    break;
                }
            }
        }

        if let Some(start_ts) = best_start {
            line_timestamps[line_idx] = Some(start_ts);
            w_cursor = w_cursor.max(best_end_idx);
        }
    }

    // 2. Interpolación entre anclas acústicas
    let anchors: Vec<(usize, f64)> = line_timestamps
        .iter()
        .enumerate()
        .filter_map(|(i, ts)| ts.map(|v| (i, v)))
        .collect();

    let mut resolved_ts = vec![0.0_f64; valid_lines.len()];
    let first_detected_vocal = word_starts.first().copied().unwrap_or(0.0);

    if anchors.is_empty() {
        for (i, slot) in resolved_ts.iter_mut().enumerate() {
            *slot = first_detected_vocal + (i as f64 * 2.8);
        }
    } else {
        let (first_idx, first_ts) = anchors[0];
        resolved_ts[first_idx] = first_ts;

        if first_idx > 0 {
            let raw_step = if first_ts > first_detected_vocal {
                (first_ts - first_detected_vocal) / first_idx as f64
            } else {
                2.5
            };
            let step = raw_step.min(4.0);
            for i in (0..first_idx).rev() {
                let dist = (first_idx - i) as f64;
                resolved_ts[i] = (first_ts - dist * step).max(first_detected_vocal);
            }
        }

        for pair in anchors.windows(2) {
            let (idx_a, ts_a) = pair[0];
            let (idx_b, ts_b) = pair[1];
            resolved_ts[idx_a] = ts_a;
            resolved_ts[idx_b] = ts_b;
            let count = idx_b.saturating_sub(idx_a + 1);
            if count > 0 {
                let raw_step = (ts_b - ts_a) / (count + 1) as f64;
                let step = raw_step.min(4.5);
                for (step_i, i) in ((idx_a + 1)..idx_b).enumerate() {
                    let s = (step_i + 1) as f64;
                    let rem = (idx_b - i) as f64;
                    resolved_ts[i] = (ts_a + step * s).min(ts_b - 0.8 * rem);
                }
            }
        }

        let (last_idx, last_ts) = *anchors.last().unwrap();
        resolved_ts[last_idx] = last_ts;
        for i in (last_idx + 1)..valid_lines.len() {
            resolved_ts[i] = resolved_ts[i - 1] + 2.5;
        }
    }

    // 3. Monotonicidad estricta + marcador (intro)
    for i in 1..resolved_ts.len() {
        if resolved_ts[i] <= resolved_ts[i - 1] {
            resolved_ts[i] = resolved_ts[i - 1] + 0.8;
        }
    }

    let mut mapped_lrc = Vec::with_capacity(valid_lines.len() + 1);
    if resolved_ts.first().copied().unwrap_or(0.0) >= 6.0 {
        mapped_lrc.push("[00:00.00](intro)".to_string());
    }
    for (line_text, ts) in valid_lines.into_iter().zip(resolved_ts) {
        mapped_lrc.push(format!("[{}]{line_text}", to_lrc_timestamp(ts)));
    }

    mapped_lrc
}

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

    let mut all_words: Vec<TranscriptWord> = Vec::new();
    for seg in &segments {
        if !seg.words.is_empty() {
            all_words.extend(seg.words.iter().cloned());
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

    let title = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Desconocido");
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
        for seg in &segments {
            let text = seg.text.trim();
            if !text.is_empty() {
                lrc_lines.push(format!("[{}]{text}", to_lrc_timestamp(seg.start)));
            }
        }
    }

    let content = lrc_lines.join("\n");
    if let Some(out) = output_path {
        if let Some(dir) = out.parent() {
            let _ = fs::create_dir_all(dir);
        }
        fs::write(out, &content)?;
    }

    Ok(content)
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
    let effective_lang = data
        .language
        .as_deref()
        .filter(|l| !l.is_empty() && *l != "auto")
        .unwrap_or(if language == "auto" { "es" } else { language });

    let lrc_content = align_lyrics_text(
        manager,
        audio_path,
        &plain,
        None,
        model_name,
        effective_lang,
        |_| {},
    )?;

    let mut aligned = LyricData::from_lrc_string(
        &lrc_content,
        &data.title,
        &data.artist,
        data.duration,
        LyricSource::OnlineAligned,
        Some(effective_lang.to_string()),
        data.album.clone(),
        data.provider.clone(),
    );
    aligned.plain_lyrics = Some(plain);
    Ok(aligned)
}

/// Calibra letras ya sincronizadas online contra el audio local (detección de intros largos
/// en videoclips: si `|offset| >= 3.0s` ejecuta alineación completa; si `0.6..=60.0s` ajusta offset).
pub fn calibrate_synced_lyrics(
    manager: &WhisperManager,
    mut data: LyricData,
    audio_path: &Path,
    model_name: &str,
    language: &str,
) -> LyricData {
    let first_start = data.lines.iter().find_map(|l| {
        let t = l.text.trim();
        if !t.is_empty() && !t.to_lowercase().starts_with("(intro") {
            l.start
        } else {
            None
        }
    });
    let Some(original_start) = first_start else {
        return data;
    };

    let cfg = TranscriptionConfig {
        postprocess: false,
        classify_music_sections: false,
        ..Default::default()
    };
    let Ok((segments, _, _, _, _)) =
        manager.run_raw_inference(audio_path, model_name, language, &cfg, |_| {})
    else {
        return data;
    };

    let first_vocal_time = segments.iter().find_map(|s| {
        if s.text.trim().chars().count() < 3 {
            return None;
        }
        s.words
            .iter()
            .find(|w| !w.word.trim().is_empty())
            .map(|w| w.start)
            .or(Some(s.start))
    });

    let Some(vocal_ts) = first_vocal_time else {
        return data;
    };

    let offset = ((vocal_ts - original_start) * 100.0).round() / 100.0;
    let abs_offset = offset.abs();

    if abs_offset >= 3.0 {
        log::info!(
            "Desfase grande de {offset:+.2}s detectado; ejecutando Forced Alignment completo..."
        );
        if let Ok(mut aligned) = align_plain_lyrics(manager, &data, audio_path, model_name, language)
        {
            if aligned.is_synced() && !aligned.lines.is_empty() {
                let base_prov = data.provider.as_deref().unwrap_or("Online");
                aligned.provider = Some(format!("{base_prov} · Alineada con audio"));
                return aligned;
            }
        }
    }

    if (0.6..=60.0).contains(&abs_offset) {
        let mut calibrated = Vec::with_capacity(data.lines.len() + 1);
        if vocal_ts >= 6.0 {
            calibrated.push(LyricLine {
                text: "(intro)".to_string(),
                start: Some(0.0),
                end: Some(vocal_ts),
                words: Vec::new(),
            });
        }
        for line in data.lines {
            let shifted_start = line.start.map(|s| ((s + offset).max(0.0) * 100.0).round() / 100.0);
            let shifted_end = line.end.map(|e| ((e + offset).max(0.0) * 100.0).round() / 100.0);
            calibrated.push(LyricLine {
                text: line.text,
                start: shifted_start,
                end: shifted_end,
                words: line.words,
            });
        }
        data.lines = calibrated;
        data.source = LyricSource::OnlineAligned;
        let base_prov = data.provider.as_deref().unwrap_or("Online");
        data.provider = Some(format!("{base_prov} · Calibrada ({offset:+.1}s)"));
        return data;
    }

    let base_prov = data.provider.as_deref().unwrap_or("Online");
    data.provider = Some(format!("{base_prov} · Verificada"));
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_words(items: &[(&str, f64)]) -> Vec<TranscriptWord> {
        items
            .iter()
            .map(|(w, t)| TranscriptWord {
                word: (*w).to_string(),
                start: *t,
                end: *t + 0.4,
                probability: 0.95,
            })
            .collect()
    }

    #[test]
    fn maps_words_and_inserts_intro_for_late_vocals() {
        let lines = vec![
            "Quiero decirte que te amo".to_string(),
            "Desde la primera vez".to_string(),
            "Siempre estaré contigo".to_string(),
        ];
        let words = mk_words(&[
            ("quiero", 12.0),
            ("decirte", 12.5),
            ("que", 13.0),
            ("te", 13.2),
            ("amo", 13.5),
            ("siempre", 19.0),
            ("estare", 19.5),
            ("contigo", 20.0),
        ]);

        let lrc = map_words_to_original_lines(&lines, &words);
        assert_eq!(lrc[0], "[00:00.00](intro)");
        assert_eq!(lrc[1], "[00:12.00]Quiero decirte que te amo");
        assert!(lrc[2].starts_with("[00:15.") || lrc[2].starts_with("[00:16."));
        assert_eq!(lrc[3], "[00:19.00]Siempre estaré contigo");
    }
}
