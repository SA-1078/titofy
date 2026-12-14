// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Función FFI de transcripción Whisper en background.

use std::ffi::c_char;
use std::sync::Arc;

use anyhow::Context;
use serde::Deserialize;
use serde_json::json;

use crate::common::{ensure_audio_exists, ffi_wrap, read_c_str, resolve_lrc_output_path};
use crate::defaults::{default_es, default_small};
use crate::runtime::{EngineRuntime, TaskRecord};
use titofy_core::whisper::TranscriptionConfig;
use titofy_core::youtube::download_youtube_audio_track;

#[derive(Deserialize)]
struct FfiTranscribeReq {
    audio_path: String,
    #[serde(default = "default_small")]
    model: String,
    #[serde(default = "default_es")]
    language: String,
    output_path: Option<String>,
    #[serde(default)]
    word_mode: bool,
}

/// Lanza una transcripción Whisper en background y devuelve `task_id`.
#[no_mangle]
pub extern "C" fn titofy_start_transcribe(req_json: *const c_char) -> *mut c_char {
    ffi_wrap(|| {
        let raw = read_c_str(req_json)?;
        let req: FfiTranscribeReq =
            serde_json::from_str(&raw).context("JSON inválido en titofy_start_transcribe")?;

        ensure_audio_exists(&req.audio_path)?;

        let rt = EngineRuntime::global();
        let task_id = rt.next_task_id("tr");
        let rec = TaskRecord {
            task_id: task_id.clone(),
            task_type: "transcribe".to_string(),
            status: "queued".to_string(),
            progress: 0,
            result: None,
            error: None,
        };
        rt.insert_task(rec);

        let tid = task_id.clone();
        rt.rt.spawn(async move {
            // El cuerpo corre en una tarea interna cuyo `JoinError` se observa: si
            // hace panic, la tarea pasa a "error" en vez de quedar en "running".
            let body_tid = tid.clone();
            let handle = tokio::spawn(async move {
            let tid = body_tid;
            let rt = EngineRuntime::global();
            rt.update_task(&tid, |t| {
                t.status = "running".to_string();
                t.progress = 5;
            });

            let mut audio_path = req.audio_path.clone();
            if audio_path.starts_with("youtube:") {
                match download_youtube_audio_track(&audio_path, None, None, None).await {
                    Ok(dl) => audio_path = dl.file_path,
                    Err(e) => {
                        rt.fail_task(
                            &tid,
                            format!("No se pudo descargar el audio de YouTube: {e}"),
                        );
                        return;
                    }
                }
            }

            let out_path = resolve_lrc_output_path(&audio_path, req.output_path.as_deref(), &rt.get_cache_dirs());
            let whisper = Arc::clone(&rt.whisper);
            let tid_prog = tid.clone();
            let model = req.model.clone();
            let lang = req.language.clone();
            let word_mode = req.word_mode;
            let out_clone = out_path.clone();

            let res = tokio::task::spawn_blocking(move || {
                let cfg = TranscriptionConfig {
                    word_mode,
                    ..Default::default()
                };
                whisper.transcribe_audio(
                    std::path::Path::new(&audio_path),
                    Some(&out_clone),
                    &model,
                    &lang,
                    &cfg,
                    move |pct| {
                        let mapped = (10 + (pct.clamp(0, 100) * 88) / 100).min(98);
                        EngineRuntime::global().update_task(&tid_prog, |t| t.progress = mapped);
                    },
                )
            })
            .await;

            match res {
                Ok(Ok(_)) => rt.update_task(&tid, |t| {
                    t.status = "done".to_string();
                    t.progress = 100;
                    t.result = Some(json!({ "output_path": out_path.to_string_lossy() }));
                }),
                Ok(Err(e)) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
                Err(e) => rt.update_task(&tid, |t| {
                    t.status = "error".to_string();
                    t.error = Some(e.to_string());
                }),
            }
            });

            if let Err(e) = handle.await {
                EngineRuntime::global()
                    .fail_task(&tid, format!("La tarea terminó de forma inesperada: {e}"));
            }
        });

        Ok(json!({ "task_id": task_id, "status": "queued" }))
    })
}
