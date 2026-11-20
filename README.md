![Made with Rust](https://forthebadge.com/images/badges/made-with-rust.svg)

```ascii
███████╗ ██████╗  ██████╗ ████████╗██████╗  ██████╗ ██████╗  ██████╗
╚══███╔╝██╔═══██╗██╔═══██╗╚══██╔══╝██╔══██╗██╔═══██╗██╔══██╗██╔═══██╗
  ███╔╝ ██║   ██║██║   ██║   ██║   ██████╔╝██║   ██║██████╔╝██║   ██║
 ███╔╝  ██║   ██║██║   ██║   ██║   ██╔══██╗██║   ██║██╔═══╝ ██║   ██║
███████╗╚██████╔╝╚██████╔╝   ██║   ██║  ██║╚██████╔╝██║     ╚██████╔╝
╚══════╝ ╚═════╝  ╚═════╝    ╚═╝   ╚═╝  ╚═╝ ╚═════╝ ╚═╝      ╚═════╝

       Imagen y animación con algoritmos clásicos          by RemLam (@RemiH06)          version 0.1.0
```

![GPL-3.0](https://img.shields.io/badge/License-GPLv3-blue.svg?style=for-the-badge)

---

## Descripción general

**Zootropo** es un taller de imagen y animación hecho con matemáticas y algoritmos clásicos, sin IA generativa. El nombre viene del zoótropo, el aparato de antes del cine que crea movimiento con dibujos hechos a mano y un mecanismo simple. Aquí el mecanismo es el código: series de Fourier, vectorización, kernels y geometría. Cada efecto es explicable y reproducible: el mismo proyecto da los mismos pixeles.

La versión actual toma una figura en SVG, calcula la transformada de Fourier discreta de cada contorno y la dibuja con epiciclos, los círculos giratorios cuyos radios y fases son los coeficientes. Una línea de tiempo con keyframes anima cuánto se ha dibujado y cuántos círculos se usan, y el resultado sale a video desde la línea de comandos.

El render es determinista: dos corridas dan cuadros idénticos (mismo SHA-256), y el núcleo compilado a WASM da los mismos pixeles que el nativo. Por eso un proyecto puede renderizarse en otra máquina, o mostrarse en una vista previa, sin que cambie lo que se ve.

```diff
- Iteración 1 de 5: solo lee SVG y funciona por CLI. La vectorización de PNG/JPG, el morphing y el editor llegan en las siguientes.
- El video requiere ffmpeg en el PATH (con libx264 para MP4 y libsvtav1 para WebM).
```

## Instalación

1. Instala [Rust](https://rustup.rs) 1.85 o posterior y [ffmpeg](https://ffmpeg.org/download.html).
2. Clona el repo y compila:

```bash
git clone https://github.com/RemiH06/Zootropo.git
cd Zootropo
cargo build --release
```

3. Crea un proyecto a partir de una figura y renderízalo:

```bash
./target/release/zootropo nuevo muestras/corazon.svg -o ejemplos/mi-corazon.zoo.json
./target/release/zootropo render ejemplos/mi-corazon.zoo.json --salida salidas/corazon.mp4
```

4. Pruebas (la de video a 1080p va aparte porque tarda unos 30 s):

```bash
cargo test --release
cargo test --release -- --ignored
```

## Argumentos

`zootropo nuevo <figura.svg>` crea un proyecto de una toma que dibuja la figura con epiciclos.

- `-o <ruta>` dónde guardar el proyecto (por omisión, junto a la figura con extensión `.zoo.json`).
- `--duracion <seg>` duración de la toma (10 s por omisión; la figura se termina de dibujar al 80 %).

`zootropo render <proyecto.zoo.json>` renderiza una toma sin interfaz.

- `--toma <id>` qué toma renderizar; se puede omitir si el proyecto tiene una sola.
- `--salida <video.mp4|video.webm>` codifica con ffmpeg: MP4 en H.264, WebM en AV1.
- `--cuadros <carpeta>` guarda cada cuadro como PNG (`000000.png`, `000001.png`...).
- `--resolucion <ANCHOxALTO>` cambia la resolución del proyecto (lados pares).
- `--fps <n>` cambia los cuadros por segundo del proyecto.

Sin `--salida` ni `--cuadros` solo calcula el hash. Siempre imprime el SHA-256 de todos los cuadros.

## Funciones

- Lectura de SVG con paths, figuras básicas (`rect`, `circle`, `ellipse`, `polygon`) y transformaciones; cada subtrazo es un contorno.
- Muestreo por longitud de arco; los trazos abiertos se recorren de ida y vuelta para cerrarlos sin salto.
- DFT directa con senos de `libm`: los mismos bits en Windows, Linux y WASM. Con K igual al número de muestras, la forma se reconstruye con error menor a 1e-6 px.
- Epiciclos visibles u ocultos por capa, con círculos, brazos y la punta que dibuja.
- Keyframes lineales y de escalón sobre el número de epiciclos, el avance del trazo, el grosor y la escala.
- Formato de proyecto en JSON versionado (escenas, tomas y capas) que se guarda idéntico byte a byte al abrirlo y volverlo a guardar. Los assets van por referencia con su hash: si la figura cambia, el render se detiene en vez de dar otro resultado.
- Render por CLI a MP4 (H.264), WebM (AV1) y PNG, con memoria constante sin importar la duración. Los videos salen idénticos byte a byte entre corridas en la misma máquina.
- Cuatro figuras de prueba generadas por código en `muestras/` (`cargo run -p zootropo-core --example muestras`).

## Funciones futuras

- Vectorización de PNG y JPG: cuantizar colores, trazar regiones y simplificar (iteración 2).
- Morphing entre contornos interpolando sus coeficientes, con alineación automática de inicio y sentido (iteración 3).
- Editor en Tauri con línea de tiempo, curvas de easing y vista previa con el mismo núcleo en WASM (iteración 4).
- Render por lotes de varias escenas y tomas en otra máquina, con el mismo resultado (iteración 5).
- Del dibujo al volumen: dar apariencia 3D a un dibujo con geometría y luz para redibujarlo desde otros ángulos.

## Autoría

por RemLam ([@RemiH06](https://github.com/RemiH06))
