#!/usr/bin/env bash
# ==============================================================================
# Titofy — Instalador Oficial para Linux (Ubuntu, Debian, Fedora, Arch, etc.)
# ==============================================================================
set -e

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BUNDLE_SRC="$REPO_DIR/desktop/build/linux/x64/release/bundle"

INSTALL_DIR="$HOME/.local/share/titofy"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR_512="$HOME/.local/share/icons/hicolor/512x512/apps"
ICON_DIR_256="$HOME/.local/share/icons/hicolor/256x256/apps"
PIXMAPS_DIR="$HOME/.local/share/pixmaps"

echo "=========================================================="
echo "          🚀 INSTALADOR OFICIAL DE TITOFY (LINUX)         "
echo "=========================================================="

# 1. Compilar motor nativo Rust (Whisper Vulkan + lofty + symphonia) y release Flutter
echo "🦀 1. Compilando motor nativo Rust (titofy-ffi con Vulkan)..."
if command -v glslc >/dev/null 2>&1; then
  (cd "$REPO_DIR/rust" && cargo build --release -p titofy-ffi --features vulkan)
else
  echo "⚠️  glslc no detectado; compilando titofy-ffi en modo CPU (instala 'glslc' para aceleración GPU Vulkan)."
  (cd "$REPO_DIR/rust" && cargo build --release -p titofy-ffi)
fi

echo "⚙️  2. Compilando release nativo de Titofy Desktop con Flutter..."
(cd "$REPO_DIR/desktop" && flutter build linux --release)

echo "📦 3. Creando directorios del sistema de usuario..."
mkdir -p "$INSTALL_DIR"
mkdir -p "$BIN_DIR"
mkdir -p "$DESKTOP_DIR"
mkdir -p "$ICON_DIR_512"
mkdir -p "$ICON_DIR_256"
mkdir -p "$PIXMAPS_DIR"

echo "📂 4. Instalando bundle nativo autocontenido (Flutter + libtitofy_ffi.so, sin Python)..."
rm -rf "$INSTALL_DIR/bundle"
mkdir -p "$INSTALL_DIR/bundle"
cp -r "$BUNDLE_SRC/"* "$INSTALL_DIR/bundle/"
chmod +x "$INSTALL_DIR/bundle/desktop"

echo "🐍 4b. Instalando motor de IA en Python (backend + entorno virtual)..."
# La app lo busca en ../backend junto al bundle. Sin Python se usa solo el motor Rust (base).
mkdir -p "$INSTALL_DIR/backend"
(cd "$REPO_DIR/backend" && tar --exclude=.venv --exclude=__pycache__ --exclude=logs --exclude=lrc -cf - .) \
  | (cd "$INSTALL_DIR/backend" && tar -xf -)
if command -v python3 >/dev/null 2>&1 && python3 -c "import venv, ensurepip" 2>/dev/null; then
  if [ ! -x "$INSTALL_DIR/backend/.venv/bin/python" ]; then
    python3 -m venv "$INSTALL_DIR/backend/.venv" || echo "⚠️  No se pudo crear el entorno virtual (instala 'python3-venv')."
  fi
  if [ -x "$INSTALL_DIR/backend/.venv/bin/python" ]; then
    "$INSTALL_DIR/backend/.venv/bin/pip" install -q -r "$INSTALL_DIR/backend/requirements-ai.txt" \
      && echo "   ✔ Motor de IA Python listo." \
      || echo "⚠️  Falló la instalación de dependencias Python; Titofy usará el motor Rust."
    if command -v nvidia-smi >/dev/null 2>&1; then
      echo "   GPU NVIDIA detectada: instalando librerías CUDA (~1.5 GB)..."
      "$INSTALL_DIR/backend/.venv/bin/pip" install -q -r "$INSTALL_DIR/backend/requirements-cuda.txt" \
        || echo "⚠️  No se pudieron instalar las librerías CUDA; la IA correrá en CPU."
    fi
  fi
else
  echo "⚠️  python3 con 'venv' no encontrado (Debian/Ubuntu: sudo apt install python3 python3-venv)."
  echo "    Titofy funcionará igual con el motor Rust; instala Python y repite para mejor calidad de IA."
fi

echo "🎨 5. Instalando ícono oficial de la aplicación..."
ICON_SRC="$REPO_DIR/desktop/assets/images/logo.png"
cp "$ICON_SRC" "$ICON_DIR_512/titofy.png" 2>/dev/null || true
cp "$ICON_SRC" "$ICON_DIR_256/titofy.png" 2>/dev/null || true
cp "$ICON_SRC" "$PIXMAPS_DIR/titofy.png" 2>/dev/null || true

echo "🚀 5. Creando binario ejecutable en $BIN_DIR/titofy..."
cat << 'EOF' > "$BIN_DIR/titofy"
#!/usr/bin/env bash
BUNDLE_DIR="$HOME/.local/share/titofy/bundle"
export LD_LIBRARY_PATH="$BUNDLE_DIR/lib:$LD_LIBRARY_PATH"
exec "$BUNDLE_DIR/desktop" "$@"
EOF
chmod +x "$BIN_DIR/titofy"

echo "🖥️ 6. Creando lanzador para el menú de aplicaciones..."
cat << EOF > "$DESKTOP_DIR/com.titofy.desktop.desktop"
[Desktop Entry]
Version=1.0
Type=Application
Name=Titofy
GenericName=Reproductor de Música y Letras IA
Comment=Reproductor inteligente con letras sincronizadas, Forced Alignment y visualizadores FFT
Exec=$BIN_DIR/titofy %U
Icon=titofy
Terminal=false
Categories=AudioVideo;Audio;Player;Music;
MimeType=audio/mpeg;audio/flac;audio/x-wav;audio/ogg;audio/mp4;audio/aac;
Keywords=titofy;musica;music;player;lyrics;karaoke;lrc;audio;
StartupNotify=true
StartupWMClass=com.titofy.desktop
EOF
chmod +x "$DESKTOP_DIR/com.titofy.desktop.desktop"

echo "🗑️ 7. Instalando desinstalador en $BIN_DIR/uninstall-titofy..."
cat << 'EOF' > "$BIN_DIR/uninstall-titofy"
#!/usr/bin/env bash
echo "Eliminando Titofy del sistema..."
rm -rf "$HOME/.local/share/titofy"
rm -f "$HOME/.local/bin/titofy"
rm -f "$HOME/.local/share/applications/com.titofy.desktop.desktop"
rm -f "$HOME/.local/share/icons/hicolor/512x512/apps/titofy.png"
rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/titofy.png"
rm -f "$HOME/.local/share/pixmaps/titofy.png"
rm -f "$HOME/.local/bin/uninstall-titofy"
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
echo "✅ Titofy ha sido desinstalado de tu sistema."
EOF
chmod +x "$BIN_DIR/uninstall-titofy"

echo "🔄 8. Actualizando base de datos de escritorio..."
update-desktop-database "$DESKTOP_DIR" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo ""
echo "=========================================================="
echo "  🎉 ¡INSTALACIÓN COMPLETADA EXITOSAMENTE!               "
echo "  • Abre Titofy desde el menú de aplicaciones de tu PC.   "
echo "  • O ejecutando el comando 'titofy' en la terminal.      "
echo "  • Para desinstalar ejecuta: 'uninstall-titofy'         "
echo "=========================================================="
