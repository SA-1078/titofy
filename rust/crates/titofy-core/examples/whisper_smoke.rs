// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.
//
// Benchmark end-to-end de Fase 0/2:
// - Enumera GPUs Vulkan / Metal
// - Descarga modelo GGML FP16 oficial (`base`, `small` o `turbo`) si falta
// - Lee metadatos con `lofty` y decodifica con `symphonia + rubato` (sin ffmpeg)
// - Ejecuta inferencia GPU Vulkan/Metal con `WhisperManager` midiendo tiempos y RTF
//
// Uso:
//   cargo run --release --features vulkan --example whisper_smoke -- [base|small|turbo] [ruta_audio] [idioma=auto]

use std::env;
use std::path::Path;
use std::time::Instant;

use anyhow::Result;
use titofy_core::metadata::read_audio_metadata;
use titofy_core::providers::build_http_client;
use titofy_core::whisper::{
    download_model, is_model_downloaded, models_dir, TranscriptionConfig, WhisperManager,
};
use titofy_core::{active_gpu_backend, list_gpu_devices, VERSION};

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    println!("=== Titofy Core v{VERSION} — Vulkan/Metal Whisper Benchmark ===");
    println!("Backend compilado : {}", active_gpu_backend());
    println!("Directorio modelos: {}", models_dir().display());

    let devices = list_gpu_devices();
    if devices.is_empty() {
        println!("GPUs enumeradas   : (ninguna / modo CPU o backend sin enumeración)");
    } else {
        for dev in &devices {
            let free_mb = dev.vram_free_bytes / (1024 * 1024);
            let total_mb = dev.vram_total_bytes / (1024 * 1024);
            println!(
                "GPU #{:<2}           : {} ({free_mb} MiB libres / {total_mb} MiB totales)",
                dev.id, dev.name
            );
        }
    }

    if args.len() < 2 {
        println!("\nUso: whisper_smoke <base|small|turbo> [ruta_audio] [idioma=auto]");
        return Ok(());
    }

    let model_id = &args[1];
    if !is_model_downloaded(model_id) {
        println!("\nDescargando modelo FP16 oficial '{model_id}' desde Hugging Face...");
        let client = build_http_client(600);
        let t_dl = Instant::now();
        let (path, sha) = download_model(&client, model_id, |p| {
            let mb = p.downloaded_bytes / (1024 * 1024);
            let tot = p.total_bytes / (1024 * 1024);
            eprint!("\rDescargando: {:5.1}% ({mb}/{tot} MB)", p.percent);
        })
        .await?;
        eprintln!();
        println!(
            "Descargado en {:.2}s → {} (sha256: {}...)",
            t_dl.elapsed().as_secs_f64(),
            path.display(),
            &sha[..16.min(sha.len())]
        );
    } else {
        println!("\nModelo FP16 '{model_id}' ya presente en caché local.");
    }

    let Some(audio_arg) = args.get(2) else {
        return Ok(());
    };
    let audio_path = Path::new(audio_arg);
    let lang = args.get(3).map(String::as_str).unwrap_or("auto");

    if let Ok(meta) = read_audio_metadata(audio_path, true) {
        println!(
            "Metadatos (lofty) : {:?} - {:?} ({:.1}s, portada: {} bytes)",
            meta.artist,
            meta.title,
            meta.duration_ms as f64 / 1000.0,
            meta.picture_bytes.as_ref().map(|b| b.len()).unwrap_or(0)
        );
    }

    let manager = WhisperManager::new();
    let t_total = Instant::now();
    let res = manager.transcribe_audio(
        audio_path,
        None,
        model_id,
        lang,
        &TranscriptionConfig::default(),
        |pct| {
            eprint!("\rProgreso Whisper: {pct:3}%");
        },
    )?;
    eprintln!();

    let total_secs = t_total.elapsed().as_secs_f64();
    println!(
        "\nCompletado en {:.2}s | GPU={} | modelo={} | idioma={} | segmentos={} | calidad={}%",
        total_secs,
        res.used_gpu,
        res.model_used,
        res.detected_language,
        res.segments.len(),
        res.quality.overall_score
    );
    println!("\n--- Primeras 10 líneas LRC ---");
    for line in res.lrc_content.lines().take(13) {
        println!("{line}");
    }

    Ok(())
}
