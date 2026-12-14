// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Motor de inferencia Whisper local (`whisper-rs` / `whisper.cpp`) con aceleración
//! Vulkan/Metal y fallback automático seguro a CPU.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::active_gpu_backend;
use crate::audio::decode_to_mono_pcm;
use crate::models::{to_lrc_timestamp, LyricData, LyricLine, LyricSource, LyricWord};
use crate::postprocess::{
    clean_transcribed_text, estimate_transcription_quality, music_detector::classify_sections,
    postprocess_segments, split_long_segment, TranscriptSegment, TranscriptWord,
    TranscriptionQuality,
};
use crate::whisper::models::{
    canonical_model_id, get_best_available_model, is_model_downloaded, model_file_path,
};

/// Configuración de decodificación Whisper equivalente a `backend/config.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionConfig {
    pub beam_size: i32,
    pub no_speech_threshold: f32,
    pub entropy_threshold: f32,
    pub condition_on_previous_text: bool,
    pub word_mode: bool,
    pub postprocess: bool,
    pub postprocess_threshold: i32,
    pub classify_music_sections: bool,
    pub initial_prompt: Option<String>,
}

impl Default for TranscriptionConfig {
    fn default() -> Self {
        Self {
            beam_size: 5,
            no_speech_threshold: 0.55,
            entropy_threshold: 2.8,
            condition_on_previous_text: false,
            word_mode: false,
            postprocess: true,
            postprocess_threshold: 85,
            classify_music_sections: true,
            initial_prompt: None,
        }
    }
}

/// Resultado completo de una transcripción local.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionResult {
    pub segments: Vec<TranscriptSegment>,
    pub detected_language: String,
    pub is_instrumental: bool,
    pub quality: TranscriptionQuality,
    pub lrc_content: String,
    pub model_used: String,
    pub used_gpu: bool,
}

struct LoadedModel {
    id: String,
    used_gpu: bool,
    ctx: Arc<WhisperContext>,
}

/// Gestor thread-safe que mantiene como máximo 1 modelo Whisper cargado en RAM/VRAM.
#[derive(Default)]
pub struct WhisperManager {
    loaded: Mutex<Option<LoadedModel>>,
}

impl WhisperManager {
    pub fn new() -> Self {
        Self {
            loaded: Mutex::new(None),
        }
    }

    /// Devuelve el identificador del modelo actualmente residente en memoria, si hay alguno.
    pub fn loaded_model_id(&self) -> Option<String> {
        self.loaded
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|m| m.id.clone()))
    }

    /// Libera explícitamente el modelo residente en RAM/VRAM.
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = None;
        }
    }

    /// Carga (o reutiliza desde caché en RAM) el modelo GGML FP16 indicado.
    pub fn get_or_load(&self, requested_model: &str) -> Result<(Arc<WhisperContext>, String, bool)> {
        let effective = get_best_available_model(requested_model);
        let canon = canonical_model_id(effective);

        {
            let guard = self.loaded.lock().map_err(|_| anyhow::anyhow!("Mutex envenenado"))?;
            if let Some(ref loaded) = *guard {
                if loaded.id == canon {
                    return Ok((Arc::clone(&loaded.ctx), loaded.id.clone(), loaded.used_gpu));
                }
            }
        }

        if !is_model_downloaded(canon) {
            bail!(
                "El modelo Whisper '{}' no está descargado todavía. Descárgalo desde Ajustes o IA Studio.",
                canon
            );
        }

        let path = model_file_path(canon);
        let path_str = path.to_string_lossy().into_owned();

        // Liberar modelo previo antes de reservar nueva VRAM/RAM
        self.unload();

        let want_gpu = active_gpu_backend() != "cpu";
        let (ctx, used_gpu) = if want_gpu {
            let mut gpu_params = WhisperContextParameters::default();
            gpu_params.use_gpu(true);
            gpu_params.flash_attn(true);

            match WhisperContext::new_with_params(&path_str, gpu_params) {
                Ok(c) => {
                    log::info!("Modelo '{}' cargado en GPU ({})", canon, active_gpu_backend());
                    (c, true)
                }
                Err(gpu_err) => {
                    log::warn!(
                        "Falló carga de '{}' en GPU ({gpu_err}). Conmutando a CPU...",
                        canon
                    );
                    let mut cpu_params = WhisperContextParameters::default();
                    cpu_params.use_gpu(false);
                    let c = WhisperContext::new_with_params(&path_str, cpu_params)
                        .with_context(|| format!("No se pudo cargar modelo '{}' en CPU", canon))?;
                    (c, false)
                }
            }
        } else {
            let mut cpu_params = WhisperContextParameters::default();
            cpu_params.use_gpu(false);
            let c = WhisperContext::new_with_params(&path_str, cpu_params)
                .with_context(|| format!("No se pudo cargar modelo '{}' en CPU", canon))?;
            (c, false)
        };

        let arc_ctx = Arc::new(ctx);
        if let Ok(mut guard) = self.loaded.lock() {
            *guard = Some(LoadedModel {
                id: canon.to_string(),
                used_gpu,
                ctx: Arc::clone(&arc_ctx),
            });
        }

        Ok((arc_ctx, canon.to_string(), used_gpu))
    }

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

/// Agrupa sub-tokens BPE de `whisper.cpp` en palabras completas con marcas de tiempo precisas.
fn extract_words_from_segment(
    seg: &whisper_rs::WhisperSegment<'_>,
    seg_start: f64,
    seg_end: f64,
) -> Vec<TranscriptWord> {
    let n_tokens = seg.n_tokens();
    let mut words: Vec<TranscriptWord> = Vec::new();

    for i in 0..n_tokens {
        let Some(token) = seg.get_token(i) else {
            continue;
        };
        let raw = token.to_str_lossy().unwrap_or_default();
        if raw.is_empty() || (raw.starts_with('[') && raw.ends_with(']')) || raw.starts_with("<|") {
            continue;
        }

        let td = token.token_data();
        let t_start = if td.t0 >= 0 {
            (td.t0 as f64) / 100.0
        } else {
            seg_start
        };
        let t_end = if td.t1 >= td.t0 && td.t1 > 0 {
            (td.t1 as f64) / 100.0
        } else {
            t_start + 0.15
        };
        let prob = td.p as f64;

        let starts_new_word = raw.starts_with(' ') || words.is_empty();
        let piece = raw.trim();
        if piece.is_empty() {
            continue;
        }

        if starts_new_word {
            words.push(TranscriptWord {
                word: piece.to_string(),
                start: t_start.max(seg_start),
                end: t_end.min(seg_end.max(t_start + 0.05)),
                probability: prob,
            });
        } else if let Some(last) = words.last_mut() {
            last.word.push_str(piece);
            last.end = t_end.max(last.end);
            last.probability = (last.probability + prob) * 0.5;
        }
    }

    words
}
