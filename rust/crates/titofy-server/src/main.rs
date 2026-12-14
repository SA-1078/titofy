// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! `titofy-server`: servidor HTTP local (Axum) y subcomandos CLI (`transcribe`, `align`)
//! sobre `titofy-core` (Vulkan/Metal/CPU, 0 % Python).

mod http;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use titofy_core::providers::build_http_client;
use titofy_core::whisper::align::align_lyrics_text;
use titofy_core::whisper::{
    download_model, is_model_downloaded, TranscriptionConfig, WhisperManager,
};
use titofy_core::{active_gpu_backend, VERSION};

#[derive(Parser)]
#[command(name = "titofy-server", version = VERSION, about = "Motor nativo Rust para Titofy CLI")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Inicia el servidor HTTP local compatible con Titofy CLI (default: 127.0.0.1:8642).
    Serve {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 8642)]
        port: u16,
        #[arg(long)]
        lrc_dir: Option<PathBuf>,
    },
    /// Transcribe un audio a `.lrc` con Whisper nativo (descarga el modelo FP16 si falta).
    Transcribe {
        audio: PathBuf,
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        #[arg(short = 'm', long, default_value = "small")]
        model: String,
        #[arg(short = 'l', long, default_value = "auto")]
        language: String,
        #[arg(long)]
        words: bool,
        #[arg(long)]
        force: bool,
    },
    /// Alinea un archivo `.txt` con letras contra un audio local (Forced Alignment).
    Align {
        audio: PathBuf,
        #[arg(short = 't', long)]
        lyrics: PathBuf,
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        #[arg(short = 'm', long, default_value = "base")]
        model: String,
        #[arg(short = 'l', long, default_value = "es")]
        language: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        None => {
            let dirs = default_cache_dirs(None);
            http::run_server("127.0.0.1", 8642, dirs).await
        }
        Some(Commands::Serve { host, port, lrc_dir }) => {
            let dirs = default_cache_dirs(lrc_dir);
            http::run_server(&host, port, dirs).await
        }
        Some(Commands::Transcribe {
            audio,
            output,
            model,
            language,
            words,
            force: _,
        }) => {
            ensure_model_present(&model).await?;
            let out_path = output.unwrap_or_else(|| audio.with_extension("lrc"));
            let manager = WhisperManager::new();
            let cfg = TranscriptionConfig {
                word_mode: words,
                ..Default::default()
            };
            let start = Instant::now();
            println!(
                "🎵 Titofy Rust ({}) — Transcribiendo '{}' [modelo={model}, idioma={language}]",
                active_gpu_backend(),
                audio.file_name().and_then(|s| s.to_str()).unwrap_or("")
            );
            let res = manager.transcribe_audio(
                &audio,
                Some(&out_path),
                &model,
                &language,
                &cfg,
                move |pct| {
                    let p = pct.clamp(0, 100);
                    let filled = (p as usize * 20) / 100;
                    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(20 - filled));
                    let elapsed = start.elapsed().as_secs_f64();
                    let rem = if p > 0 {
                        ((elapsed / (p as f64 / 100.0)) - elapsed).max(0.0) as u64
                    } else {
                        0
                    };
                    print!("\r→ Transcribiendo  {bar}  {p}%  ·  {}:{:02} restantes   ", rem / 60, rem % 60);
                    let _ = std::io::stdout().flush();
                },
            )?;
            println!(
                "\n✅ LRC generado en {} ({} segmentos, calidad {}%, {:.2}s)",
                out_path.display(),
                res.segments.len(),
                res.quality.overall_score,
                start.elapsed().as_secs_f64()
            );
            Ok(())
        }
        Some(Commands::Align {
            audio,
            lyrics,
            output,
            model,
            language,
        }) => {
            ensure_model_present(&model).await?;
            let lyrics_text = fs::read_to_string(&lyrics)
                .with_context(|| format!("No se pudo leer archivo de letras: {}", lyrics.display()))?;
            let out_path = output.unwrap_or_else(|| audio.with_extension("lrc"));
            let manager = WhisperManager::new();
            let start = Instant::now();
            println!("🎯 Titofy Rust — Forced Alignment ({model})...");
            align_lyrics_text(
                &manager,
                &audio,
                &lyrics_text,
                Some(&out_path),
                &model,
                &language,
                |pct| {
                    print!("\r→ Alineando {pct:3}%   ");
                    let _ = std::io::stdout().flush();
                },
            )?;
            println!(
                "\n✅ Alineación guardada en {} ({:.2}s)",
                out_path.display(),
                start.elapsed().as_secs_f64()
            );
            Ok(())
        }
    }
}

async fn ensure_model_present(model: &str) -> Result<()> {
    if !is_model_downloaded(model) {
        println!("⏳ El modelo '{model}' se descargará automáticamente (FP16 oficial)...");
        let client = build_http_client(900);
        download_model(&client, model, |p| {
            print!("\rDescargando {model}: {:5.1}%   ", p.percent);
            let _ = std::io::stdout().flush();
        })
        .await?;
        println!();
    }
    Ok(())
}

fn default_cache_dirs(explicit: Option<PathBuf>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = explicit {
        dirs.push(d);
    }
    if let Ok(cwd) = std::env::current_dir() {
        for cand in [cwd.join("lrc"), cwd.join("cli/lrc")] {
            if cand.exists() {
                dirs.push(cand);
            }
        }
    }
    if dirs.is_empty() {
        dirs.push(std::env::temp_dir().join("titofy/lrc"));
    }
    dirs
}
