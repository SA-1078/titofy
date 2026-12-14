// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Puente nativo C ABI (`dart:ffi`) entre Flutter Desktop y `titofy-core`.
//!
//! Todas las funciones devuelven una cadena UTF-8 JSON terminada en NUL con formato:
//! `{"ok": true, "data": ...}` o `{"ok": false, "error": "..."}`
//! que debe liberarse en Dart mediante `titofy_free_string`.
pub mod align;
mod cache_dirs;
pub mod common;
pub mod defaults;
pub mod lyrics;
pub mod media;
pub mod models;
mod runtime;
pub mod system;
pub mod transcribe;
pub mod youtube;

pub use align::*;
pub use lyrics::*;
pub use media::*;
pub use models::*;
pub use system::*;
pub use transcribe::*;
pub use youtube::*;

#[cfg(test)]
mod tests;
