#!/usr/bin/env bash
# Corre un lote en Pixilate y compara sus hashes con los de Aerilate (RNF-02).
#
#   scripts/pixilate.sh ejemplos/escenas.lote.json
#
# Desde Git Bash en Aerilate: empaca el lote con sus proyectos y assets, lo copia con
# zootropo.exe a ~/zootropo-lote en Pixilate (mismo Windows x86-64; no instala nada),
# lo renderiza allá, trae el reporte y renderiza aquí el mismo lote. Los videos se
# quedan en Pixilate; lo que se compara es el SHA-256 de los cuadros, no el archivo
# de video (dos versiones de ffmpeg pueden codificar distinto los mismos cuadros).
set -euo pipefail
cd "$(dirname "$0")/.."
lote=${1:?uso: scripts/pixilate.sh <lote.json>}
remoto=zootropo-lote
salida=salidas/pixilate
mkdir -p "$salida"

cargo build --release -q -p zootropo
paquete=$(mktemp -d)
trap 'rm -rf "$paquete"' EXIT
dentro=$(target/release/zootropo lote "$lote" --empacar "$paquete/z")
cp target/release/zootropo.exe "$paquete/z/"

ssh pixilate "if (Test-Path $remoto) { Remove-Item -Recurse -Force $remoto }"
scp -rq "$paquete/z" "pixilate:$remoto"
echo "== Pixilate"
# stderr (el progreso) se descarta: PowerShell 5.1 lo envuelve como error.
ssh pixilate "cd $remoto; .\zootropo.exe lote '$dentro' --reporte reporte.json 2>\$null" || true
scp -q "pixilate:$remoto/reporte.json" "$salida/pixilate.json"

echo "== Aerilate"
target/release/zootropo lote "$lote" --reporte "$salida/aerilate.json" 2>/dev/null || true

hashes() { grep -E '"(toma|sha256|error)"' "$1"; }
if diff <(hashes "$salida/aerilate.json") <(hashes "$salida/pixilate.json"); then
  echo "RNF-02: mismos hashes en Aerilate y Pixilate ($(grep -c '"sha256"' "$salida/aerilate.json") tomas)"
else
  echo "RNF-02: los hashes difieren; compara los cuadros PNG de las dos máquinas" >&2
  exit 1
fi
