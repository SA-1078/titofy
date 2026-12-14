// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Purga de tareas y descargas terminadas para que las tablas del servidor no crezcan sin límite.

use std::collections::HashMap;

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
