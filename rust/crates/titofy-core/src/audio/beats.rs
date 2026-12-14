// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Análisis espectral musical real (STFT de 32 bandas logarítmicas + Spectral Flux multibanda)
//! en Rust puro con `symphonia` + `rustfft`.
//!
//! - Decodifica a frecuencia nativa (44.1 / 48 kHz) en memoria sin `ffmpeg` ni remuestreo.
//! - Aplica ventana Hann (`N = 2048`, `hop = 512` ≈ 86 frames espectrales/s).
//! - Agrupa en 32 bandas logarítmicas de 32 Hz a 16 kHz (sub-bajo, bombo, voz, guitarras, platillos).
//! - Escala en decibelios (dB) + inclinación psicoacústica (+2.2 dB/octava) + normalización por banda.
//! - Calcula Spectral Flux multibanda para golpes reales de bombo, caja/voz y brillo/hi-hat.

use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::Result;
use base64::Engine as _;
use directories::ProjectDirs;
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};

use crate::audio::decode_native_mono_pcm;

pub const NUM_SPECTRUM_BANDS: usize = 32;
const FFT_SIZE: usize = 2048;
const HOP_SIZE: usize = 512;
const CACHE_VERSION: &str = "v2_stft32";

/// Evento percusivo detectado en la pista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioBeatEvent {
    #[serde(rename = "t")]
    pub time: f64,
    #[serde(rename = "s")]
    pub strength: f64,
}

/// Perfil acústico multibanda usado por los visualizadores GPU de Titofy.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioBeatProfile {
    pub frame_duration: f64,
    pub energy: Vec<f64>,
    pub low_energy: Vec<f64>,
    #[serde(default)]
    pub mid_energy: Vec<f64>,
    #[serde(default)]
    pub high_energy: Vec<f64>,
    pub beats: Vec<AudioBeatEvent>,
    #[serde(default)]
    pub num_bands: usize,
    /// Matriz `[frames * num_bands]` cuantizada a `u8` (`0..=255`) en base64 para transferencia instantánea.
    #[serde(default)]
    pub bands_b64: String,
}

/// Analiza una pista local generando (o recuperando de caché) el perfil STFT de 32 bandas + beats.
pub fn analyze_audio_beats<P: AsRef<Path>>(audio_path: P) -> Result<AudioBeatProfile> {
    let path = audio_path.as_ref();
    let meta = fs::metadata(path)?;
    let cache_file = beat_cache_file(path, &meta);

    if let Some(ref cf) = cache_file {
        if cf.exists() {
            if let Ok(raw) = fs::read_to_string(cf) {
                if let Ok(profile) = serde_json::from_str::<AudioBeatProfile>(&raw) {
                    if profile.num_bands == NUM_SPECTRUM_BANDS && !profile.bands_b64.is_empty() {
                        return Ok(profile);
                    }
                }
            }
        }
    }

    let decoded = decode_native_mono_pcm(path)?;
    let profile = stft_profile_from_pcm(&decoded.samples, decoded.sample_rate);

    if let Some(ref cf) = cache_file {
        if let Some(dir) = cf.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(&profile) {
            let _ = fs::write(cf, json);
        }
    }

    Ok(profile)
}

