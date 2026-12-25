#!/usr/bin/env bash
# La hoja de modelo de un personaje en un comando: la arma, la renderiza en Pixilate y
# deja el PNG en salidas/hoja/. Necesita ffmpeg aquí.
#
#   scripts/hoja.sh constantina          # la cabeza
#   scripts/hoja.sh constantina entero   # el muñeco entero
set -euo pipefail
cd "$(dirname "$0")/.."
python -m taller.hoja "${1:-constantina}" ${2:-}
quien=${1:-constantina}${2:+-$2}
scripts/remoto.sh -t "salidas/hoja/$quien.mov" "mkdir salidas\\hoja && cargo run -q --release -p zootropo -- render ejemplos/hoja-$quien.zoo.json --salida salidas/hoja/$quien.mov"
ffmpeg -loglevel error -y -i "salidas/hoja/$quien.mov" -frames:v 1 -update 1 "salidas/hoja/$quien.png"
echo "salidas/hoja/$quien.png"
