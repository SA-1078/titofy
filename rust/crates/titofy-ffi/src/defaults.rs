// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Valores por defecto de los cuerpos de petición JSON (`serde(default = ...)`).

pub(crate) fn default_auto() -> String {
    "auto".to_string()
}
pub(crate) fn default_small() -> String {
    "small".to_string()
}

pub(crate) fn default_es() -> String {
    "es".to_string()
}

pub(crate) fn default_base() -> String {
    "base".to_string()
}

pub(crate) fn default_threshold() -> i32 {
    85
}
