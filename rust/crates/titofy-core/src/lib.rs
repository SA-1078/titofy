// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

//! Núcleo nativo de Titofy (v3.0).
//!
//! Provee motor Whisper (`whisper-rs` con Vulkan/Metal/CPU), decodificación de audio,
//! metadatos (`lofty`), resolución híbrida de letras, proveedores online y post-procesado.

pub mod audio;
pub mod fuzzy;
pub mod metadata;
pub mod models;
pub mod normalizer;
pub mod postprocess;
pub mod providers;
pub mod resolver;
pub mod whisper;
pub mod youtube;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Información básica de una GPU detectada por el backend activo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDeviceInfo {
    pub id: i32,
    pub name: String,
    pub vram_free_bytes: usize,
    pub vram_total_bytes: usize,
}

/// Nombre legible del backend de aceleración compilado en este binario.
pub fn active_gpu_backend() -> &'static str {
    if cfg!(feature = "vulkan") {
        "vulkan"
    } else if cfg!(feature = "metal") {
        "metal"
    } else {
        "cpu"
    }
}

/// Enumera los dispositivos GPU disponibles para Whisper en tiempo de ejecución.
pub fn list_gpu_devices() -> Vec<GpuDeviceInfo> {
    #[cfg(feature = "vulkan")]
    {
        whisper_rs::vulkan::list_devices()
            .into_iter()
            .map(|d| GpuDeviceInfo {
                id: d.id,
                name: d.name,
                vram_free_bytes: d.vram.free,
                vram_total_bytes: d.vram.total,
            })
            .collect()
    }
    #[cfg(not(feature = "vulkan"))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_non_empty() {
        assert!(!VERSION.is_empty());
        assert!(["vulkan", "metal", "cpu"].contains(&active_gpu_backend()));
    }

    #[test]
    fn gpu_enumeration_does_not_panic() {
        let devices = list_gpu_devices();
        for dev in devices {
            assert!(!dev.name.trim().is_empty());
            assert!(dev.vram_total_bytes >= dev.vram_free_bytes);
        }
    }
}
