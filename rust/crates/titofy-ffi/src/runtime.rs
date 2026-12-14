// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Runtime Tokio global, gestión de tareas en background y formato JSON compatible con Flutter.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use reqwest::Client;
use serde::Serialize;
use serde_json::{json, Value};
use titofy_core::models::LyricData;
use titofy_core::providers::build_http_client;
use titofy_core::whisper::WhisperManager;

static TASK_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
pub struct TaskRecord {
    pub task_id: String,
    pub task_type: String,
    pub status: String,
    pub progress: i32,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelDownloadState {
    pub status: String,
    pub progress: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
}

pub struct EngineRuntime {
    pub rt: tokio::runtime::Runtime,
    pub whisper: Arc<WhisperManager>,
    pub http: Client,
    pub download_http: Client,
    pub cache_dirs: RwLock<Vec<PathBuf>>,
    pub tasks: Mutex<HashMap<String, TaskRecord>>,
    pub model_downloads: Mutex<HashMap<String, ModelDownloadState>>,
}

impl EngineRuntime {
    pub fn global() -> &'static EngineRuntime {
        static INSTANCE: OnceLock<EngineRuntime> = OnceLock::new();
        INSTANCE.get_or_init(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("No se pudo iniciar el runtime Tokio de titofy-ffi");

            let mut default_cache = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    default_cache.push(dir.join("lrc"));
                }
            }

            EngineRuntime {
                rt,
                whisper: Arc::new(WhisperManager::new()),
                http: build_http_client(12),
                download_http: build_http_client(900),
                cache_dirs: RwLock::new(default_cache),
                tasks: Mutex::new(HashMap::new()),
                model_downloads: Mutex::new(HashMap::new()),
            }
        })
    }

    pub fn next_task_id(&self, prefix: &str) -> String {
        let n = TASK_COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("{prefix}-{n:06}")
    }

    pub fn get_cache_dirs(&self) -> Vec<PathBuf> {
        self.cache_dirs
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn set_cache_dirs(&self, dirs: Vec<PathBuf>) {
        if let Ok(mut guard) = self.cache_dirs.write() {
            *guard = dirs;
        }
    }

    pub fn update_task(&self, id: &str, f: impl FnOnce(&mut TaskRecord)) {
        if let Ok(mut guard) = self.tasks.lock() {
            if let Some(rec) = guard.get_mut(id) {
                f(rec);
            }
        }
    }
}

/// Serializa `LyricData` al contrato JSON exacto que consumen `LyricsService` y `StudioPage`.
pub fn lyric_data_to_flutter_json(data: &LyricData) -> Value {
    let lines: Vec<Value> = data
        .lines
        .iter()
        .map(|line| {
            let sec = line.start.map(|s| (s * 1000.0).round() / 1000.0);
            let end_sec = line.end.map(|e| (e * 1000.0).round() / 1000.0);
            let words: Vec<Value> = line
                .words
                .iter()
                .map(|w| {
                    json!({
                        "text": w.text,
                        "start": (w.start * 1000.0).round() / 1000.0,
                        "end": (w.end * 1000.0).round() / 1000.0,
                    })
                })
                .collect();
            json!({
                "text": line.text,
                "start": sec,
                "time": sec.unwrap_or(0.0),
                "end": end_sec,
                "words": words,
            })
        })
        .collect();

    json!({
        "title": data.title,
        "artist": data.artist,
        "duration": data.duration,
        "language": data.language,
        "source": data.source.as_str(),
        "lines": lines,
        "plain_lyrics": data.plain_lyrics.clone().unwrap_or_else(|| data.get_plain_text()),
        "album": data.album,
        "provider": data.provider,
        "metadata": data.metadata,
        "is_synced": data.is_synced(),
        "raw_lrc": data.to_lrc(),
    })
}
