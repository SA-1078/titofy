// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Decodificación nativa de audio en Rust (`symphonia` + `rubato`) a PCM mono `f32`.
//!
//! Soporta MP3, M4A/AAC, FLAC, OGG/Vorbis, WAV, ALAC, PCM y MKV/WebM completamente
//! en memoria sin lanzar procesos externos. Solo recurre a `ffmpeg` si el archivo
//! usa un contenedor/códec no cubierto (ej. `.wma`, `.avi`, `.mov`).

pub mod beats;

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use rubato::{FftFixedIn, Resampler};
use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Resultado de decodificación PCM mono normalizado `[-1.0, 1.0]`.
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub duration_secs: f64,
}

/// Decodifica cualquier archivo de audio a PCM mono `f32` conservando su frecuencia nativa
/// (sin remuestreo), ideal para análisis espectral STFT de alta fidelidad (44.1 / 48 kHz).
pub fn decode_native_mono_pcm<P: AsRef<Path>>(audio_path: P) -> Result<DecodedAudio> {
    let path = audio_path.as_ref();
    if !path.exists() {
        bail!("Archivo de audio no encontrado: {}", path.display());
    }
    match decode_with_symphonia_raw(path) {
        Ok(decoded) if !decoded.samples.is_empty() => Ok(decoded),
        Ok(_) => decode_with_ffmpeg_fallback(path, 44_100),
        Err(sym_err) => {
            log::debug!("Symphonia raw fallback ffmpeg ({sym_err})");
            decode_with_ffmpeg_fallback(path, 44_100)
        }
    }
}

/// Decodifica cualquier archivo de audio a PCM mono `f32` con la frecuencia objetivo
/// (16 000 Hz para Whisper, 2 000 Hz para análisis rápido).
pub fn decode_to_mono_pcm<P: AsRef<Path>>(
    audio_path: P,
    target_sample_rate: u32,
) -> Result<DecodedAudio> {
    let path = audio_path.as_ref();
    if !path.exists() {
        bail!("Archivo de audio no encontrado: {}", path.display());
    }
    if target_sample_rate == 0 {
        bail!("Frecuencia de muestreo objetivo inválida: 0");
    }

    match decode_with_symphonia(path, target_sample_rate) {
        Ok(decoded) if !decoded.samples.is_empty() => Ok(decoded),
        Ok(_) => {
            log::warn!("Symphonia devolvió 0 muestras para {}; intentando fallback ffmpeg", path.display());
            decode_with_ffmpeg_fallback(path, target_sample_rate)
        }
        Err(sym_err) => {
            log::debug!("Symphonia no pudo decodificar {} ({sym_err}); intentando fallback ffmpeg", path.display());
            decode_with_ffmpeg_fallback(path, target_sample_rate)
                .with_context(|| format!("Error decodificando audio {} (symphonia: {sym_err})", path.display()))
        }
    }
}

fn decode_with_symphonia_raw(path: &Path) -> Result<DecodedAudio> {
    let (mono, source_sr) = decode_symphonia_mono_samples(path)?;
    let duration_secs = if source_sr > 0 {
        mono.len() as f64 / source_sr as f64
    } else {
        0.0
    };
    Ok(DecodedAudio {
        samples: mono,
        sample_rate: source_sr,
        duration_secs,
    })
}

fn decode_with_symphonia(path: &Path, target_sr: u32) -> Result<DecodedAudio> {
    let (mono, source_sr) = decode_symphonia_mono_samples(path)?;
    if mono.is_empty() {
        return Ok(DecodedAudio {
            samples: Vec::new(),
            sample_rate: target_sr,
            duration_secs: 0.0,
        });
    }
    let duration_secs = mono.len() as f64 / source_sr as f64;
    let resampled = resample_mono(&mono, source_sr, target_sr)?;
    Ok(DecodedAudio {
        samples: resampled,
        sample_rate: target_sr,
        duration_secs,
    })
}

fn decode_symphonia_mono_samples(path: &Path) -> Result<(Vec<f32>, u32)> {
    let file = File::open(path)
        .with_context(|| format!("No se pudo abrir {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            // Gapless: recorta el retardo/relleno del codificador (25-50 ms en MP3/AAC)
            // para que los tiempos coincidan con los del reproductor.
            &FormatOptions {
                enable_gapless: true,
                ..FormatOptions::default()
            },
            &MetadataOptions::default(),
        )
        .context("Formato de audio no reconocido por symphonia")?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .context("No se encontró ninguna pista de audio válida")?;

    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    // `Some(0)` no es una frecuencia válida (daría duraciones infinitas): se trata como ausente.
    let declared_sr = codec_params.sample_rate.filter(|sr| *sr > 0);
    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .context("Códec de audio no soportado por symphonia")?;
    // Frecuencia real del primer bloque decodificado (la del `SignalSpec`): prevalece sobre la
    // declarada en `codec_params`, que puede faltar o ser errónea (p. ej. SBR en AAC).
    let mut actual_sr: Option<u32> = None;

    let mut mono: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                // Cambio de pista/parámetros: el decoder se recrea (un simple `reset()` no basta).
                decoder = symphonia::default::get_codecs()
                    .make(&codec_params, &DecoderOptions::default())
                    .context("No se pudo recrear el decoder tras ResetRequired")?;
                continue;
            }
            Err(err) => return Err(err.into()),
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(_)) => break,
            Err(err) => return Err(err.into()),
        };

        let spec = *decoded.spec();
        if actual_sr.is_none() && spec.rate > 0 {
            actual_sr = Some(spec.rate);
        }
        let channels = spec.channels.count().max(1);
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }

        let buf = sample_buf.get_or_insert_with(|| {
            SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
        });
        if buf.capacity() < decoded.capacity() * channels {
            *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        let interleaved = buf.samples();

        if channels == 1 {
            mono.extend_from_slice(interleaved);
        } else {
            let keep = channel_mix_mask(spec.channels);
            mono.reserve(frames);
            for frame in interleaved.chunks_exact(channels) {
                mono.push(downmix_frame(frame, &keep));
            }
        }
    }

    let source_sr = actual_sr
        .or(declared_sr)
        .context("La pista no especifica una frecuencia de muestreo válida")?;
    Ok((mono, source_sr))
}

