# Licencias de terceros

Zootropo es GPL-3.0-or-later (`LICENSE`). Lo que exporta (videos, cuadros, imágenes) no queda bajo la GPL.

Registro de RNF-11: se revisa antes de cerrar cada iteración. Última revisión: 2026-11-19, iteración 1.

## Dependencias directas

| Crate | Versión | Licencia | Para qué |
|---|---|---|---|
| usvg | 0.50.0 | Apache-2.0 OR MIT | Leer SVG y resolver figuras básicas y transformaciones a trazos. Sin las funciones de texto ni fuentes del sistema. |
| tiny-skia | 0.12.0 | BSD-3-Clause | Rasterizar cuadros en CPU, igual en nativo y en WASM. |
| libm | 0.2.16 | MIT | Seno y coseno en Rust puro: mismos bits en cualquier plataforma. |
| sha2 | 0.11.1 | MIT OR Apache-2.0 | Hash de assets y de cuadros. |
| serde, serde_json | 1.0 | MIT OR Apache-2.0 | Formato de proyecto en JSON. |

## Dependencias transitivas

Todas son permisivas y compatibles con GPL-3.0: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, 0BSD, Unlicense y Unicode-3.0 (solo `unicode-ident`, en tiempo de compilación). Para ver la lista completa:

```
cargo tree -e normal --prefix none -f "{p} {l}"
```

## Programas externos

| Programa | Licencia | Cómo se usa |
|---|---|---|
| ffmpeg (libx264, SVT-AV1) | LGPL/GPL según el build | Proceso aparte que recibe cuadros por stdin. No se enlaza ni se distribuye con Zootropo. |

## Código portado

Ninguno en la iteración 1. La DFT, el muestreo por longitud de arco y el aplanado de Bézier están escritos desde cero.

Por revisar en la iteración 2: vtracer (MIT) y potrace (GPL-2.0-or-later, compatible porque Zootropo es GPL-3.0-or-later).
