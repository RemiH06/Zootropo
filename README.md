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

La versión actual toma una figura en SVG, o una imagen PNG o JPG que vectoriza ella misma, calcula la transformada de Fourier discreta de cada contorno y la dibuja con epiciclos, los círculos giratorios cuyos radios y fases son los coeficientes. Con varias figuras, la primera se transforma en las siguientes (morphing): se interpolan los coeficientes de cada contorno, así que los círculos también cambian, y el color pasa de una figura a otra. Una línea de tiempo con keyframes anima cuánto se ha dibujado, cuántos círculos se usan y qué forma se ve, y el resultado sale a video desde la línea de comandos.

La vectorización tiene dos modos. **Regiones** reduce la imagen a N colores y traza el borde de cada región, para ilustraciones, siluetas y logos. **Línea** saca el eje central de cada trazo de un dibujo a mano, para que una línea sea un solo trazo y no dos bordes.

El render es determinista: dos corridas dan cuadros idénticos (mismo SHA-256), y el núcleo compilado a WASM da los mismos pixeles que el nativo. Por eso un proyecto puede renderizarse en otra máquina, o mostrarse en una vista previa, sin que cambie lo que se ve.

```diff
- Iteración 3 de 5: funciona solo por CLI. El editor llega en la siguiente.
- El video requiere ffmpeg en el PATH (con libx264 para MP4 y libsvtav1 para WebM).
```

## Instalación

