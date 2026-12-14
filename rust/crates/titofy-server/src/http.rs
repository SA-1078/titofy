// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Servidor HTTP Axum compatible con el antiguo `backend/api_server.py` en `127.0.0.1:8642`.
mod defaults;
mod lyrics;
mod prune;
mod router;
mod state;
mod system;
mod tasks;
mod youtube;

pub use router::run_server;

#[cfg(test)]
mod tests;
