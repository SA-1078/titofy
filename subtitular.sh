#!/usr/bin/env bash
# Titofy — subtitula un video. Uso: bash subtitular.sh  (y arrastra el video a la terminal)
set -e
BACKEND="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/backend"
PY="$BACKEND/.venv/bin/python"
[ -x "$PY" ] || { echo "Falta el motor de IA: bash backend/instalar_ia.sh"; exit 1; }

# Con argumentos: se pasan tal cual
if [ $# -gt 0 ]; then exec "$PY" "$BACKEND/subtitular.py" "$@"; fi

read -r -p "Arrastra aquí el video y pulsa Enter: " VIDEO
# La terminal pega la ruta entre comillas simples (con los ' internos como '\'')
VIDEO="${VIDEO%"${VIDEO##*[![:space:]]}"}"
if [[ $VIDEO == \'*\' ]]; then VIDEO="${VIDEO:1:${#VIDEO}-2}"; q="'\\''"; VIDEO="${VIDEO//"$q"/\'}"; fi
echo "1) Solo archivo .srt   2) Video con subtítulos activables (rápido)   3) Subtítulos fijos en la imagen"
read -r -p "Elige [3]: " OPC
case "${OPC:-3}" in 1) FLAG="" ;; 2) FLAG="--pista" ;; *) FLAG="--quemar" ;; esac
exec "$PY" "$BACKEND/subtitular.py" "$VIDEO" $FLAG
