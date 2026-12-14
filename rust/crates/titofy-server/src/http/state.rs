// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Estado compartido del servidor y modelos de tareas/descargas.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use reqwest::Client;
use serde::Serialize;
use serde_json::Value;

use titofy_core::providers::build_http_client;
use titofy_core::whisper::models::build_download_client;
use titofy_core::whisper::WhisperManager;

#[derive(Debug, Clone, Serialize)]
pub struct ServerTask {
    pub task_id: String,
    pub task_type: String,
    pub status: String,
    pub progress: i32,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadState {
    pub status: String,
    pub progress: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
}

impl DownloadState {
    pub fn new(status: &str, progress: f32, error: Option<String>) -> Self {
        Self { status: status.to_string(), progress, downloaded_bytes: 0, total_bytes: 0, error }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub whisper: Arc<WhisperManager>,
    pub http: Client,
    pub dl_http: Client,
    pub cache_dirs: Vec<PathBuf>,
    pub tasks: Arc<Mutex<HashMap<String, ServerTask>>>,
    pub downloads: Arc<Mutex<HashMap<String, DownloadState>>>,
}

impl AppState {
    pub fn new(cache_dirs: Vec<PathBuf>) -> Self {
        Self {
            whisper: Arc::new(WhisperManager::new()),
            http: build_http_client(12),
            // Sin timeout total: la descarga vigila la inactividad y reanuda.
            dl_http: build_download_client(),
            cache_dirs,
            tasks: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub(super) fn update_task(&self, id: &str, f: impl FnOnce(&mut ServerTask)) {
        if let Ok(mut g) = self.tasks.lock() {
            if let Some(t) = g.get_mut(id) {
                f(t);
            }
        }
    }
}
