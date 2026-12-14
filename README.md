# 🎵 Titofy v3.0 — Suite Nativa de Letras Sincronizadas, Reproductor e IA Local (Flutter + Rust)

**Titofy** es una suite de escritorio y terminal para obtener, calibrar, transcribir y reproducir letras sincronizadas (`.lrc`) junto a archivos locales de audio y pistas de YouTube/YouTube Music, con visualizadores espectrales reactivos en tiempo real y aceleración GPU local **sin Python, sin CUDA Toolkit y sin servidores locales en Desktop**.

### 🧩 Arquitectura v3.0 (0 % Python)
- **App Desktop (Flutter — Linux, Windows y macOS):** Interfaz gráfica nativa con modo karaoke, visualizadores GPU (Espectro Neón unificado, Modo Ritmo con detección acústica real), IA Studio offline, biblioteca SQLite, playlists de YouTube y 8 temas de acento neón.
- **Motor Nativo Rust (`rust/crates/titofy-core` + `titofy-ffi`):**
  - Enlazado directamente en memoria vía `dart:ffi` (`libtitofy_ffi.so`, `titofy_ffi.dll`, `libtitofy_ffi.dylib`) — sin puertos TCP, sin procesos zombis y arranque instantáneo.
  - **IA Local con `whisper-rs` (`whisper.cpp`):** Modelos oficiales **GGML FP16 completos** (`ggml-base.bin`, `ggml-small.bin`, `ggml-large-v3-turbo.bin`) con aceleración **Vulkan** (NVIDIA RTX con `KHR_coopmat`, AMD e Intel en Windows/Linux) y **Metal** (Apple Silicon en macOS), con fallback automático a CPU.
  - **Audio y Metadatos 100 % Rust:** Decodificación nativa (`symphonia` + `rubato`), análisis acústico de beats en memoria para el Modo Ritmo (sin `ffmpeg`) y lectura de etiquetas ID3/Vorbis/MP4/FLAC + portadas con `lofty` (sin `ffprobe` ni `metadata_god`).
  - **YouTube sin Python:** Extracción de playlists, streaming CDN y descargas invocando el binario standalone oficial de `yt-dlp` + fallback `oEmbed` en `reqwest`.
- **Puente CLI (`rust/crates/titofy-server`) + CLI (`cli/`):** Servidor HTTP ligero en Axum y subcomandos nativos (`transcribe`, `align`) sobre el mismo `titofy-core` para mantener la CLI operativa sin Python.

---

## ✨ Novedades en v3.0 (Migración Completa del Backend a Rust)

- 🦀 **Eliminación total de Python, PyTorch, CUDA DLLs y PyInstaller:**
  - El instalador deja de requerir entornos `.venv`, `nvidia-cublas-cu12`, `nvidia-cudnn-cu12`, parches `_MEI` o procesos `api_server.exe` en el puerto `8642`.
  - Arranque instantáneo de la app Desktop y validación SHA-256 atómica (`.part → .bin`) en la descarga de modelos GGML FP16.
- 🚀 **Aceleración GPU Universal (Vulkan + Metal) en FP16 Completo:**
  - En pruebas reales sobre **NVIDIA RTX 5070 Laptop GPU (Vulkan `KHR_coopmat` + `fp16`)**, una pista MP3 completa de 4 min 03 s se decodifica, remuestrea, transcribe y formatea a `.lrc` en **6.72 s (~36x tiempo real)** usando ~313 MB de VRAM.
  - **Nuevo soporte oficial para macOS** (`desktop/macos/` + `.github/workflows/build_macos.yml` con aceleración Apple Metal).
- 🎧 **Audio y Metadatos Nativos en Memoria:**
  - `symphonia + rubato::FftFixedIn` (con compensación de latencia `output_delay()`) decodifica MP3, FLAC, M4A/AAC, OGG/Vorbis, WAV y MKV sin lanzar `ffmpeg`.
  - `lofty` reemplaza tanto `ffprobe` como `metadata_god` (y elimina `flutter_rust_bridge` de `pubspec.yaml`).
- 🎯 **Resolución Híbrida de 3 Niveles + Forced Alignment en Rust:**
  - Paso 0 (`lofty` tags + normalización) → Nivel 1 (`LRCLIB` + `NetEase` concurrentes con `tokio::join!`) → Nivel 2 (`Genius` + `Lyrist` + `Lyrics.ovh` + Forced Alignment acústico con umbral de intro ≥ 3.0 s y marcador `[00:00.00](intro)`) → Nivel 3 (Whisper local offline).

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                            ARQUITECTURA TITOFY v3.0 (0 % PYTHON)                       │
│                                                                                        │
│   Flutter Desktop (Linux / Windows / macOS)          Titofy CLI (Terminal)             │
│                     │                                          │                       │
│          dart:ffi en memoria                     titofy-server (Axum / CLI)            │
│                     ▼                                          ▼                       │
│   ┌──────────────────────────────────────────────────────────────────────────────┐     │
│   │                       rust/crates/titofy-core (Rust)                         │     │
│   │  • whisper-rs (GGML FP16: Vulkan / Metal / CPU) + Forced Alignment           │     │
│   │  • symphonia + rubato (PCM 16 kHz Whisper & perfil acústico de beats 2 kHz)  │     │
│   │  • lofty (ID3 / Vorbis / MP4 / FLAC + carátulas embebidas)                   │     │
│   │  • reqwest + tokio (LRCLIB, NetEase, Genius, Lyrist, Lyrics.ovh)             │     │
│   │  • postprocess (anti-alucinaciones, rapidfuzz, clasificador de secciones)    │     │
│   │  • youtube (binario standalone yt-dlp + fallback oEmbed)                     │     │
│   └──────────────────────────────────────────────────────────────────────────────┘     │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 🚦 Estado de los Módulos

