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
set -euo pipefail
cd "$(dirname "$0")/.."
traer=()
while [ "${1:-}" = "-t" ]; do
  traer+=("${2:?falta la ruta de -t}")
  shift 2
done
comando=${1:?uso: scripts/remoto.sh [-t ruta]... '<comando>'}
remoto=zootropo-dev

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
set "CARGO_TARGET_DIR=%USERPROFILE%\\zootropo-target"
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
