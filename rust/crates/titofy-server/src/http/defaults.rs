// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Valores por defecto de los cuerpos de petición (`serde(default = ...)`).

pub(super) fn default_auto() -> String { "auto".into() }
pub(super) fn default_small() -> String { "small".into() }
pub(super) fn default_base() -> String { "base".into() }
pub(super) fn default_es() -> String { "es".into() }
pub(super) fn default_thresh() -> i32 { 85 }