| Módulo | Estado | Descripción |
| :--- | :---: | :--- |
| **Titofy Core (`rust/crates/titofy-core`)** | 🟢 Estable (v3.0) | Motor Whisper FP16 Vulkan/Metal, audio `symphonia`, metadatos `lofty`, letras híbridas, beats y YouTube. |
| **Titofy Desktop (`desktop/` + `titofy-ffi`)** | 🟢 Estable (v3.0) | App Flutter nativa para **Linux, Windows y macOS** conectada en memoria vía `dart:ffi`. |
| **Titofy Server (`rust/crates/titofy-server`)** | 🟢 Estable (v3.0) | Binario HTTP Axum y subcomandos CLI (`transcribe`, `align`) que alimentan `cli/` sin Python. |
| **Titofy CLI (`cli/`)** | 🟢 Operativa (v3.0) | Interfaz de terminal y visualizador FFT de 112 bandas sobre `titofy-server` (próxima Fase 7: reescritura a `ratatui` en Rust). |

---

## 📁 Estructura del Proyecto

```text
titofy/
├── rust/                                 → Workspace Cargo (0 % Python)
│   ├── Cargo.toml
│   └── crates/
│       ├── titofy-core/                  → Núcleo agnóstico (Whisper, audio, beats, letras, lofty, YouTube)
│       ├── titofy-ffi/                   → Librería dinámica C ABI (`libtitofy_ffi.so` / `.dll` / `.dylib`)
│       └── titofy-server/                → Binario Axum HTTP + CLI (`serve`, `transcribe`, `align`)
│
├── desktop/                              → App Flutter (Linux, Windows y macOS)
│   ├── lib/core/services/
│   │   ├── titofy_native_bridge.dart     → Puente `dart:ffi` hacia `titofy-ffi`
│   │   ├── api_service.dart              → Fachada reactiva del motor nativo
│   │   ├── audio_beat_analysis_service.dart → Perfil de beats vía Rust `symphonia`
│   │   └── library_service.dart          → Escaneo y portadas vía Rust `lofty`
│   ├── linux/                            → CMake con empaquetado automático de `libtitofy_ffi.so`
│   ├── windows/                          → CMake con empaquetado automático de `titofy_ffi.dll`
│   └── macos/                            → Proyecto macOS + entitlements + Metal
│
├── cli/                                  → Interfaz de terminal (conectada a `titofy-server`)
├── INSTALADORES/                         → Instaladores nativos para Linux y Windows
└── .github/workflows/                    → CI/CD automatizado: `build_linux.yml`, `build_windows.yml`, `build_macos.yml`
```

---

## 📦 Compilación e Instalación desde Código Fuente

### Requisitos Previos
- **Rust** (`rustup` / `cargo` 1.80+)
- **Flutter** (3.24+)
- **Compilación GPU:**
  - **Linux:** `sudo apt install -y clang cmake ninja-build pkg-config libgtk-3-dev libmpv-dev libvulkan-dev glslc`
  - **Windows:** Visual Studio Build Tools + Vulkan SDK (`glslc`)
  - **macOS:** Xcode Command Line Tools (Metal incluido nativamente)
- **YouTube (opcional):** binario standalone `yt-dlp` en `PATH` o en `bin/` junto al ejecutable (empaquetado automáticamente en los releases oficiales).

### 1. Compilar el Motor Nativo Rust
```bash
git clone https://github.com/SA-1078/titofy.git
cd titofy
git checkout 3.0

cd rust
# Linux / Windows (GPU Vulkan universal: NVIDIA, AMD e Intel)
cargo build --release --workspace --features titofy-core/vulkan

# macOS (GPU Apple Silicon / Metal)
cargo build --release --workspace --features titofy-core/metal
```

### 2. Compilar e Instalar Titofy Desktop
```bash
# Linux (compila Rust + Flutter e instala en el menú del sistema)
bash INSTALADORES/linux/instalar_linux.sh

# O ejecutar directamente en desarrollo
cd desktop
flutter pub get
flutter run -d linux   # o -d windows / -d macos
```

### 3. Usar Titofy CLI (Terminal)
```bash
cd cli
npm install
npm start
```

---

## 🤖 Modelos Whisper Oficiales (GGML FP16 Completo)

Los modelos se descargan bajo demanda desde [`ggerganov/whisper.cpp`](https://huggingface.co/ggerganov/whisper.cpp) con escritura atómica y verificación **SHA-256** (sin cuantizaciones con pérdida):

| ID | Archivo GGML (FP16) | Tamaño | Uso recomendado |
| :--- | :--- | :---: | :--- |
| **`base`** | `ggml-base.bin` | ~148 MB | Máxima velocidad en audios claros |
| **`small`** | `ggml-small.bin` | ~488 MB | Equilibrio óptimo precisión/velocidad |
| **`turbo`** | `ggml-large-v3-turbo.bin` | ~1.62 GB | Máxima fidelidad acústica SOTA |

---

## 🤝 Licencia

Este proyecto está licenciado bajo la **Licencia Pública General GNU v3.0 (GPL-3.0)**.
Consulta el archivo [LICENSE](LICENSE) para más detalles.

*(La versión legacy con backend Python se conserva archivada en la rama `2.4.1`).*

---

*Titofy v3.0 — Flutter Desktop + Motor Nativo Rust (Vulkan / Metal).*
Titofy - Santiago Colimba. Todos los derechos reservados ©2026.
