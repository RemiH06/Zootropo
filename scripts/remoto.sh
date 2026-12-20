#!/usr/bin/env bash
# Corre un comando en Pixilate sobre una copia del árbol de trabajo (con cambios sin
# commit), para no cargar Aerilate con compilaciones, pruebas ni renders.
#
#   scripts/remoto.sh 'cargo test --release --workspace'
#   scripts/remoto.sh -t salidas/volumen 'cargo run --release -p zootropo-core --example volumen'
#
# -t RUTA trae ese archivo o carpeta al terminar (se puede repetir). El comando lo lee
# cmd.exe: se encadena con &&. Corre con prioridad baja y deja libres 4 hilos, porque
# Pixilate también se usa en persona. La copia se borra y se rehace cada vez; lo
# compilado vive aparte (~/zootropo-target) y se reusa. Necesita Rust en Pixilate.
#
# Dos sesiones a la vez se pisan: la segunda borra la copia de la primera. La segunda
# usa la suya con ZOOTROPO_REMOTO=zootropo-<algo> (carpeta y target propios).
set -euo pipefail
cd "$(dirname "$0")/.."
traer=()
while [ "${1:-}" = "-t" ]; do
  traer+=("${2:?falta la ruta de -t}")
  shift 2
done
comando=${1:?uso: scripts/remoto.sh [-t ruta]... '<comando>'}
remoto=${ZOOTROPO_REMOTO:-zootropo-dev}
compilado=zootropo-target
[ "$remoto" != zootropo-dev ] && compilado=$remoto-target
# Borrar una copia con algo corriendo la deja a medias (y rompe lo que sigue en esa cadena).
ocupado=$(ssh pixilate "@(Get-CimInstance Win32_Process | Where-Object { \$_.ProcessId -ne \$PID -and \$_.CommandLine -like '*cd $remoto; tar -xzf*' }).Count" | tr -d '\r')
if [ "${ocupado:-0}" != 0 ]; then
  echo "remoto.sh: hay otra corrida en $remoto; usa ZOOTROPO_REMOTO=zootropo-<algo>" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# Lo versionado y lo nuevo que no está ignorado; un archivo borrado sin commit se salta.
git ls-files -co --exclude-standard -z | while IFS= read -r -d '' f; do
  if [ -e "$f" ]; then printf '%s\0' "$f"; fi
done >"$tmp/lista"
tar --null -T "$tmp/lista" -czf "$tmp/arbol.tgz"
cat >"$tmp/correr.cmd" <<CMD
@echo off
chcp 65001 >nul
set "PATH=%USERPROFILE%\\.cargo\\bin;%PATH%"
set "CARGO_TARGET_DIR=%USERPROFILE%\\$compilado"
set CARGO_BUILD_JOBS=12
set CARGO_TERM_COLOR=never
$comando
CMD
sed -i 's/$/\r/' "$tmp/correr.cmd"

ssh pixilate "if (Test-Path $remoto) { Remove-Item -Recurse -Force $remoto }; New-Item -ItemType Directory $remoto | Out-Null"
scp -q "$tmp/arbol.tgz" "$tmp/correr.cmd" "pixilate:$remoto/"
codigo=0
ssh pixilate "cd $remoto; tar -xzf arbol.tgz; (Get-Process -Id \$PID).PriorityClass = 'BelowNormal'; cmd /c correr.cmd; exit \$LASTEXITCODE" || codigo=$?
for ruta in "${traer[@]}"; do
  mkdir -p "$(dirname "$ruta")"
  scp -rq "pixilate:$remoto/$ruta" "$(dirname "$ruta")/"
done
exit "$codigo"
