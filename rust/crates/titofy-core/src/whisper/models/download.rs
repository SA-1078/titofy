// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Descarga streaming de modelos GGML con reanudación (`Range`), timeout por inactividad,
//! bloqueo por archivo, escritura atómica `.part` → `.bin` y verificación de tamaño y SHA-256
//! sobre el archivo completo.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::part::{cleanup_orphan_parts, plan_resume, DownloadGuard, ResumePlan, ORPHAN_MAX_AGE};
use super::{
    model_spec, models_dir, verify_model_digest, DownloadProgress, ModelSpec,
    HF_GGML_BASE_URL,
};

/// Ajustes de robustez de la descarga (configurables para los tests).
#[derive(Debug, Clone, Copy)]
pub(super) struct Tuning {
    /// Tiempo máximo sin recibir bytes antes de dar la conexión por muerta.
    pub idle: Duration,
    /// Reintentos (con reanudación) tras un fallo de red.
    pub retries: u32,
    /// Espera base entre reintentos (se multiplica por el nº de intento).
    pub backoff: Duration,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { idle: Duration::from_secs(60), retries: 3, backoff: Duration::from_secs(2) }
    }
}

/// Cliente HTTP para descargas grandes: sin timeout total (un modelo de 1,6 GB en una conexión
/// lenta puede tardar mucho); solo conexión acotada. La inactividad se vigila al leer el cuerpo.
pub fn build_download_client() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .user_agent("Titofy/3.0 (https://github.com/SA-1078/titofy)")
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// Errores de un intento: `Retry` se reintenta reanudando; `Fatal` aborta.
enum Attempt {
    Retry(anyhow::Error),
    Fatal(anyhow::Error),
}

/// Descarga el modelo GGML FP16 desde Hugging Face con reanudación, escritura atómica
/// `.part` → `.bin`, SHA-256 del archivo completo y notificación continua de progreso.
pub async fn download_model<F>(client: &Client, id: &str, on_progress: F) -> Result<(PathBuf, String)>
where
    F: FnMut(DownloadProgress),
{
    let spec = model_spec(id);
    let dir = models_dir();
    fs::create_dir_all(&dir)
        .with_context(|| format!("No se pudo crear carpeta de modelos: {}", dir.display()))?;
    let url = format!("{HF_GGML_BASE_URL}/{}", spec.filename);
    download_spec(client, &url, &dir, spec, Tuning::default(), on_progress).await
}

pub(super) async fn download_spec<F>(
    client: &Client,
    url: &str,
    dir: &Path,
    spec: &ModelSpec,
    tuning: Tuning,
    mut on_progress: F,
) -> Result<(PathBuf, String)>
where
    F: FnMut(DownloadProgress),
{
    let final_path = dir.join(spec.filename);
    let part_name = format!("{}.part", spec.filename);
    let part_path = dir.join(&part_name);

    // Una sola descarga por archivo destino (proceso y entre procesos).
    let guard = DownloadGuard::acquire(&final_path)?;
    if is_final_valid(&final_path, spec) {
        let len = spec.size_bytes;
        on_progress(DownloadProgress { downloaded_bytes: len, total_bytes: len, percent: 100.0 });
        return Ok((final_path, String::new()));
    }
    cleanup_orphan_parts(dir, &part_name, ORPHAN_MAX_AGE);

    let mut last_err = anyhow!("La descarga no se pudo iniciar");
    for attempt in 0..=tuning.retries {
        if attempt > 0 {
            tokio::time::sleep(tuning.backoff * attempt).await;
        }
        match run_attempt(client, url, &part_path, spec, tuning, &guard, &mut on_progress).await {
            Ok(sha) => {
                fs::rename(&part_path, &final_path).with_context(|| {
                    format!("Error moviendo {} a {}", part_path.display(), final_path.display())
                })?;
                log::info!(
                    "Modelo {} descargado ({} MB, sha256: {})",
                    spec.filename,
                    spec.size_bytes / (1024 * 1024),
                    &sha[..16.min(sha.len())]
                );
                return Ok((final_path, sha));
            }
            Err(Attempt::Fatal(e)) => return Err(e),
            Err(Attempt::Retry(e)) => {
                log::warn!("Descarga de {} interrumpida (intento {}): {e:#}", spec.filename, attempt + 1);
                last_err = e;
            }
        }
    }
    Err(last_err.context(format!("Descarga de {} fallida tras varios intentos", spec.filename)))
}

fn is_final_valid(path: &Path, spec: &ModelSpec) -> bool {
    fs::metadata(path).map(|m| m.is_file() && m.len() == spec.size_bytes).unwrap_or(false)
}

/// SHA-256 de los primeros `len` bytes de un archivo (prefijo ya descargado).
fn hash_prefix(path: &Path, len: u64) -> std::io::Result<Sha256> {
    let mut hasher = Sha256::new();
    let mut file = fs::File::open(path)?.take(len);
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher)
}

