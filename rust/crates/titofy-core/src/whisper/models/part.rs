// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Soporte de descargas de modelos: bloqueo por archivo destino, decisión de reanudación
//! y limpieza de `.part` huérfanos.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use anyhow::{bail, Result};

/// Un bloqueo `.lock` sin actividad durante este tiempo se considera abandonado.
const LOCK_STALE: Duration = Duration::from_secs(120);

/// Antigüedad a partir de la cual un `.part` ajeno a la descarga actual se borra.
pub(super) const ORPHAN_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

fn active() -> &'static Mutex<HashSet<PathBuf>> {
    static ACTIVE: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Exclusión de una descarga: evita dos descargas simultáneas hacia el mismo archivo,
/// tanto dentro del proceso (conjunto global) como entre procesos (archivo `.lock`).
pub(super) struct DownloadGuard {
    key: PathBuf,
    lock_path: PathBuf,
    /// Solo se borra el `.lock` si lo creó esta descarga (nunca el de otro proceso).
    owns_lock: bool,
}

impl DownloadGuard {
    pub(super) fn acquire(final_path: &Path) -> Result<Self> {
        let key = final_path.to_path_buf();
        {
            let mut set = active().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !set.insert(key.clone()) {
                bail!("Ya hay una descarga en curso de {}", final_path.display());
            }
        }
        let mut lock_name = final_path.as_os_str().to_owned();
        lock_name.push(".lock");
        let mut guard = Self { key, lock_path: PathBuf::from(lock_name), owns_lock: false };
        // Si falla, `guard` se destruye y libera la entrada del conjunto global.
        guard.create_lock_file()?;
        Ok(guard)
    }

    fn create_lock_file(&mut self) -> Result<()> {
        for _ in 0..2 {
            match fs::OpenOptions::new().write(true).create_new(true).open(&self.lock_path) {
                Ok(_) => {
                    self.owns_lock = true;
                    self.touch();
                    return Ok(());
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if lock_is_stale(&self.lock_path) {
                        let _ = fs::remove_file(&self.lock_path);
                        continue;
                    }
                    bail!("Otro proceso ya está descargando {}", self.key.display());
                }
                Err(e) => bail!("No se pudo crear el bloqueo de descarga: {e}"),
            }
        }
        bail!("No se pudo adquirir el bloqueo de descarga de {}", self.key.display())
    }

    /// Refresca el bloqueo para que otros procesos lo vean activo.
    pub(super) fn touch(&self) {
        let _ = fs::write(&self.lock_path, std::process::id().to_string());
    }
}

impl Drop for DownloadGuard {
    fn drop(&mut self) {
        if self.owns_lock {
            let _ = fs::remove_file(&self.lock_path);
        }
        if let Ok(mut set) = active().lock() {
            set.remove(&self.key);
        }
    }
}

fn lock_is_stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_none_or(|age| age > LOCK_STALE)
}

/// Qué hacer con un `.part` existente antes de pedir el archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ResumePlan {
    /// Empezar de cero (sin `.part`, vacío o más grande de lo esperado).
    Fresh,
    /// Continuar desde este desplazamiento con cabecera `Range`.
    Resume(u64),
    /// El `.part` ya tiene el tamaño completo: solo falta verificarlo.
    Complete,
}

pub(super) fn plan_resume(part_len: Option<u64>, expected: u64) -> ResumePlan {
    match part_len {
        None | Some(0) => ResumePlan::Fresh,
        Some(n) if n > expected => ResumePlan::Fresh,
        Some(n) if n == expected => ResumePlan::Complete,
        Some(n) => ResumePlan::Resume(n),
    }
}

/// Borra los `.part` de `dir` más antiguos que `max_age`, salvo `keep`.
/// Devuelve cuántos eliminó.
pub(super) fn cleanup_orphan_parts(dir: &Path, keep: &str, max_age: Duration) -> usize {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".part") || name == keep {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age > max_age);
        if old && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests;
