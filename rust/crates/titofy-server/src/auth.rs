// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Autenticación del servidor HTTP local.
//!
//! Sin ella, cualquier página web abierta en el navegador del usuario podía
//! llamar a `http://127.0.0.1:8642` (p. ej. `POST /shutdown`, que es una petición
//! "simple" sin preflight CORS) y, con `--host 0.0.0.0`, cualquier equipo de la
//! red. Ahora toda petición debe llevar la cabecera `X-Titofy-Token`:
//!
//! * El token sale de `TITOFY_SERVER_TOKEN` o, si no existe, se genera al azar
//!   y se guarda en `~/.titofy/server.token` para que los clientes locales del
//!   mismo usuario (CLI, app de escritorio) lo lean.
//! * Una web externa no puede leer ese archivo ni enviar cabeceras
//!   personalizadas sin pasar un preflight (el servidor no habilita CORS).
//! * Se valida además `Host` en servidores locales (anti DNS rebinding).

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

pub const TOKEN_HEADER: &str = "x-titofy-token";
pub const TOKEN_ENV: &str = "TITOFY_SERVER_TOKEN";

#[derive(Debug)]
pub struct Auth {
    token: String,
    loopback_only: bool,
}

impl Auth {
    /// Crea la configuración de acceso para el `host` en el que escucha el servidor.
    pub fn new(host: &str) -> Self {
        let token = std::env::var(TOKEN_ENV)
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(generate_token);
        Self {
            token,
            loopback_only: is_loopback_host(host),
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// `true` si el token vino de `TITOFY_SERVER_TOKEN` (no hace falta publicarlo en disco).
    pub fn token_from_env() -> bool {
        std::env::var(TOKEN_ENV).map(|t| !t.trim().is_empty()).unwrap_or(false)
    }

    fn host_header_allowed(&self, host_header: &str) -> bool {
        if !self.loopback_only {
            return true;
        }
        let name = host_without_port(host_header);
        matches!(name.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "[::1]" | "::1")
    }
}

/// Ruta del archivo donde se publica el token para clientes locales.
pub fn token_file_path() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join(".titofy").join("server.token"))
}

/// Guarda el token generado en `~/.titofy/server.token` (carpeta del usuario).
pub fn publish_token(token: &str) -> std::io::Result<PathBuf> {
    let path = token_file_path()
        .ok_or_else(|| std::io::Error::other("No se encontró la carpeta del usuario"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, token)?;
    Ok(path)
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host.trim().to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]")
}

fn host_without_port(host_header: &str) -> &str {
    let h = host_header.trim();
    if let Some(rest) = h.strip_prefix('[') {
        // IPv6 literal: "[::1]:8642"
        return match rest.find(']') {
            Some(end) => &h[..end + 2],
            None => h,
        };
    }
    h.rsplit_once(':').map(|(name, _)| name).unwrap_or(h)
}

/// Token aleatorio de 128 bits en hexadecimal (semilla del SO vía `RandomState`).
fn generate_token() -> String {
    let mut out = String::with_capacity(32);
    for i in 0..2u64 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(i);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

/// Comparación en tiempo constante (evita filtrar el token por tiempos de respuesta).
fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Middleware: exige `Host` local válido y la cabecera `X-Titofy-Token`.
pub async fn require_token(State(auth): State<Arc<Auth>>, req: Request, next: Next) -> Response {
    if let Some(host) = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()) {
        if !auth.host_header_allowed(host) {
            return (StatusCode::FORBIDDEN, Json(json!({ "error": "Host no permitido" }))).into_response();
        }
    }

    let authorized = req
        .headers()
        .get(TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|t| constant_time_eq(t, auth.token()))
        .unwrap_or(false);

    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Falta o es inválido el token (cabecera X-Titofy-Token)" })),
        )
            .into_response();
    }

    next.run(req).await
}

#[cfg(test)]
mod tests;
