// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Construcción del router Axum y arranque del servidor.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;

use super::lyrics::{postprocess_lrc, resolve_lyrics};
use super::state::AppState;
use super::system::{health, model_status, models, preload_model, shutdown};
use super::tasks::{list_tasks, start_align, start_transcribe, task_status};
use super::youtube::{youtube_download, youtube_playlist, youtube_search, youtube_stream};
use crate::auth::{publish_token, require_token, Auth, TOKEN_ENV};
use titofy_core::{active_gpu_backend, VERSION};

pub fn build_router(state: AppState, auth: Arc<Auth>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/models", get(models))
        .route("/models/preload", post(preload_model))
        .route("/models/status/{model}", get(model_status))
        .route("/lyrics/resolve", post(resolve_lyrics))
        .route("/transcribe", post(start_transcribe))
        .route("/align", post(start_align))
        .route("/status/{task_id}", get(task_status))
        .route("/tasks", get(list_tasks))
        .route("/postprocess", post(postprocess_lrc))
        .route("/youtube/playlist", post(youtube_playlist))
        .route("/youtube/search", post(youtube_search))
        .route("/youtube/stream", post(youtube_stream))
        .route("/youtube/download", post(youtube_download))
        .route("/shutdown", post(shutdown))
        .layer(middleware::from_fn_with_state(auth, require_token))
        .with_state(state)
}

/// Construye `host:puerto`; una IPv6 literal (`::1`) lleva corchetes (`[::1]:puerto`).
pub(crate) fn bind_addr(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

pub async fn run_server(host: &str, port: u16, cache_dirs: Vec<PathBuf>) -> Result<()> {
    let state = AppState::new(cache_dirs);
    let auth = Arc::new(Auth::new(host));
    if !Auth::token_from_env() {
        // Token generado: se publica para los clientes locales del mismo usuario.
        match publish_token(auth.token()) {
            Ok(path) => println!("Token de acceso guardado en {}", path.display()),
            Err(e) => eprintln!(
                "Aviso: no se pudo guardar el token ({e}). Defina {TOKEN_ENV} para los clientes."
            ),
        }
    }
    if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
        eprintln!("Aviso: el servidor escucha en {host}; todas las peticiones exigen el token.");
    }
    let app = build_router(state, auth);
    let addr = bind_addr(host, port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("Titofy Rust Server v{VERSION} ({}) escuchando en http://{addr}", active_gpu_backend());
    axum::serve(listener, app).await?;
    Ok(())
}