/// Calcula espectro musical de 32 bandas logarítmicas + Spectral Flux multibanda desde PCM mono.
pub fn stft_profile_from_pcm(samples: &[f32], sample_rate: u32) -> AudioBeatProfile {
    let sr = sample_rate.max(8_000);
    let frame_duration = HOP_SIZE as f64 / sr as f64;
    if samples.len() < FFT_SIZE {
        return AudioBeatProfile {
            frame_duration,
            energy: Vec::new(),
            low_energy: Vec::new(),
            mid_energy: Vec::new(),
            high_energy: Vec::new(),
            beats: Vec::new(),
            num_bands: NUM_SPECTRUM_BANDS,
            bands_b64: String::new(),
        };
    }

    let num_frames = (samples.len() - FFT_SIZE) / HOP_SIZE + 1;
    let hann: Vec<f32> = (0..FFT_SIZE)
        .map(|n| 0.5 * (1.0 - (2.0 * PI * n as f32 / (FFT_SIZE - 1) as f32).cos()))
        .collect();

    let (bin_ranges, tilt_db) = build_log_band_table(sr, FFT_SIZE, NUM_SPECTRUM_BANDS);

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let mut buffer = vec![Complex::new(0.0_f32, 0.0_f32); FFT_SIZE];
    let mut scratch = vec![Complex::new(0.0_f32, 0.0_f32); fft.get_inplace_scratch_len()];
    let inv_fft = 2.0_f32 / FFT_SIZE as f32;

    // Almacenar valores dB crudos por banda [band][frame] para normalizar adaptivamente cada banda
    let mut band_db: Vec<Vec<f32>> = vec![Vec::with_capacity(num_frames); NUM_SPECTRUM_BANDS];
    let mut raw_low = Vec::with_capacity(num_frames);
    let mut raw_mid = Vec::with_capacity(num_frames);
    let mut raw_high = Vec::with_capacity(num_frames);
    let mut raw_energy = Vec::with_capacity(num_frames);
    let mut prev_mag = vec![0.0_f32; NUM_SPECTRUM_BANDS];
    let mut low_flux_vec = Vec::with_capacity(num_frames);

    for f_idx in 0..num_frames {
        let start = f_idx * HOP_SIZE;
        let frame_slice = &samples[start..start + FFT_SIZE];

        for i in 0..FFT_SIZE {
            buffer[i] = Complex::new(frame_slice[i] * hann[i], 0.0);
        }
        fft.process_with_scratch(&mut buffer, &mut scratch);

        let mut low_acc = 0.0_f64;
        let mut mid_acc = 0.0_f64;
        let mut high_acc = 0.0_f64;
        let mut low_flux = 0.0_f64;

        for b in 0..NUM_SPECTRUM_BANDS {
            let (b0, b1) = bin_ranges[b];
            let mut sum_sq = 0.0_f32;
            let count = (b1 - b0).max(1);
            for c in &buffer[b0..b1] {
                let re = c.re * inv_fft;
                let im = c.im * inv_fft;
                sum_sq += re * re + im * im;
            }
            let rms_mag = (sum_sq / count as f32).sqrt();
            let db = 20.0 * (rms_mag + 1e-6_f32).log10() + tilt_db[b];
            band_db[b].push(db);

            let pos_flux = (rms_mag - prev_mag[b]).max(0.0) as f64;
            prev_mag[b] = rms_mag;

            let mag64 = rms_mag as f64;
            if b <= 5 {
                low_acc += mag64;
                low_flux += pos_flux;
            } else if b <= 18 {
                mid_acc += mag64 + pos_flux * 0.6;
            } else {
                high_acc += mag64 + pos_flux * 0.8;
            }
        }

        let l = low_acc / 6.0;
        let m = mid_acc / 13.0;
        let h = high_acc / 13.0;
        raw_low.push(l);
        raw_mid.push(m);
        raw_high.push(h);
        low_flux_vec.push(low_flux / 6.0);
        raw_energy.push(l * 0.45 + m * 0.35 + h * 0.20);
    }

    // Normalizar cada una de las 32 bandas a [0..255] en dB con puerta de ruido limpia
    let mut bands_u8 = vec![0u8; num_frames * NUM_SPECTRUM_BANDS];
    for b in 0..NUM_SPECTRUM_BANDS {
        let mut sorted = band_db[b].clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let p_floor = sorted[(sorted.len() as f64 * 0.12) as usize].max(-72.0);
        let p_ceil = sorted[((sorted.len() as f64 * 0.985) as usize).min(sorted.len() - 1)];
        let span = (p_ceil - p_floor).max(16.0);

        for f in 0..num_frames {
            let norm = ((band_db[b][f] - p_floor) / span).clamp(0.0, 1.0);
            // Curva gamma suave para contraste musical claro entre silencio y notas activas
            let shaped = norm.powf(1.18);
            bands_u8[f * NUM_SPECTRUM_BANDS + b] = (shaped * 255.0).round() as u8;
        }
    }

    let energy = normalize_percentiles(&raw_energy);
    let low_energy = normalize_percentiles(&raw_low);
    let mid_energy = normalize_percentiles(&raw_mid);
    let high_energy = normalize_percentiles(&raw_high);
    let low_flux_norm = normalize_percentiles(&low_flux_vec);

    // Detección de beats reales combinando energía grave + Spectral Flux positivo en graves
    let mut beats = Vec::new();
    if num_frames >= 7 {
        for i in 3..(num_frames - 3) {
            let score = low_energy[i] * 0.55 + low_flux_norm[i] * 0.45;
            let local_avg = (low_energy[i - 3]
                + low_energy[i - 2]
                + low_energy[i - 1]
                + low_energy[i + 1]
                + low_energy[i + 2]
                + low_energy[i + 3])
                / 6.0;
            let time = i as f64 * frame_duration;
            let prev_t = beats.last().map(|b: &AudioBeatEvent| b.time).unwrap_or(-1.0);

            if score > 0.44
                && low_energy[i] > local_avg * 1.12
                && low_flux_norm[i] > 0.28
                && (time - prev_t) >= 0.17
            {
                beats.push(AudioBeatEvent {
                    time,
                    strength: score.clamp(0.35, 1.0),
                });
            }
        }
    }

    let bands_b64 = base64::engine::general_purpose::STANDARD.encode(&bands_u8);

    AudioBeatProfile {
        frame_duration,
        energy,
        low_energy,
        mid_energy,
        high_energy,
        beats,
        num_bands: NUM_SPECTRUM_BANDS,
        bands_b64,
    }
}

