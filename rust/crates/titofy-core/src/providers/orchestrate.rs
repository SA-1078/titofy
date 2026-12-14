// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Utilidades de concurrencia para los proveedores: timeout por intento con reintento
//! acotado y selección "por prioridad" sin esperar al proveedor más lento.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};

/// Futuro boxeado de un proveedor.
pub type ProviderFuture<'a, T> = Pin<Box<dyn Future<Output = Option<T>> + Send + 'a>>;

/// Timeout por intento de cada proveedor.
pub const PROVIDER_TIMEOUT: Duration = Duration::from_secs(10);
/// Intentos totales (1 + 1 reintento) ante timeout.
pub const PROVIDER_ATTEMPTS: usize = 2;
/// Límite global de una fase (síncrona o de texto plano), pase lo que pase.
pub const STAGE_TIMEOUT: Duration = Duration::from_secs(25);

/// Ejecuta `make()` con un timeout por intento. Solo se reintenta si venció el timeout
/// (un `None` explícito del proveedor significa "sin resultado" y no se repite).
pub async fn retry_on_timeout<T, F, Fut>(
    name: &str,
    attempts: usize,
    per_attempt: Duration,
    make: F,
) -> Option<T>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    for attempt in 1..=attempts.max(1) {
        match tokio::time::timeout(per_attempt, make()).await {
            Ok(res) => return res,
            Err(_) => log::warn!(
                "Proveedor {name}: timeout de {} s (intento {attempt}/{attempts})",
                per_attempt.as_secs()
            ),
        }
    }
    None
}

/// Devuelve el resultado "mejor" según el orden de `futs` (índice menor = más prioridad)
/// en cuanto se puede decidir, sin esperar a proveedores de menor prioridad.
///
/// Se devuelve el primer resultado `Some` que cumple `good` cuando todos los de mayor
/// prioridad ya terminaron. Si al final ninguno cumple `good`, se devuelve el primer `Some`.
pub async fn first_by_priority<T>(
    futs: Vec<ProviderFuture<'_, T>>,
    good: impl Fn(&T) -> bool,
) -> Option<T> {
    let n = futs.len();
    let mut pending: FuturesUnordered<_> = futs
        .into_iter()
        .enumerate()
        .map(|(i, f)| async move { (i, f.await) })
        .collect();
    let mut results: Vec<Option<Option<T>>> = (0..n).map(|_| None).collect();

    while let Some((i, res)) = pending.next().await {
        results[i] = Some(res);
        for k in 0..n {
            match &results[k] {
                None => break, // un proveedor de mayor prioridad sigue pendiente
                Some(Some(v)) if good(v) => return results[k].take().flatten(),
                Some(_) => {}
            }
        }
    }
    results.into_iter().flatten().flatten().next()
}

#[cfg(test)]
mod tests;