/// Máscara de canales que participan en el downmix a mono: se excluyen los LFE
/// (efectos de baja frecuencia), que inflarían los graves del análisis. Si el layout
/// solo tuviera LFE se usan todos los canales.
pub(crate) fn channel_mix_mask(channels: Channels) -> Vec<bool> {
    let mut keep: Vec<bool> = channels
        .iter()
        .map(|c| c != Channels::LFE1 && c != Channels::LFE2)
        .collect();
    if !keep.iter().any(|k| *k) {
        keep.iter_mut().for_each(|k| *k = true);
    }
    keep
}

/// Promedia un frame intercalado usando solo los canales marcados en `keep`.
pub(crate) fn downmix_frame(frame: &[f32], keep: &[bool]) -> f32 {
    let (sum, n) = frame
        .iter()
        .zip(keep.iter())
        .filter(|(_, k)| **k)
        .fold((0.0_f32, 0usize), |(s, n), (v, _)| (s + *v, n + 1));
    if n == 0 {
        0.0
    } else {
        sum / n as f32
    }
}

/// Remuestrea audio mono `f32` de `source_sr` a `target_sr` usando `rubato::FftFixedIn`
/// respetando `input_frames_next()` y compensando `output_delay()` para cero deriva temporal.
pub fn resample_mono(input: &[f32], source_sr: u32, target_sr: u32) -> Result<Vec<f32>> {
    if source_sr == target_sr || input.is_empty() {
        return Ok(input.to_vec());
    }

    let mut resampler = FftFixedIn::<f32>::new(
        source_sr as usize,
        target_sr as usize,
        1024,
        2,
        1,
    )
    .context("Error inicializando FftFixedIn de rubato")?;

    let chunk_size = resampler.input_frames_next();
    if input.len() < chunk_size {
        return Ok(resample_linear(input, source_sr, target_sr));
    }

    let expected_len =
        ((input.len() as f64) * (target_sr as f64 / source_sr as f64)).round() as usize;
    let delay = resampler.output_delay();
    let mut output = Vec::with_capacity(expected_len + delay + chunk_size);

    let mut pos = 0usize;
    while pos + chunk_size <= input.len() {
        let waves_in = [&input[pos..pos + chunk_size]];
        let waves_out = resampler
            .process(&waves_in, None)
            .context("Error remuestreando bloque PCM")?;
        output.extend_from_slice(&waves_out[0]);
        pos += chunk_size;
    }

    // Procesar muestras restantes + vaciar latencia interna del filtro FFT
    let mut tail = Vec::with_capacity(chunk_size * 2);
    tail.extend_from_slice(&input[pos..]);
    let pad_for_delay = ((delay as f64) * (source_sr as f64 / target_sr as f64)).ceil() as usize;
    tail.resize(tail.len() + pad_for_delay + chunk_size, 0.0);

    let mut tpos = 0usize;
    while tpos + chunk_size <= tail.len() && output.len() < expected_len + delay {
        let waves_in = [&tail[tpos..tpos + chunk_size]];
        let waves_out = resampler
            .process(&waves_in, None)
            .context("Error remuestreando bloque final PCM")?;
        output.extend_from_slice(&waves_out[0]);
        tpos += chunk_size;
    }

    if output.len() > delay {
        output.drain(..delay);
    }
    output.truncate(expected_len);

    Ok(output)
}

fn resample_linear(input: &[f32], source_sr: u32, target_sr: u32) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let ratio = source_sr as f64 / target_sr as f64;
    let out_len = ((input.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = (src_pos.floor() as usize).min(input.len() - 1);
        let next = (idx + 1).min(input.len() - 1);
        let frac = (src_pos - idx as f64) as f32;
        out.push(input[idx] + (input[next] - input[idx]) * frac);
    }
    out
}

fn decode_with_ffmpeg_fallback(path: &Path, target_sr: u32) -> Result<DecodedAudio> {
    let sr_str = target_sr.to_string();
    let output = Command::new("ffmpeg")
        .args([
            "-v", "error",
            "-i",
        ])
        .arg(path)
        .args([
            "-vn",
            "-ac", "1",
            "-ar", &sr_str,
            "-f", "f32le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("ffmpeg no disponible para fallback de decodificación")?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("ffmpeg falló al decodificar {}: {}", path.display(), err.trim());
    }

    let bytes = output.stdout;
    let samples: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let duration_secs = samples.len() as f64 / target_sr as f64;

    Ok(DecodedAudio {
        samples,
        sample_rate: target_sr,
        duration_secs,
    })
}

#[cfg(test)]
mod tests;