/// Construye la tabla de rangos de bins FFT en escala logarítmica musical (32 Hz → 16 kHz)
/// y la compensación de inclinación psicoacústica (+2.2 dB/octava).
fn build_log_band_table(sr: u32, fft_size: usize, num_bands: usize) -> (Vec<(usize, usize)>, Vec<f32>) {
    let f_min = 32.0_f64;
    let f_max = 16_000.0_f64.min(sr as f64 * 0.45);
    let max_bin = fft_size / 2;
    let hz_per_bin = sr as f64 / fft_size as f64;

    let mut ranges = Vec::with_capacity(num_bands);
    let mut tilts = Vec::with_capacity(num_bands);
    let mut prev_end = 1usize;

    for i in 0..num_bands {
        let f0 = f_min * (f_max / f_min).powf(i as f64 / num_bands as f64);
        let f1 = f_min * (f_max / f_min).powf((i + 1) as f64 / num_bands as f64);
        let center_hz = (f0 * f1).sqrt();

        let b0 = ((f0 / hz_per_bin).floor() as usize).max(prev_end).min(max_bin - 1);
        let b1 = ((f1 / hz_per_bin).ceil() as usize).max(b0 + 1).min(max_bin);
        prev_end = b0 + 1;

        ranges.push((b0, b1));
        let octaves_above_min = (center_hz / f_min).log2().max(0.0) as f32;
        tilts.push(octaves_above_min * 2.2);
    }

    (ranges, tilts)
}

fn normalize_percentiles(values: &[f64]) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let floor = sorted[(sorted.len() as f64 * 0.08).floor() as usize];
    let ceiling = sorted[((sorted.len() as f64 * 0.96).floor() as usize).min(sorted.len() - 1)];
    let range = if (ceiling - floor).abs() < 1e-6 {
        1.0
    } else {
        ceiling - floor
    };
    values
        .iter()
        .map(|&v| ((v - floor) / range).clamp(0.0, 1.0))
        .collect()
}

fn beat_cache_file(audio_path: &Path, meta: &fs::Metadata) -> Option<PathBuf> {
    let proj = ProjectDirs::from("com", "titofy", "Titofy")?;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let key_str = format!("{CACHE_VERSION}|{}|{}|{}", audio_path.display(), meta.len(), mtime_ms);
    let hash = fnv1a_31(&key_str);
    Some(proj.data_local_dir().join("audio_analysis").join(format!("{hash}.json")))
}

fn fnv1a_31(value: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in value.as_bytes() {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(16777619) & 0x7fff_ffff;
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_bass_mid_and_treble_musical_frequencies() {
        let sr = 44_100u32;
        let total = sr as usize; // 1 segundo
        let make_tone = |freq: f32| -> Vec<f32> {
            (0..total)
                .map(|i| (2.0 * PI * freq * i as f32 / sr as f32).sin() * 0.8)
                .collect()
        };

        // 1. Mezcla con tono grave (80 Hz) al inicio y agudo (6000 Hz) al final
        let mut pcm = vec![0.0_f32; total];
        let low_tone = make_tone(80.0);
        let high_tone = make_tone(6_000.0);
        pcm[..total / 2].copy_from_slice(&low_tone[..total / 2]);
        pcm[total / 2..].copy_from_slice(&high_tone[total / 2..]);

        let profile = stft_profile_from_pcm(&pcm, sr);
        assert_eq!(profile.num_bands, 32);
        assert!(!profile.bands_b64.is_empty());

        let raw = base64::engine::general_purpose::STANDARD
            .decode(&profile.bands_b64)
            .expect("base64");
        let n_frames = raw.len() / 32;
        assert!(n_frames > 70);

        // En el primer cuarto debe dominar el grave; en el último cuarto debe dominar el agudo
        let f_low = n_frames / 4;
        let f_high = (n_frames * 3) / 4;
        let bass_energy_early: u32 = raw[f_low * 32..f_low * 32 + 6].iter().map(|&v| v as u32).sum();
        let treble_energy_early: u32 = raw[f_low * 32 + 22..f_low * 32 + 32].iter().map(|&v| v as u32).sum();
        assert!(bass_energy_early > treble_energy_early);

        let bass_energy_late: u32 = raw[f_high * 32..f_high * 32 + 6].iter().map(|&v| v as u32).sum();
        let treble_energy_late: u32 = raw[f_high * 32 + 22..f_high * 32 + 32].iter().map(|&v| v as u32).sum();
        assert!(treble_energy_late > bass_energy_late);
    }
}