async fn run_attempt<F>(
    client: &Client,
    url: &str,
    part_path: &Path,
    spec: &ModelSpec,
    tuning: Tuning,
    guard: &DownloadGuard,
    on_progress: &mut F,
) -> std::result::Result<String, Attempt>
where
    F: FnMut(DownloadProgress),
{
    let total = spec.size_bytes;
    let part_len = fs::metadata(part_path).ok().map(|m| m.len());
    let mut offset = match plan_resume(part_len, total) {
        ResumePlan::Fresh => 0,
        ResumePlan::Resume(n) => n,
        ResumePlan::Complete => total,
    };

    // El hash se calcula siempre sobre el archivo completo: se parte del prefijo en disco.
    let mut hasher = Sha256::new();
    if offset > 0 {
        let p = part_path.to_path_buf();
        let prefix = tokio::task::spawn_blocking(move || hash_prefix(&p, offset))
            .await
            .map_err(|e| Attempt::Fatal(anyhow!(e)))?
            .map_err(|e| Attempt::Fatal(anyhow!("No se pudo leer el .part: {e}")))?;
        hasher = prefix;
        on_progress(progress(offset, total));
    }

    let mut downloaded = offset;
    if offset < total {
        let mut req = client.get(url);
        if offset > 0 {
            req = req.header(RANGE, format!("bytes={offset}-"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| Attempt::Retry(anyhow!("Error conectando con Hugging Face: {e}")))?;
        let status = resp.status();
        let resumed = offset > 0 && status == StatusCode::PARTIAL_CONTENT;
        if offset > 0 && status == StatusCode::RANGE_NOT_SATISFIABLE {
            let _ = fs::remove_file(part_path);
            return Err(Attempt::Retry(anyhow!("Rango no satisfacible; se reinicia la descarga")));
        }
        if !status.is_success() {
            let e = anyhow!("Hugging Face respondió HTTP {status} para {}", spec.filename);
            return Err(if status.is_server_error() { Attempt::Retry(e) } else { Attempt::Fatal(e) });
        }
        if resumed {
            let ok = resp
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&format!("bytes {offset}-")));
            if !ok {
                let _ = fs::remove_file(part_path);
                return Err(Attempt::Retry(anyhow!("Content-Range inesperado; se reinicia la descarga")));
            }
        } else if offset > 0 {
            // El servidor ignoró `Range` y envía el archivo completo: se reinicia.
            offset = 0;
            downloaded = 0;
            hasher = Sha256::new();
        }

        let mut opts = tokio::fs::OpenOptions::new();
        opts.create(true);
        if offset > 0 {
            opts.append(true);
        } else {
            opts.write(true).truncate(true);
        }
        let mut file = opts
            .open(part_path)
            .await
            .map_err(|e| Attempt::Fatal(anyhow!("No se pudo abrir {}: {e}", part_path.display())))?;

        let mut stream = resp.bytes_stream();
        let mut last_touch = Instant::now();
        loop {
            let next = tokio::time::timeout(tuning.idle, stream.next())
                .await
                .map_err(|_| {
                    Attempt::Retry(anyhow!("Sin datos durante {} s", tuning.idle.as_secs()))
                })?;
            let Some(chunk) = next else { break };
            let chunk = chunk.map_err(|e| Attempt::Retry(anyhow!("Error de red durante la descarga: {e}")))?;
            file.write_all(&chunk)
                .await
                .map_err(|e| Attempt::Fatal(anyhow!("Error escribiendo modelo en disco: {e}")))?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;
            on_progress(progress(downloaded, total));
            if last_touch.elapsed() >= Duration::from_secs(10) {
                guard.touch();
                last_touch = Instant::now();
            }
        }
        file.flush().await.map_err(|e| Attempt::Fatal(anyhow!(e)))?;
        drop(file);
    }

    if downloaded < total {
        // Corte limpio del servidor antes de tiempo: se reanuda desde lo ya escrito.
        return Err(Attempt::Retry(anyhow!("Descarga incompleta: {downloaded} de {total} bytes")));
    }

    // Verificación ANTES de publicar el archivo: tamaño exacto y SHA-256 oficial.
    let sha256_hex = format!("{:x}", hasher.finalize());
    if let Err(e) = verify_model_digest(spec, downloaded, &sha256_hex) {
        let _ = fs::remove_file(part_path);
        return Err(Attempt::Fatal(e));
    }
    Ok(sha256_hex)
}

fn progress(downloaded: u64, total: u64) -> DownloadProgress {
    let percent = if total > 0 {
        ((downloaded as f64 / total as f64) * 100.0).min(100.0) as f32
    } else {
        0.0
    };
    DownloadProgress { downloaded_bytes: downloaded, total_bytes: total, percent }
}

#[cfg(test)]
mod tests;
