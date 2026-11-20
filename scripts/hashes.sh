#!/usr/bin/env sh
# Hash de cuadros de cada toma de los ejemplos y del fixture más nuevo, a 480x270 y
# 12 fps. Sirve para comprobar que un cambio en el render no movió ni un pixel:
#   sh scripts/hashes.sh > antes.txt  (cambio)  sh scripts/hashes.sh | diff antes.txt -
set -e
bin=./target/release/zootropo
for p in ejemplos/*.zoo.json crates/zootropo-core/tests/fixtures/v4.zoo.json; do
  for toma in $(grep -o '"id": "[^"]*"' "$p" | sed 's/"id": "//; s/"$//'); do
    if salida=$($bin render "$p" --toma "$toma" --resolucion 480x270 --fps 12 2>/dev/null); then
      echo "$p $toma $(echo "$salida" | tail -1)"
    fi
  done
done
