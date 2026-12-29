# 🎵 Titofy v3.2 — Suite Nativa de Letras Sincronizadas, Reproductor e IA Local (Flutter + Rust + Python)

**Titofy** es una suite de escritorio y terminal para obtener, calibrar, transcribir y reproducir letras sincronizadas (`.lrc`) junto a archivos locales de audio y pistas de YouTube/YouTube Music, con visualizadores espectrales reactivos en tiempo real y aceleración GPU local.

### 🧩 Arquitectura v3.2 (híbrida: Rust + Python solo para la IA)
- **App Desktop (Flutter — Linux, Windows y macOS):** modo karaoke, visualizadores GPU, IA Studio, biblioteca SQLite, playlists de YouTube y 8 temas neón.
- **Motor Nativo Rust (`rust/crates/titofy-core` + `titofy-ffi`)**, enlazado en memoria vía `dart:ffi`: audio (`symphonia`), metadatos (`lofty`), beats, letras online, YouTube (`yt-dlp`) y un Whisper propio (`whisper-rs`, Vulkan/Metal) que sirve de **respaldo** de la IA.
- **Motor de IA Python (`backend/`, opcional pero recomendado):** `faster-whisper` para transcribir y alinear letras. La app lo arranca sola en segundo plano (`backend/.venv`) y, si no está o falla, usa el motor Rust sin que el usuario haga nada.
- **Puente CLI (`rust/crates/titofy-server`) + CLI (`cli/`):** servidor Axum con token y subcomandos `transcribe` / `align`.

---

## ✨ Novedades en v3.2 (Motor de IA híbrido y letras bien sincronizadas)

La 3.2 corrige los fallos graves que aparecieron al probar la 3.1 en Linux y recupera la calidad de transcripción de la 2.4.x trayendo de vuelta el motor Python, solo para la IA.

- 🧠 **Motor híbrido Python + Rust:** la transcripción y la alineación usan `faster-whisper` (más fiable en canciones) y todo lo demás sigue en Rust. Si Python no está instalado o falla, se cae automáticamente a Rust.
- 🎛️ **Tú eliges el modelo de IA:** si no hay letra en internet, el Karaoke muestra *«No se encontró letra en internet… elige un modelo disponible»* con los modelos descargados, en lugar de usar el más básico en silencio. El Studio avisa y ofrece descargar el modelo si falta.
- ⏱️ **Letras en sincronía:** corregidos los bucles de alucinación de Whisper (la misma frase repetida cada 3 s, con letras que iban minutos por delante del audio), y el alineador por letra usa programación dinámica global en lugar de una búsqueda voraz.
- 📝 **Studio por frases:** la transcripción ya no genera una palabra por línea y el Karaoke se actualiza al terminar.
- 🖥️ **GPU NVIDIA también en Python:** CUDA con precarga automática de cuBLAS/cuDNN en Linux y respaldo a CPU si faltan.
- 📥 **Descargas de YouTube más robustas:** cadena de formatos de respaldo y aviso claro cuando `yt-dlp` está desactualizado (`yt-dlp -U`).
- 🛡️ **Seguridad del backend Python:** token `X-Titofy-Token` obligatorio y CORS cerrado (una web ya no puede controlar la API local), un solo trabajo de IA a la vez y servidor que no se bloquea durante tareas largas. Genius ya no devuelve otra canción del mismo artista.
- 📚 **Biblioteca:** el buscador superior filtra la lista local; ahora aparece un chip para quitar el filtro.
- 🧪 **Pruebas de punta a punta** en carpetas aparte (`tests_e2e/`, `desktop/test_e2e/`) que arrancan el servidor Python real. Los 400 líneas por archivo y los tests separados se mantienen (ver [`CLAUDE.md`](CLAUDE.md)).

---

## 🚦 Estado de los Módulos

