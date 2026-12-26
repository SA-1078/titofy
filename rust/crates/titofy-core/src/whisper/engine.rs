// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Motor de inferencia Whisper local (`whisper-rs` / `whisper.cpp`) con aceleración
//! Vulkan/Metal y fallback automático seguro a CPU.
mod config;
mod inference;
mod loader;
mod loops;
mod transcribe;
mod words;

pub use config::{TranscriptionConfig, TranscriptionResult};
pub use loader::WhisperManager;
