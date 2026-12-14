// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Transcripción completa: post-procesado, clasificación de secciones y formateo `.lrc`.

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::config::{TranscriptionConfig, TranscriptionResult};
use super::WhisperManager;
use crate::models::{to_lrc_timestamp, LyricData, LyricLine, LyricSource, LyricWord};
use crate::postprocess::{
    estimate_transcription_quality, music_detector::classify_sections, postprocess_segments,
    split_long_segment, clean_transcribed_text,
};

impl WhisperManager {
    /// Transcribe un archivo de audio aplicando post-procesado, clasificación de secciones
    /// y formateo `.lrc`, guardando en `output_path` si se especifica.
    pub fn transcribe_audio<F>(
        &self,
        audio_path: &Path,
        output_path: Option<&Path>,
        model_name: &str,
        language: &str,
        cfg: &TranscriptionConfig,
        on_progress: F,
    ) -> Result<TranscriptionResult>
    where
        F: FnMut(i32) + 'static,
    {
        if let Some(out) = output_path {
            if let Some(dir) = out.parent() {
                let _ = fs::create_dir_all(dir);
            }
            if out.exists() {
                let _ = fs::remove_file(out);
            }
        }

        let (mut segments, detected_lang, duration, model_used, used_gpu) =
            self.run_raw_inference(audio_path, model_name, language, cfg, on_progress)?;

        let title = audio_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Desconocido");

        if segments.is_empty() {
            let lrc = format!(
                "[ti:{title}]\n[by:Titofy — Whisper {model_used} | Instrumental]\n[00:00.00] (instrumental)\n"
            );
            if let Some(out) = output_path {
                fs::write(out, &lrc)?;
            }
            return Ok(TranscriptionResult {
                segments: Vec::new(),
                detected_language: detected_lang,
                is_instrumental: true,
                quality: estimate_transcription_quality(&[], Some(duration)),
                lrc_content: lrc,
                model_used,
                used_gpu,
            });
        }

        let quality = estimate_transcription_quality(&segments, Some(duration));

        if cfg.postprocess {
            segments = postprocess_segments(&segments, cfg.postprocess_threshold);
        }
        if cfg.classify_music_sections {
            let total_dur = if duration > 0.0 {
                duration
            } else {
                segments.last().map(|s| s.end).unwrap_or(180.0)
            };
            classify_sections(&mut segments, total_dur);
        }

        let mut lrc_lines = vec![
            format!("[ti:{title}]"),
            format!("[by:Titofy — Whisper {model_used} | lang:{detected_lang}]"),
            String::new(),
        ];

        if cfg.word_mode {
            for seg in &segments {
                for w in &seg.words {
                    let cleaned = clean_transcribed_text(&w.word, &detected_lang);
                    if !cleaned.is_empty() {
                        lrc_lines.push(format!("[{}]{cleaned}", to_lrc_timestamp(w.start)));
                    }
                }
            }
        } else {
            for seg in &segments {
                let trimmed = seg.text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                for (t, part) in split_long_segment(trimmed, seg.start, seg.end, 42) {
                    lrc_lines.push(format!("[{}]{part}", to_lrc_timestamp(t)));
                }
            }
        }

        let lrc_content = lrc_lines.join("\n");
        if let Some(out) = output_path {
            fs::write(out, &lrc_content)?;
        }

        Ok(TranscriptionResult {
            segments,
            detected_language: detected_lang,
            is_instrumental: false,
            quality,
            lrc_content,
            model_used,
            used_gpu,
        })
    }

    /// Transcribe y convierte el resultado directamente en `LyricData` para el resolver híbrido.
    pub fn transcribe_to_lyric_data<F>(
        &self,
        audio_path: &Path,
        title: &str,
        artist: &str,
        duration: Option<i32>,
        model_name: &str,
        language: &str,
        cfg: &TranscriptionConfig,
        on_progress: F,
    ) -> Result<LyricData>
    where
        F: FnMut(i32) + 'static,
    {
        let res = self.transcribe_audio(audio_path, None, model_name, language, cfg, on_progress)?;
        let mut data = LyricData::from_lrc_string(
            &res.lrc_content,
            title,
            artist,
            duration,
            LyricSource::AiGenerated,
            Some(res.detected_language.clone()),
            None,
            Some("whisper_local".to_string()),
        );
        if data.lines.is_empty() && !res.segments.is_empty() {
            data.lines = res
                .segments
                .into_iter()
                .map(|s| LyricLine {
                    text: s.text,
                    start: Some(s.start),
                    end: Some(s.end),
                    words: s
                        .words
                        .into_iter()
                        .map(|w| LyricWord {
                            text: w.word,
                            start: w.start,
                            end: w.end,
                        })
                        .collect(),
                })
                .collect();
        }
        Ok(data)
    }
}