| Módulo | Estado | Descripción |
| :--- | :---: | :--- |
| **Titofy Core (`rust/crates/titofy-core`)** | 🟢 Estable (v3.2) | Motor Whisper FP16 Vulkan/Metal, audio `symphonia`, metadatos `lofty`, letras híbridas, beats, YouTube y búsqueda en YouTube. |
| **Titofy Desktop (`desktop/` + `titofy-ffi`)** | 🟢 Estable (v3.2) | App Flutter nativa para **Linux, Windows y macOS** conectada en memoria vía `dart:ffi`. |
| **Titofy Server (`rust/crates/titofy-server`)** | 🟢 Estable (v3.2) | Binario HTTP Axum (autenticado por token) y subcomandos CLI (`transcribe`, `align`) que alimentan `cli/` sin Python. |
| **Titofy CLI (`cli/`)** | 🟢 Operativa (v3.2) | Interfaz de terminal y visualizador FFT de 112 bandas sobre `titofy-server` (próxima Fase 7: reescritura a `ratatui` en Rust). |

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
│   │   ├── api_service.dart              → Fachada reactiva del motor nativo (+ `api/`)
│   │   ├── audio_beat_analysis_service.dart → Perfil de beats vía Rust `symphonia`
│   │   └── library_service.dart          → Escaneo y portadas vía Rust `lofty`
│   ├── lib/features/music/youtube_search/ → Búsqueda y descarga desde YouTube
│   ├── test/                             → Tests de Dart (siempre fuera de `lib/`)
│   ├── linux/                            → CMake con empaquetado automático de `libtitofy_ffi.so`
│   ├── windows/                          → CMake con empaquetado automático de `titofy_ffi.dll`
│   └── macos/                            → Proyecto macOS + entitlements + Metal
│
├── backend/                              → Motor de IA Python (faster-whisper, API FastAPI local)
├── tests_e2e/                            → Pruebas de punta a punta del backend Python
├── cli/                                  → Interfaz de terminal (conectada a `titofy-server`)
├── INSTALADORES/                         → Instaladores nativos para Linux y Windows
└── .github/workflows/                    → CI/CD automatizado: `build_linux.yml`, `build_windows.yml`, `build_macos.yml`
```

---

## 🚀 Instalación paso a paso (sin experiencia previa)

> Tiempo estimado: 20-40 min la primera vez (descarga de herramientas y compilación). Necesitas conexión a internet.

### Linux (Ubuntu / Debian)

1. **Abre una terminal** (Ctrl+Alt+T) y instala las herramientas:
   ```bash
   sudo apt update
   sudo apt install -y git curl clang cmake ninja-build pkg-config libgtk-3-dev libmpv-dev libvulkan-dev glslc python3 python3-venv
   ```
2. **Instala Rust:** `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh` y cierra y vuelve a abrir la terminal.
3. **Instala Flutter:** sigue <https://docs.flutter.dev/get-started/install/linux/desktop> y comprueba con `flutter doctor`.
4. **Descarga Titofy:**
   ```bash
   git clone https://github.com/SA-1078/titofy.git
   cd titofy
   git checkout 3.2
   ```
5. **Instala:** `bash INSTALADORES/linux/instalar_linux.sh`
   Compila el motor, instala la app en el menú del sistema y prepara el motor de IA Python (con GPU NVIDIA añade CUDA automáticamente, ~1.5 GB extra).
6. **Abre Titofy** desde el menú de aplicaciones o con `titofy` en la terminal.
7. **(Opcional) YouTube:** instala `yt-dlp` actualizado (la versión de apt suele ser vieja): `pip install -U yt-dlp` o descarga el binario desde <https://github.com/yt-dlp/yt-dlp/releases>.
8. **Primera letra con IA:** reproduce una canción sin letra en internet → en el Karaoke elige un modelo y pulsa *Transcribir con IA*. Si el modelo no está descargado, la app ofrece descargarlo (`small` ≈ 465 MB recomendado).

### Windows
1. Instala [Rust](https://rustup.rs), [Flutter](https://docs.flutter.dev/get-started/install/windows/desktop), Visual Studio Build Tools (carga «Desarrollo para el escritorio con C++»), el [Vulkan SDK](https://vulkan.lunarg.com) y [Python 3.10+](https://www.python.org/downloads/) (marca *Add to PATH*).
2. `git clone https://github.com/SA-1078/titofy.git`, entra en la carpeta y `git checkout 3.2`.
3. Compila e instala con `INSTALADORES\windows\instalar_windows.ps1` (también prepara el motor de IA Python si encuentra `python`).
4. Para hacerlo a mano (opcional; sin Python se usa Rust), en `backend\`:
   ```bat
   python -m venv .venv
   .venv\Scripts\pip install -r requirements-ai.txt
   .venv\Scripts\pip install -r requirements-cuda.txt   &:: solo con tarjeta NVIDIA
   ```
   > El motor Python en Windows no se ha probado en la 3.2; el flujo de Linux sí.

### Sin compilar: descargar el paquete ya hecho
Cada subida a GitHub genera los paquetes en la pestaña *Actions* → ejecución más reciente → *Artifacts*:
- **Windows:** `Titofy-Setup-vX.exe`, instalador con el motor de IA Python **incluido** (no necesitas instalar Python). La IA va por CPU; la GPU se usa con el motor Rust.
- **Linux:** `Titofy-Linux-vX-x64.tar.gz`. Descomprime, ejecuta `backend/instalar_ia.sh` una vez (necesita `python3 python3-venv`) y abre `desktop`.
- **macOS:** `Titofy-macOS-vX.dmg`; para la IA Python ejecuta `Titofy.app/Contents/backend/instalar_ia.sh` una vez.

### Subtítulos de video
- **En la app:** IA Studio → *Subtítulos de video* → elige el archivo, el resultado (`.srt`, pista activable o fijos en la imagen) y pulsa *Generar*.
- **En terminal:** `bash subtitular.sh` y arrastra el video.

Necesita el motor de IA Python; para unir los subtítulos al video hace falta `ffmpeg`. Los archivos se crean junto al video y el original no se modifica.

### ¿Algo no funciona?
| Síntoma | Solución |
| :--- | :--- |
| La IA solo ofrece `base` / suena peor | El motor Python no está activo: revisa que exista `~/.local/share/titofy/backend/.venv` (o `backend/.venv` en el repo) y repite el paso 5. |
| «Requested format is not available» al descargar | `yt-dlp` desactualizado: `pip install -U yt-dlp`. |
| Errores de OpenGL con `__NV_PRIME_RENDER_OFFLOAD` | Lanza Titofy sin esas variables; la GPU se usa igualmente para la IA. |
| Quieres forzar CPU | `TITOFY_FORCE_CPU=1 titofy` |

---

## 📦 Compilación desde Código Fuente (desarrolladores)

### Requisitos Previos
- **Rust** (`rustup` / `cargo` 1.80+)
- **Flutter** (3.24+)
- **Python 3.10+** con `venv` (motor de IA opcional)
- **Compilación GPU:**
  - **Linux:** `sudo apt install -y clang cmake ninja-build pkg-config libgtk-3-dev libmpv-dev libvulkan-dev glslc`
  - **Windows:** Visual Studio Build Tools + Vulkan SDK (`glslc`)
  - **macOS:** Xcode Command Line Tools (Metal incluido nativamente)
- **YouTube (opcional):** binario `yt-dlp` actualizado en `PATH` o en `bin/` junto al ejecutable.

### 1. Compilar el Motor Nativo Rust
```bash
git clone https://github.com/SA-1078/titofy.git
cd titofy
git checkout 3.2

