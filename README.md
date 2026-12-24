![Made with Rust](https://raw.githubusercontent.com/RemiH06/ReadMyWidgets/main/badges/made-with-rust.svg)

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

La versión actual toma una figura en SVG, o una imagen PNG o JPG que vectoriza ella misma, calcula la transformada de Fourier discreta de cada contorno y la dibuja con epiciclos, los círculos giratorios cuyos radios y fases son los coeficientes. Con varias figuras, la primera se transforma en las siguientes (morphing): se interpolan los coeficientes de cada contorno, así que los círculos también cambian, y el color pasa de una figura a otra. Una línea de tiempo con keyframes y curvas anima cuánto se ha dibujado, cuántos círculos se usan, qué forma se ve, dónde está, cómo gira y de qué color es. Se edita en un editor de escritorio con vista previa en vivo o a mano en el archivo del proyecto, y sale a video desde el editor o la línea de comandos.

La vectorización tiene dos modos. **Regiones** reduce la imagen a N colores y traza el borde de cada región, para ilustraciones, siluetas y logos. **Línea** saca el eje central de cada trazo de un dibujo a mano, para que una línea sea un solo trazo y no dos bordes.

El render es determinista: dos corridas dan cuadros idénticos (mismo SHA-256), y el núcleo compilado a WASM da los mismos pixeles que el nativo. Por eso un proyecto puede renderizarse en otra máquina, o mostrarse en una vista previa, sin que cambie lo que se ve.

Desde la v2, una capa `volumen` convierte un personaje dibujado en capas (una por pieza) en un muñeco con volumen que gira, con luz pintada y pinceladas que siguen la forma, y hay capas de humo y de desierto hechas por fórmula. Los personajes y escenas de ejemplo se dibujan por código en `taller/`, un paquete de Python.

Estructura del repo:

- `crates/zootropo-core`: el núcleo. `proyecto.rs` lee y guarda el formato; `render.rs` ordena y compone las capas; `capas.rs` define el contrato que cumple cada tipo de capa, y cada tipo vive en su módulo de `capas/` (`trazo.rs` para Fourier y morph, `volumen.rs`, `humo.rs`, `dunas.rs`). El motor de los muñecos está en `volumen/` (piezas, inflado, pose, cuadro por pasos, rasterizado por franjas, acabado y pinceladas).
- `crates/zootropo-cli`: el binario `zootropo`. `crates/zootropo-wasm`: el núcleo para el navegador.
- `contrato/`: el contrato de efectos por cuadro, copiado de Proun (ver `contrato/ORIGEN.md`).
- `editor/`: editor de escritorio (Tauri 2 y React).
- `taller/`: biblioteca de dibujo por código (paleta, lienzo, pincel, figura, ropa, cara, manos, caminata, actuación y armado de proyectos), con `personajes/` y `escenas/`.
- `ejemplos/`: proyectos y lotes. `muestras/`: entradas (SVG, PNG, JPG y `.ora`). `scripts/`: render remoto, WASI y memoria.

```diff
- v1 cerrada y v2 en curso: el formato puede cambiar de versión (hoy la 12; las anteriores se abren y se migran).
- El video requiere ffmpeg en el PATH (con libx264 para MP4, libsvtav1 para WebM, libvpx-vp9 para WebM con alfa y prores_ks para MOV).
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

Varias tomas de uno o más proyectos se renderizan en una sola corrida con un archivo de lote. `ejemplos/escenas.zoo.json` tiene 2 escenas y 3 tomas, y `ejemplos/escenas.lote.json` las manda a video:

```bash
./target/release/zootropo lote ejemplos/escenas.lote.json --reporte salidas/lote/reporte.json
```

Una capa `volumen` es un muñeco de piezas: cada una es la silueta de un PNG inflada, y el muñeco gira en 3D con luz por bandas y contorno. `importar` lo arma desde un `.ora` de Krita (una pieza por capa; las que se llaman «detalle…» se pegan en la pieza de abajo) o desde una carpeta de PNG. No copia nada: cada pieza se lee de su capa en el `.ora`, donde esté, así que el proyecto y el dibujo van en la misma unidad de disco:

```bash
./target/release/zootropo importar muestras/remi/personaje.ora -o ejemplos/mi-personaje.zoo.json
./target/release/zootropo render ejemplos/mi-personaje.zoo.json --salida salidas/personaje.mp4
```

Si guardas cambios en el dibujo, el render se detiene hasta que uses `actualizar` (una vez por cada toma donde salga). Cambia el dibujo en el proyecto y conserva los ajustes de cada pieza (a qué va cosida, perfil, pivote, puntos de altura y keyframes). Las piezas se reconocen por el nombre de su capa:

```bash
./target/release/zootropo actualizar ejemplos/mi-personaje.zoo.json muestras/remi/personaje.ora
```

Con `"acabado": "pintado"` (el de los personajes recién importados) la luz se calcula sobre la figura completa: las piezas se hacen sombra entre sí, comparten volumen y la línea toma su color. Con `"pinceladas": 1` además se pinta con trazos que siguen la forma y se mueven con ella (de 0.25, finas, a 4, gruesas; sin el campo, ninguna). Sin `acabado`, cada pieza se ilumina sola. `ejemplos/retrato.zoo.json` es el ejemplo más detallado (`taller/personajes/retrato.py`).

`ejemplos/azotea.zoo.json` es una escena completa (`taller/escenas/azotea.py`): un personaje que toma un sorbo, voltea y habla, la ciudad al atardecer y humo. El script guarda sus dibujos como `.ora` en `muestras/escena/`, que también abre Krita, y arma el proyecto. Usa más cosas del formato:

- Capas `humo`: una columna de bocanadas que sube, se enrosca y se ilumina por tonos. Con `ritmo` bajo y `radio` grande sale el humo de una chimenea; al revés, el vapor de una taza. `cadencia` son los dibujos por segundo (12: a doses).
- Pistas `visible` sobre un detalle: lo muestran o lo esconden. Dos dibujos de párpado bastan para un parpadeo, y seis bocas para una frase.
- Pistas `mueve_x` y `mueve_y`: corren una pieza, con todo lo que lleva cosido, o un detalle. Van en pixeles del dibujo.
- `recorte` en un detalle: solo se ve dentro de otro. Con el iris recortado por el ojo y las dos pistas de arriba, el personaje mira a donde sea.
- `color_luz` en el acabado pintado: de qué color es la luz.

`ejemplos/desierto.zoo.json` son tres tomas de una caminante en un desierto (`taller/escenas/desierto.py`; el personaje es de Remi). Agrega:

- Capas `dunas`: terreno, sol, bruma y arena en el aire por fórmula, en metros. Con `figura` y `distancia`, una capa `volumen` le hace sombra a la arena.
- `onda` en una pieza: ondea como tela desde su pivote. Sus pistas `onda` y `dobla` le quitan el viento o la doblan.
- `cine` en una toma: resplandor, viñeta, grano y contraste sobre el cuadro ya compuesto.

`ejemplos/volumen.zoo.json` es el gato como una sola pieza; con `--transparente` sale con alfa.

Para compilar, probar o renderizar en otra máquina con Rust por SSH, sobre una copia de los cambios locales: `scripts/remoto.sh 'cargo test --release --workspace'` (con `-t ruta` trae un resultado).

Para comprobar que otra máquina da los mismos cuadros: `./target/release/zootropo lote ejemplos/control.lote.json`. Cada trabajo trae el hash que debe dar y el comando falla si alguno cambia.

4. Pruebas (la de video a 1080p va aparte porque tarda unos 30 s; la de tiempo de vectorización solo corre en release; `--include-ignored` corre todo, con el control de hashes):

```bash
cargo test --release
cargo test --release -- --include-ignored
```

### Taller (Python)

Los personajes y escenas de ejemplo (`retrato`, `azotea`, `desierto`, el personaje de Remi) se dibujan con código en `taller/`, que escribe sus capas como `.ora` en `muestras/` y arma el proyecto en `ejemplos/`. Necesita Python 3.13 con [Pillow](https://python-pillow.org), más [numpy](https://numpy.org) y [scipy](https://scipy.org) para el personaje de Remi (que parte su boceto en piezas), en las versiones fijas de `requirements.txt`: otra versión de Pillow puede dar otros bytes, y los `.ora` versionados dejarían de coincidir. El retrato arma su proyecto con `target/release/zootropo.exe importar` (ruta de Windows): antes, `cargo build --release`. Azotea y desierto escriben su proyecto directo.

`taller` es un paquete: se corre con `python -m` desde la raíz del repo, no desde su carpeta.

```bash
pip install -r requirements.txt
python -m taller.escenas.azotea          # muestras/escena/azotea-*.ora y ejemplos/azotea.zoo.json
python -m taller.escenas.desierto        # tres tomas de Constantina
python -m taller.personajes.retrato      # muestras/retrato.ora y ejemplos/retrato.zoo.json
python -m taller.personajes.constantina busto salida.png   # vista previa de una pieza
python -m taller.pruebas                 # dos figuras distintas caminan sin que el pie resbale
```

Regenerar las tres escenas da los mismos archivos byte por byte: `git diff --exit-code` después de correrlas sirve de control de la biblioteca.

### Editor

Necesita además [Node.js](https://nodejs.org) 24 o posterior, el destino `wasm32-unknown-unknown` de Rust y, en Windows, WebView2 (ya viene en Windows 11).

```bash
rustup target add wasm32-unknown-unknown
cd editor
npm install
npm run tauri dev      # abre el editor (compila el núcleo a WASM antes)
npm run tauri build    # instalador en editor/src-tauri/target/release/bundle/
```

Pruebas del editor: `npm test` (lógica, historial y curvas contra el núcleo en WASM) y `npm run e2e` (punta a punta en Chrome: arma un clip y un muñeco desde cero, abre un proyecto, compara la vista previa con el núcleo, mide latencia y fps, y arma un clip de morphing desde la interfaz). `npm run banco -- <proyecto> <toma> [ANCHOxALTO]` mide los fps del núcleo en WASM y da el hash de los cuadros, que coincide con el de `zootropo render`.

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

En el editor, la barra de arriba crea, abre, guarda y exporta; a la izquierda van las figuras, las escenas y tomas, y las capas; a la derecha, el inspector de la capa y del keyframe elegidos; abajo, la línea de tiempo. Cada parámetro animable tiene un botón de keyframe que lo anima desde el cuadro actual; con la pista creada, cambiar el valor en otro cuadro agrega otro keyframe. En la línea de tiempo, doble clic en un carril pone un keyframe, y uno elegido se arrastra, se mueve un cuadro con las flechas o se borra con Supr. Atajos: Espacio reproduce, ← y → avanzan un cuadro, Ctrl+Z y Ctrl+Y deshacen y rehacen, Ctrl+S guarda.

`zootropo render <proyecto.zoo.json>` renderiza una toma sin interfaz.

- `--toma <id>` qué toma renderizar; se puede omitir si el proyecto tiene una sola.
- `--salida <video.mp4|video.webm|video.mov>` codifica con ffmpeg: MP4 en H.264, WebM en AV1, MOV en ProRes 4444.
- `--cuadros <carpeta>` guarda cada cuadro como PNG (`000000.png`, `000001.png`...).
- `--resolucion <ANCHOxALTO>` cambia la resolución del proyecto (lados pares).
- `--fps <n>` cambia los cuadros por segundo del proyecto.
- `--transparente` deja fuera el fondo del proyecto y guarda el canal alfa, para componer el render encima de otra cosa en After Effects, DaVinci, Premiere o una página web. Sirve con `--cuadros` (PNG), `.mov` (ProRes 4444) y `.webm` (que entonces va en VP9, porque los navegadores no reproducen AV1 con alfa). MP4 no guarda alfa.

Sin `--salida` ni `--cuadros` solo calcula el hash. Siempre imprime el SHA-256 de todos los cuadros.

`zootropo filtrar <entrada> <salida> --finish efectos.json` pone efectos sobre algo que ya existe: de un PNG o JPG sale un PNG; de un video, un `.mp4`, `.webm` o `.mov` con el mismo audio. `efectos.json` es el objeto `finish` del contrato:

```json
{ "vignette": 0.45, "grain": 0.2 }
```

- Hoy: `brightness`, `contrast`, `saturation`, `vignette`, `grain`, `shift`, `halftone` y `dither`, en ese orden (el del contrato). Los demás del contrato se rechazan hasta que existan.
- `--semilla <n>` la del grano (0); además cambia con el número de cuadro.
- `--crf <n>` y `--preset <nombre>` van al codificador (por omisión, 18 y `medium` en MP4).

La misma entrada da el mismo SHA-256, en nativo y en WASM. `zootropo efectos --json` imprime el schema.

`zootropo lote <lote.json>` renderiza varias tomas en una corrida. El lote es JSON con sus rutas relativas a él:

```json
{
  "version": 1,
  "trabajos": [
    { "proyecto": "escenas.zoo.json", "toma": "morph", "salida": "../salidas/lote/morph.mp4" },
    { "proyecto": "escenas.zoo.json", "toma": "dresscat", "cuadros": "../salidas/lote/dresscat", "resolucion": [960, 540], "fps": 12 }
  ]
}
```

Cada trabajo lleva `proyecto` y, si el proyecto tiene más de una toma, `toma`; `salida`, `cuadros`, `resolucion`, `fps` y `transparente` (`true` o `false`) funcionan como en `render`. Con `sha256`, la toma falla si sus cuadros no dan ese hash; así, `ejemplos/control.lote.json` comprueba que un cambio en el código no movió ni un pixel. Si una toma falla, el error se anota y siguen las demás; al final, el código de salida dice si alguna falló.

- `--reporte <reporte.json>` guarda por toma si salió, el error, los cuadros, la resolución, los fps, el SHA-256 y los segundos que tardó.
- `--empacar <carpeta>` no renderiza: copia el lote, sus proyectos y sus assets a la carpeta con la misma disposición (verificando cada hash) e imprime dónde quedó el lote dentro. Las rutas del lote deben ser relativas.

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
- Keyframes con curva lineal, escalón, ease-in, ease-out, ease-in-out o Bézier editable (como `cubic-bezier` de CSS) sobre el número de epiciclos, el avance del trazo, el grosor, la escala, la posición, la rotación, el relleno, el color (mezclado en Oklab) y la forma (en morph).
- Panel de piezas en el editor: importa un personaje por capas (con los padres ya propuestos), se eligen las piezas y se arrastran su pivote y sus puntos de altura sobre el dibujo plano, y la vista 3D se gira con el ratón para revisarla sin tocar la animación. Exporta con o sin fondo.
- Editor de escritorio (Tauri y React) con línea de tiempo, inspector, editor de curvas con asas, deshacer y rehacer, y vista previa que usa el mismo núcleo compilado a WASM: el cuadro del lienzo es idéntico al del render final a la misma resolución. En Aerilate, un cambio se ve en menos de 50 ms a 1080p y la vista previa reproduce el corazón con 1024 epiciclos a 24 fps (36 fps de capacidad), repartiendo los cuadros entre varios workers.
- El editor no toca el disco por su cuenta: los diálogos los abre el proceso de Rust, y una figura solo se lee si su SHA-256 coincide con el del proyecto. Exporta con el mismo código que `zootropo render`, así que da el mismo hash.
- Formato de proyecto en JSON versionado (escenas, tomas y capas) que se guarda idéntico byte a byte al abrirlo y volverlo a guardar. Los assets van por referencia con su hash, y con `capa` apuntan a una capa de un `.ora`: si la figura cambia, el render se detiene en vez de dar otro resultado.
- Render por CLI a MP4 (H.264), WebM (AV1) y PNG, con memoria constante sin importar la duración. Los videos salen idénticos byte a byte entre corridas en la misma máquina.
- Video con transparencia para componer: MOV en ProRes 4444 (el intermedio de After Effects, DaVinci y Premiere), WebM en VP9 con alfa (para la web) y PNG con alfa.
- Render por lotes con reporte en JSON y paquete portátil para correrlo en otra máquina. Las 3 tomas de `ejemplos/escenas.zoo.json` dan los mismos cuadros (mismo SHA-256) en un Intel Core i3-1115G4 y en un AMD Ryzen 7 5700X, los dos con Windows 11 (los archivos de video pueden diferir entre versiones de ffmpeg; los cuadros no).
- Piezas con volumen (v2): importa capas de Krita (`.ora`) o PNG como piezas, pega los ojos y la boca como calcomanía que sigue la superficie y pone cada pieza delante de las de abajo para que de frente se vea el dibujo. Las piezas se cosen a su padre (la cabeza al cuerpo) y giran sobre su pivote con keyframes, sin despegarse. Puntos de altura puestos a mano sacan o hunden el frente de una pieza: una panza, una nariz. Cada pieza elige su forma: globo (Poisson), bisel (cara plana con orilla redonda, para ropa o zapatos) o lámina. Cada silueta se triangula siguiendo su contorno, se infla resolviendo una ecuación de Poisson sobre la malla (un disco da una semiesfera con menos de 1 % de error) y se dibuja con un rasterizador propio en CPU con z-buffer, 9 muestras por pixel, bandas de luz, brillo, luz de borde y contorno de casco invertido. Giro, inclinación y dirección de la luz son animables. Mismo hash en nativo y en WASM; 0.26 a 0.47 s por cuadro a 1080p. Lámina de giros en `salidas/volumen/` (`cargo run --release -p zootropo-core --example volumen`).
- Figuras e imágenes de prueba generadas por código en `muestras/` (`cargo run -p zootropo-core --example muestras`), más un dibujo de línea hecho a mano.
- Banco de vectorización para cualquier carpeta de imágenes: lámina original | regiones | línea y tabla de tiempos y error (`cargo run --release -p zootropo-core --example banco -- <carpeta> <salida>`). Con fotos de miles de regiones, vectorizar tarda menos de 0.2 s y el render de 10 s a 1080p menos de un minuto.

## Funciones futuras

- Caminata que baja la cadera o acorta el paso cuando la zancada no alcanza, y manos con poses con nombre.
- Guía de estilo y biblioteca de movimientos, manos y caras con parámetros.
- Más filtros por cuadro del contrato de Proun: LUT, kernels y Kuwahara.
- Trazo vivo: línea que tiembla, pasadas de pintura y textura de crayón, deterministas por semilla.
- Personajes con volumen: puntos de vista más allá de ±30° con una hoja de modelo, y piezas que se doblan.

## Autoría

por RemLam ([@RemiH06](https://github.com/RemiH06))
