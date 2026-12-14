// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Runtime Tokio global, gestión de tareas en background y formato JSON compatible con Flutter.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use crate::cache_dirs::default_cache_dirs;
use titofy_core::models::LyricData;
use titofy_core::providers::build_http_client;
use titofy_core::whisper::models::build_download_client;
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

            EngineRuntime {
                rt,
                whisper: Arc::new(WhisperManager::new()),
                http: build_http_client(12),
                // Sin timeout total: la descarga vigila la inactividad y reanuda.
                download_http: build_download_client(),
                cache_dirs: RwLock::new(default_cache_dirs()),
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

    /// Bloquea la tabla de tareas tolerando un mutex envenenado: un panic previo
    /// no debe impedir que las demás tareas sigan actualizándose y consultándose.
    pub fn lock_tasks(&self) -> std::sync::MutexGuard<'_, HashMap<String, TaskRecord>> {
        self.tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Registra una tarea nueva purgando antes las terminadas mÃ¡s antiguas.
    pub fn insert_task(&self, rec: TaskRecord) {
        let mut tasks = self.lock_tasks();
        prune_finished(&mut tasks, MAX_FINISHED_ENTRIES, |t| {
            t.status == "queued" || t.status == "running"
        });
        tasks.insert(rec.task_id.clone(), rec);
    }

    pub fn update_task(&self, id: &str, f: impl FnOnce(&mut TaskRecord)) {
        if let Some(rec) = self.lock_tasks().get_mut(id) {
            f(rec);
        }
    }

    /// Marca una tarea como fallida con el mensaje indicado.
    pub fn fail_task(&self, id: &str, message: impl Into<String>) {
        let message = message.into();
        self.update_task(id, |t| {
            t.status = "error".to_string();
            t.error = Some(message);
        });
    }
}

/// MÃ¡ximo de entradas ya terminadas que se conservan en las tablas de tareas/descargas.
pub const MAX_FINISHED_ENTRIES: usize = 200;

/// Descarta las entradas terminadas mÃ¡s antiguas cuando superan `max_finished`.
/// Las entradas activas (`is_active`) nunca se descartan. La antigÃ¼edad se deduce
/// del nÃºmero secuencial al final de la clave (`tr-000012`); sin Ã©l, del orden alfabÃ©tico.
pub fn prune_finished<V>(
    map: &mut HashMap<String, V>,
    max_finished: usize,
    is_active: impl Fn(&V) -> bool,
) {
    let mut finished: Vec<(u64, String)> = map
        .iter()
        .filter(|(_, v)| !is_active(v))
        .map(|(k, _)| {
            let seq = k.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            (seq, k.clone())
        })
        .collect();
    if finished.len() <= max_finished {
        return;
    }
    finished.sort();
    let excess = finished.len() - max_finished;
    for (_, key) in finished.into_iter().take(excess) {
        map.remove(&key);
    }
}

/// Serializa `LyricData` al contrato JSON que consumen `LyricsService` y `StudioPage`
/// (misma función que usa el servidor HTTP, para que ambos entreguen lo mismo).
pub fn lyric_data_to_flutter_json(data: &LyricData) -> Value {
    titofy_core::lyric_json::lyric_data_to_json(data)
}