cd rust
# Linux / Windows (GPU Vulkan universal: NVIDIA, AMD e Intel)
cargo build --release --workspace --features titofy-core/vulkan

# macOS (GPU Apple Silicon / Metal)
cargo build --release --workspace --features titofy-core/metal
```

### 2. Motor de IA Python (opcional, recomendado)
```bash
cd backend
python3 -m venv .venv
.venv/bin/pip install -r requirements-ai.txt
.venv/bin/pip install -r requirements-cuda.txt   # solo con GPU NVIDIA
```
La app lo detecta sola en `backend/.venv`. Variables útiles: `TITOFY_BACKEND_DIR`, `TITOFY_PYTHON`, `TITOFY_FORCE_CPU=1`, `TITOFY_SERVER_TOKEN`.

### 3. Compilar e Instalar Titofy Desktop
```bash
# Linux (compila Rust + Flutter, instala en el menú del sistema y prepara el motor Python)
bash INSTALADORES/linux/instalar_linux.sh

# O ejecutar directamente en desarrollo
cd desktop
flutter pub get
flutter run -d linux   # o -d windows / -d macos
```

### 4. Usar Titofy CLI (Terminal)
```bash
cd cli
npm install
npm start
```

---

## 🧪 Pruebas y Reglas de Código

```bash
# Rust (motor, FFI y servidor)
cd rust && cargo test --workspace

# Dart / Flutter
cd desktop && flutter analyze --no-pub --no-fatal-infos && flutter test --no-pub

# Subtítulos (Python)
python3 -m unittest discover -s tests_python

# Punta a punta (arrancan el servidor Python real; se omiten sin backend/.venv)
backend/.venv/bin/python -m unittest discover -s tests_e2e/backend -v
cd desktop && flutter test --no-pub test_e2e

# CLI (sintaxis)
node --check cli/src/**/*.js
```

Reglas del repositorio (detalle en [`CLAUDE.md`](CLAUDE.md)):
- **Máximo 400 líneas por archivo de código**; si se supera, se divide por responsabilidad y se reexporta (`pub use` / `export` / `module.exports`) sin romper imports.
- **Los tests nunca se mezclan con el código de producción:** en Rust `#[cfg(test)] mod tests;` con el código en `<módulo>/tests.rs`; en Dart, en `desktop/test/`; en JS, en archivos aparte.

---

## 🤖 Modelos Whisper

Hay **dos familias distintas, no intercambiables**: el motor Python usa modelos CTranslate2 (`Systran/faster-whisper-*`, caché de Hugging Face) y el respaldo Rust usa los GGML de abajo. Cada motor lista y descarga los suyos.

### Respaldo Rust (GGML FP16 Completo)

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

*Titofy v3.2 — Flutter Desktop + Motor Nativo Rust (Vulkan / Metal) + IA híbrida Python.*
Titofy - Santiago Colimba. Todos los derechos reservados ©2026.
