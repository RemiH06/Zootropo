# Licencias de terceros

Zootropo es GPL-3.0-or-later (`LICENSE`). Lo que exporta (videos, cuadros, imágenes) no queda bajo la GPL.

Registro de RNF-11: se revisa antes de cerrar cada iteración. Última revisión: 2026-12-17, L10 de la limpieza (se suman el taller de Python, los algoritmos de la v2 y las muestras en `.ora`; las crates no cambiaron desde V2.2).

## Dependencias directas

| Crate | Versión | Licencia | Para qué |
|---|---|---|---|
| usvg | 0.50.0 | Apache-2.0 OR MIT | Leer SVG y resolver figuras básicas y transformaciones a trazos. Sin las funciones de texto ni fuentes del sistema. |
| tiny-skia | 0.12.0 | BSD-3-Clause | Rasterizar cuadros en CPU, igual en nativo y en WASM. |
| libm | 0.2.16 | MIT | Seno, coseno, potencia y raíz cúbica en Rust puro: mismos bits en cualquier plataforma. |
| png | 0.18.1 | MIT OR Apache-2.0 | Leer PNG (ya venía como dependencia de tiny-skia). |
| zune-jpeg | 0.5.15 | MIT OR Apache-2.0 OR Zlib | Leer JPG. Sin las funciones `x86` ni `neon`: la ruta escalar da los mismos pixeles en nativo y en WASM. |
| sha2 | 0.11.1 | MIT OR Apache-2.0 | Hash de assets y de cuadros. |
| serde, serde_json | 1.0 | MIT OR Apache-2.0 | Formato de proyecto, lotes y reportes en JSON. |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | Descomprimir los PNG de un `.ora` de Krita (deflate). Ya venía como dependencia de png. |
| spade | 2.15.1 | MIT OR Apache-2.0 | Triangulación de Delaunay restringida y refinada de la silueta de una pieza (v2). Trae robust, hashbrown, smallvec y num-traits (MIT OR Apache-2.0), foldhash (Zlib), allocator-api2 y equivalent (MIT OR Apache-2.0). Su refinamiento recorre colas en orden fijo; los mapas hash solo se usan para pertenencia, así que la malla es la misma en nativo y en WASM. |

## Editor (`editor/`)

El editor no entra al binario `zootropo` ni al núcleo: es una app aparte. `editor/src-tauri` es su propio workspace de Cargo.

| Paquete | Versión | Licencia | Para qué |
|---|---|---|---|
| tauri, tauri-build | 2 | Apache-2.0 OR MIT | Ventana de escritorio con WebView2 y el backend en Rust. |
| tauri-plugin-dialog | 2 | Apache-2.0 OR MIT | Diálogos de abrir y guardar, llamados desde Rust. |
| react, react-dom | 19.3 | MIT | Interfaz. |
| @tauri-apps/api | 2.11 | Apache-2.0 OR MIT | Llamar al backend desde la interfaz. |
| vite, @vitejs/plugin-react | 8.3, 6.3 | MIT | Servidor de desarrollo y bundle (solo para compilar). |
| typescript | 7.0 | Apache-2.0 | Tipos (solo para compilar). |
| vitest | 5.1 | MIT | Pruebas de la lógica del editor (solo desarrollo). |
| playwright | 1.65 | Apache-2.0 | Prueba de punta a punta en Chrome (solo desarrollo; usa el Chrome instalado, no descarga navegadores). |
| @tauri-apps/cli | 2.11 | Apache-2.0 OR MIT | `npm run tauri dev` y `build` (solo desarrollo). |

Transitivas del editor: en Cargo, MIT, Apache-2.0, BSD, Zlib, Unicode-3.0, CC0, Unlicense y cinco crates MPL-2.0 que trae Tauri (de Servo, para el HTML del webview); en npm, MIT, Apache-2.0, ISC, BSD-3-Clause y dos MPL-2.0 de las herramientas de compilación. MPL-2.0 es compatible con GPL-3.0. Para verlas:

```
cd editor/src-tauri && cargo tree -e normal --prefix none -f "{p} {l}"
```

## Dependencias transitivas

Todas son permisivas y compatibles con GPL-3.0: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, 0BSD, Unlicense y Unicode-3.0 (solo `unicode-ident`, en tiempo de compilación). Para ver la lista completa:

```
cargo tree -e normal --prefix none -f "{p} {l}"
```

## Taller (`taller/`, Python)

Los scripts que dibujan los personajes y escenas de ejemplo. No entran al binario, al núcleo ni al editor. Versiones fijas en `requirements.txt`.

| Paquete | Versión | Licencia | Para qué |
|---|---|---|---|
| Pillow | 13.0.0 | MIT-CMU | Dibujar capas y escribir los PNG de cada `.ora`. |
| numpy | 2.5.4 | BSD-3-Clause (con partes 0BSD, MIT, Zlib y CC0-1.0) | `personajes/remi.py`: máscaras del boceto como arreglos; `manos.py`: posar y pintar la malla de la mano. |
| scipy | 1.18.1 | BSD-3-Clause | Solo `personajes/remi.py`: etiquetar, dilatar y rellenar las regiones del boceto (`ndimage`). |

## Programas externos

