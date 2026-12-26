#!/usr/bin/env bash
# Titofy — prepara el motor de IA Python (faster-whisper) junto a este script.
# Uso:  bash instalar_ia.sh        (con GPU NVIDIA añade CUDA automáticamente)
set -e
cd "$(dirname "${BASH_SOURCE[0]}")"
command -v python3 >/dev/null || { echo "Falta python3 (Ubuntu/Debian: sudo apt install python3 python3-venv)"; exit 1; }
python3 -m venv .venv
.venv/bin/pip install -q -r requirements-ai.txt
if command -v nvidia-smi >/dev/null 2>&1; then
  .venv/bin/pip install -q -r requirements-cuda.txt || echo "No se pudo instalar CUDA; la IA usará CPU."
fi
echo "Motor de IA listo. Reinicia Titofy."
