// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Inferencia cruda de Whisper: segmentos y palabras con timestamps.

use std::path::Path;

use anyhow::{bail, Context, Result};
use whisper_rs::{FullParams, SamplingStrategy};

use super::config::TranscriptionConfig;
use super::words::{group_tokens_into_words, RawToken};
use super::WhisperManager;
use crate::audio::decode_to_mono_pcm;
use crate::postprocess::{clean_transcribed_text, TranscriptSegment, TranscriptWord};

impl WhisperManager {
    /// Ejecuta inferencia cruda de Whisper devolviendo segmentos y palabras con timestamps.
    pub fn run_raw_inference<F>(
        &self,
        audio_path: &Path,
        model_name: &str,
        language: &str,
        cfg: &TranscriptionConfig,
        on_progress: F,
    ) -> Result<(Vec<TranscriptSegment>, String, f64, String, bool)>
    where
        F: FnMut(i32) + 'static,
    {
        let decoded = decode_to_mono_pcm(audio_path, 16_000)?;
        if decoded.samples.is_empty() {
            bail!("El archivo de audio está vacío o no contiene muestras válidas");
        }

        let (ctx, model_used, used_gpu) = self.get_or_load(model_name)?;
        let mut state = ctx
            .create_state()
            .context("No se pudo crear WhisperState")?;

        let mut params = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: cfg.beam_size.clamp(1, 10),
            patience: -1.0,
        });

        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(1, 4))
            .unwrap_or(4) as i32;
        params.set_n_threads(threads);
        params.set_no_context(!cfg.condition_on_previous_text);
        params.set_no_speech_thold(cfg.no_speech_threshold);
        params.set_entropy_thold(cfg.entropy_threshold);
        params.set_temperature(0.0);
        params.set_temperature_inc(0.2);
        params.set_token_timestamps(true);
        params.set_split_on_word(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        let effective_lang = if language.is_empty() || language.eq_ignore_ascii_case("auto") {
            None
        } else {
            Some(language)
        };
        params.set_language(effective_lang);

        if let Some(ref prompt) = cfg.initial_prompt {
            if !prompt.trim().is_empty() {
                params.set_initial_prompt(prompt);
            }
        }

        params.set_progress_callback_safe(on_progress);

        state
            .full(params, &decoded.samples)
            .context("Error durante la inferencia de Whisper")?;

        let detected_lang = whisper_rs::get_lang_str(state.full_lang_id_from_state())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                if language == "auto" {
                    "es".to_string()
                } else {
                    language.to_string()
                }
            });

        let mut segments = Vec::new();
        for seg in state.as_iter() {
            let start = (seg.start_timestamp() as f64) / 100.0;
            let end = (seg.end_timestamp() as f64) / 100.0;
            let raw_text = seg.to_str_lossy().unwrap_or_default().into_owned();
            let text = clean_transcribed_text(&raw_text, &detected_lang);
            if text.is_empty() {
                continue;
            }

            let words = extract_words_from_segment(&seg, start, end);
            let avg_prob = if !words.is_empty() {
                Some(words.iter().map(|w| w.probability).sum::<f64>() / words.len() as f64)
            } else {
                Some((1.0 - seg.no_speech_probability() as f64).clamp(0.0, 1.0))
            };

            segments.push(TranscriptSegment {
                start,
                end,
                text,
                words,
                probability: avg_prob,
            });
        }

        Ok((
            segments,
            detected_lang,
            decoded.duration_secs,
            model_used,
            used_gpu,
        ))
    }
}

/// Extrae los tokens crudos (bytes, tiempos y probabilidad) y los agrupa en palabras.
fn extract_words_from_segment(
    seg: &whisper_rs::WhisperSegment<'_>,
    seg_start: f64,
    seg_end: f64,
) -> Vec<TranscriptWord> {
    let tokens: Vec<RawToken> = (0..seg.n_tokens())
        .filter_map(|i| seg.get_token(i))
        .map(|token| {
            let td = token.token_data();
            RawToken {
                bytes: token.to_bytes().map(<[u8]>::to_vec).unwrap_or_default(),
                t0: td.t0,
                t1: td.t1,
                prob: td.p as f64,
            }
        })
        .collect();
    group_tokens_into_words(&tokens, seg_start, seg_end)
}