| Programa | Licencia | Cómo se usa |
|---|---|---|
| ffmpeg (libx264, SVT-AV1, libvpx-vp9, prores_ks) | LGPL/GPL según el build | Proceso aparte que recibe cuadros por stdin. No se enlaza ni se distribuye con Zootropo. |

## Código portado

Ninguno. Todo está escrito desde cero a partir de la descripción publicada de cada algoritmo:

| Algoritmo | Fuente | Dónde |
|---|---|---|
| DFT, muestreo por longitud de arco, aplanado de Bézier | Definiciones de libro | `fourier.rs`, `contorno.rs` |
| k-means (Lloyd) con siembra maximin ponderada | Lloyd (1982); Arthur y Vassilvitskii (2007), sin el azar | `vectorizar/cuantizar.rs` |
| Componentes conexas y seguimiento de bordes sobre las esquinas de pixel | Definiciones de libro | `vectorizar/regiones.rs` |
| Adelgazamiento | Guo y Hall, "Parallel thinning with two-subiteration algorithms", CACM 32(3), 1989 | `vectorizar/esqueleto.rs` |
| Simplificación de polilíneas | Ramer (1972); Douglas y Peucker (1973) | `vectorizar/simplificar.rs` |
| Morphing por interpolación de coeficientes de Fourier, con alineación de inicio y sentido por mínimos cuadrados y ajuste fino con una parábola | Definiciones de libro (la DFT es lineal; interpolación parabólica de un mínimo) | `morph.rs`, `capas/trazo.rs` |
| Espacio de color Oklab | Björn Ottosson, "A perceptual color space for image processing" (2020); las matrices se publicaron en dominio público | `color.rs` |
| Curvas de easing: Bézier cúbica de (0, 0) a (1, 1) invertida en x por bisección; ease-in, ease-out y ease-in-out con los puntos de control de CSS | W3C, CSS Easing Functions Level 1 (los valores de las palabras clave) | `pistas.rs` |
| Lectura de OpenRaster: zip (directorio central, guardado o deflate) y `stack.xml` | Especificación de OpenRaster; formato ZIP de PKWARE (APPNOTE) | `ora.rs` |
| Inflado de una silueta por Poisson sobre una malla, con elementos finitos lineales (cotangentes y masa concentrada) y gradiente conjugado | La idea de inflar de Teddy (Igarashi y otros, 1999) y Monster Mash (Dvorožňák y otros, 2020), escrita desde la descripción; el método numérico es de libro | `volumen/malla.rs`, `volumen/inflado.rs` |
| Puntos de altura con spline de placa delgada | Duchon (1976) | `volumen/relieve.rs` |
| Oclusión por la profundidad contra su promedio | Luft, Colditz y Deussen, "Image Enhancement by Unsharp Masking the Depth Buffer" (2006) | `volumen/acabado.rs` |
| Pinceladas pegadas a la superficie, curvas, por el tensor de estructura | Meier, "Painterly Rendering for Animation" (1996); Hertzmann, "Painterly Rendering with Curved Brush Strokes of Multiple Sizes" (1998) | `volumen/pincel.rs` |
| Humo con *curl noise* | Bridson, Hourihan y Nordenstam, "Curl-Noise for Procedural Fluid Flow" (2007) | `capas/humo.rs` |

vtracer (MIT) y potrace (GPL-2.0-or-later) se revisaron en la iteración 2 y no se usan: ninguno garantiza un tope de N colores (RF-03), los dos trazan el borde de cada línea en vez de su eje, y vtracer usa funciones trigonométricas del sistema que pueden dar bits distintos entre plataformas.

## Imágenes de prueba

`muestras/` es del repo: las figuras y `gato-piezas.ora` salen de `examples/muestras.rs`, `ilustracion.jpg` es `ilustracion.png` guardada con Pillow, y `dresscat.png` y `remi/boceto.png` son dibujos de RemLam. Los demás `.ora` (`retrato.ora`, `remi/personaje.ora` y los cinco de `escena/`) los dibuja `taller/` por código; María Constantina, la de `escena/constantina-*.ora`, es un personaje de RemLam. No hay imágenes de terceros en el repo.

## Datos de terceros

| Archivo | Fuente | Licencia |
|---|---|---|
| `taller/datos/mano-derecha.json` | La mano derecha de la malla base, el esqueleto por defecto y sus pesos de MakeHuman (`makehuman/data/3dobjs/base.obj`, `rigs/default.mhskel` y `rigs/default_weights.mhw` en github.com/makehumancommunity/makehuman), recortada y pasada a los ejes de la mano por `taller/datos/makehuman.py` | CC0 1.0 (`LICENSE.ASSETS.md` de ese repo) |
| `taller/datos/brazo-derecho.json`, `crates/zootropo-core/tests/fixtures/mano.json` | El brazo derecho con su mano, de los mismos archivos de MakeHuman y por el mismo script; la segunda es la mano de arriba lista para el núcleo (`taller/datos/mano_fija.py`) | CC0 1.0 (`LICENSE.ASSETS.md` de ese repo) |

Las proporciones y la manera de pintar por planos se estudiaron en *Constructive Anatomy* de George B. Bridgman (1920, dominio público); no se copió ninguna imagen.

`muestras/externas/` está en `.gitignore`: son imágenes de terceros que se usan solo para probar en local con el banco (`examples/banco.rs`). No se suben ni se distribuyen.
