#!/usr/bin/env bash
# La hoja de modelo de un personaje en un comando: la arma, la renderiza en Pixilate y
# deja el PNG en salidas/hoja/. Necesita ffmpeg aquí.
#
#   scripts/hoja.sh constantina
set -euo pipefail
cd "$(dirname "$0")/.."
quien=${1:-constantina}
python -m taller.hoja "$quien"
scripts/remoto.sh -t "salidas/hoja/$quien.mov" "mkdir salidas\\hoja && cargo run -q --release -p zootropo -- render ejemplos/hoja-$quien.zoo.json --salida salidas/hoja/$quien.mov"
ffmpeg -loglevel error -y -i "salidas/hoja/$quien.mov" -frames:v 1 -update 1 "salidas/hoja/$quien.png"
echo "salidas/hoja/$quien.png"
