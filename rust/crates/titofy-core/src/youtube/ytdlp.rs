// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Ejecutor común de `yt-dlp` para extractor, descargador y búsqueda.
//!
//! - `kill_on_drop`: si la tarea se cancela o vence el timeout, el proceso muere.
//! - Timeout total configurable por llamada.
//! - Windows: `CREATE_NO_WINDOW` para que no aparezca una consola por llamada.
//! - Salida en UTF-8 forzado (`--encoding utf-8`, `PYTHONIOENCODING`, `PYTHONUTF8`).
//! - TLS intermedio: primero con verificación de certificados; solo si falla por un
//!   error de certificado/TLS se reintenta UNA vez con `--no-check-certificates`.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use tokio::process::Command;

use crate::youtube::resolve_yt_dlp_binary;

/// Timeout para metadatos, búsqueda y resolución de URL de streaming.
pub const QUICK_TIMEOUT: Duration = Duration::from_secs(30);
/// Timeout para descargas de audio.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `true` si el stderr de `yt-dlp` indica un fallo de certificado/TLS (insensible a mayúsculas).
pub fn is_tls_error(stderr: &str) -> bool {
    let s = stderr.to_lowercase();
    [
        "certificate_verify_failed",
        "certificate verify failed",
        "ssl:",
        "ssl error",
        "sslerror",
        "unable to get local issuer certificate",
        "self signed certificate",
        "self-signed certificate",
        "tls handshake",
        "tlsv1 alert",
        "certificate has expired",
    ]
    .iter()
    .any(|needle| s.contains(needle))
}

/// Construye la lista final de argumentos: opciones comunes (UTF-8, y opcionalmente
/// `--no-check-certificates`) seguidas de los argumentos propios de la llamada.
pub fn build_args(args: &[OsString], insecure: bool) -> Vec<OsString> {
    let mut full: Vec<OsString> = vec!["--encoding".into(), "utf-8".into()];
    if insecure {
        full.push("--no-check-certificates".into());
    }
    full.extend(args.iter().cloned());
    full
}

fn base_command(bin: &Path, args: Vec<OsString>) -> Command {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Ejecuta una vez `yt-dlp` con timeout total.
async fn run_once(bin: &Path, args: Vec<OsString>, timeout: Duration) -> Result<Output> {
    let mut cmd = base_command(bin, args);
    match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(res) => res.context("No se pudo ejecutar yt-dlp"),
        Err(_) => bail!("yt-dlp superó el tiempo máximo de {} s", timeout.as_secs()),
    }
}

/// Stderr decodificado (UTF-8 con pérdida) y recortado.
pub fn stderr_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}

/// Stdout decodificado (UTF-8 con pérdida).
pub fn stdout_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Ejecuta `yt-dlp` con verificación TLS; ante un error de certificado reintenta
/// una única vez con `--no-check-certificates`. Devuelve la salida (exitosa o no).
pub async fn run_yt_dlp(args: &[OsString], timeout: Duration) -> Result<Output> {
    let bin = resolve_yt_dlp_binary()
        .context("No se encontró el binario standalone 'yt-dlp' en bin/ ni en PATH")?;
    let out = run_once(&bin, build_args(args, false), timeout).await?;
    if out.status.success() || !is_tls_error(&stderr_text(&out)) {
        return Ok(out);
    }
    log::warn!(
        "yt-dlp falló por un error de certificado/TLS; se reintenta UNA vez con \
         --no-check-certificates (modo inseguro, típico de proxies corporativos): {}",
        stderr_text(&out)
    );
    run_once(&bin, build_args(args, true), timeout).await
}

/// Atajo para construir `Vec<OsString>` desde literales y rutas.
pub fn os_args<I, S>(items: I) -> Vec<OsString>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    items.into_iter().map(Into::into).collect()
}

#[cfg(test)]
mod tests;