1. Instala [Rust](https://rustup.rs) 1.87 o posterior y [ffmpeg](https://ffmpeg.org/download.html).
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

Con una imagen, primero conviene revisar la vectorización y luego crear el proyecto con los mismos parámetros:

```bash
./target/release/zootropo vectorizar muestras/ilustracion.png --colores 6 -o salidas/casa.svg
./target/release/zootropo nuevo muestras/ilustracion.png --colores 6 -o ejemplos/mi-casa.zoo.json
./target/release/zootropo nuevo muestras/dresscat.png --modo linea -o ejemplos/mi-gato.zoo.json
```

Con varias figuras, el proyecto dibuja la primera y la transforma en las demás, en orden:

```bash
./target/release/zootropo nuevo muestras/corazon.svg muestras/estrella.svg muestras/trebol.svg -o ejemplos/mi-morph.zoo.json
./target/release/zootropo render ejemplos/mi-morph.zoo.json --salida salidas/morph.mp4
```

4. Pruebas (la de video a 1080p va aparte porque tarda unos 30 s; la de tiempo de vectorización solo corre en release):

```bash
cargo test --release
cargo test --release -- --ignored
```

## Argumentos

`zootropo nuevo <figura.svg|imagen.png|imagen.jpg> [más figuras...]` crea un proyecto de una toma que dibuja la figura con epiciclos.

- `-o <ruta>` dónde guardar el proyecto (por omisión, junto a la primera figura con extensión `.zoo.json`).
- `--duracion <seg>` duración de la toma (10 s por omisión; la figura se termina de dibujar al 80 %).
- Con PNG o JPG acepta las opciones de vectorización (abajo), que quedan guardadas en el proyecto. Los trazos se dibujan uno tras otro y, en modo regiones, cada región con su color y rellena al terminar.
- Con varias figuras crea una capa `morph`: dibuja la primera en el 30 % del tiempo y reparte el resto entre las transformaciones, cada una con una pausa antes y después. Las figuras pueden mezclar SVG e imágenes, y una puede repetirse para regresar a ella. Cada figura conserva su color y se rellena a media opacidad (las regiones de una imagen, completas).

`zootropo vectorizar <imagen.png|imagen.jpg>` guarda las figuras en SVG para revisarlas antes de animar.

- `-o <salida.svg>` dónde guardarlo (por omisión, junto a la imagen).

Opciones de vectorización:

- `--modo regiones|linea` regiones traza el borde de cada región de color (por omisión); linea, el eje central de un dibujo de línea.
- `--colores <n>` regiones: colores de la paleta, de 2 a 16 (8 por omisión).
- `--umbral <u>` linea: luminancia de 0 a 1 bajo la cual un pixel es tinta (0.5).
- `--tolerancia <px>` distancia máxima al borde exacto al simplificar (1; 0.8 en linea).
- `--area-minima <px>` las manchas más chicas se absorben en su vecina; en linea también se rellenan los huecos chicos (16).
- `--con-fondo` regiones: traza también el color que domina el borde de la imagen, que por omisión se toma como papel.

`zootropo render <proyecto.zoo.json>` renderiza una toma sin interfaz.

- `--toma <id>` qué toma renderizar; se puede omitir si el proyecto tiene una sola.
- `--salida <video.mp4|video.webm>` codifica con ffmpeg: MP4 en H.264, WebM en AV1.
- `--cuadros <carpeta>` guarda cada cuadro como PNG (`000000.png`, `000001.png`...).
- `--resolucion <ANCHOxALTO>` cambia la resolución del proyecto (lados pares).
- `--fps <n>` cambia los cuadros por segundo del proyecto.

Sin `--salida` ni `--cuadros` solo calcula el hash. Siempre imprime el SHA-256 de todos los cuadros.

## Funciones

- Lectura de SVG con paths, figuras básicas (`rect`, `circle`, `ellipse`, `polygon`) y transformaciones; cada subtrazo es un contorno y cada path guarda su color.
- Lectura de PNG (con transparencia) y JPG, con decodificadores en Rust puro que dan los mismos pixeles en nativo y en WASM.
- Vectorización en modo regiones: cuantización a N colores con k-means sin azar, componentes conexas, absorción de manchas chicas y borde exacto de cada región con sus huecos. Una silueta de 1024 px vuelve con IoU de 0.997, y una imagen de 2048 px con 8 colores se vectoriza en 0.4 s.
- Vectorización en modo línea: umbral, limpieza de manchas y huecos, esqueleto de Guo-Hall, poda de espolones y unión de las ramas que siguen la misma dirección en cada cruce.
- Si se omite el color de fondo (el papel), el proyecto lo usa como color del lienzo.
- Orden de dibujo: cada trazo empieza cerca de donde terminó el anterior. En orden secuencial se dibujan uno tras otro, con epiciclos solo en el que está en curso.
- Relleno animable de las figuras cerradas y colores tomados de la fuente.
- Muestreo por longitud de arco; los trazos abiertos se recorren de ida y vuelta para cerrarlos sin salto.
- DFT directa con senos de `libm`: los mismos bits en Windows, Linux y WASM. Con K igual al número de muestras, la forma se reconstruye con error menor a 1e-6 px.
- Epiciclos visibles u ocultos por capa, con círculos, brazos y la punta que dibuja.
- Morphing entre cualquier número de formas, SVG o imágenes: cada forma se centra y escala, las figuras y sus contornos se emparejan por posición y tamaño, y lo que no tiene pareja se encoge y se desvanece (o aparece). Antes de mezclar, el contorno de llegada se invierte y se rota hasta quedar lo más cerca posible del de salida, con precisión menor a un pixel: un círculo rotado 90° e invertido no se mueve, y el corazón, la estrella y el trébol se transforman sin girar ni cruzarse.
- Color de cada figura interpolado en Oklab, para que el tono cambie con brillo parejo.
- Keyframes con curva lineal, escalón, ease-in, ease-out, ease-in-out o Bézier editable (como `cubic-bezier` de CSS) sobre el número de epiciclos, el avance del trazo, el grosor, la escala, el relleno y la forma (en morph).
- Formato de proyecto en JSON versionado (escenas, tomas y capas) que se guarda idéntico byte a byte al abrirlo y volverlo a guardar. Los assets van por referencia con su hash: si la figura cambia, el render se detiene en vez de dar otro resultado.
- Render por CLI a MP4 (H.264), WebM (AV1) y PNG, con memoria constante sin importar la duración. Los videos salen idénticos byte a byte entre corridas en la misma máquina.
- Figuras e imágenes de prueba generadas por código en `muestras/` (`cargo run -p zootropo-core --example muestras`), más un dibujo de línea hecho a mano.
- Banco de vectorización para cualquier carpeta de imágenes: lámina original | regiones | línea y tabla de tiempos y error (`cargo run --release -p zootropo-core --example banco -- <carpeta> <salida>`). Con fotos de miles de regiones, vectorizar tarda menos de 0.2 s y el render de 10 s a 1080p menos de un minuto.

## Funciones futuras

- Editor en Tauri con línea de tiempo y vista previa con el mismo núcleo en WASM (iteración 4).
- Render por lotes de varias escenas y tomas en otra máquina, con el mismo resultado (iteración 5).
- Trazo vivo: línea que tiembla, pasadas de pintura y textura de crayón, deterministas por semilla.
- Del dibujo al volumen: dar apariencia 3D a un dibujo con geometría y luz para redibujarlo desde otros ángulos.

## Autoría

por RemLam ([@RemiH06](https://github.com/RemiH06))
