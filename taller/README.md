# Taller

Prototipos nativos en Odin para probar algoritmos en vivo antes de decidir si entran al núcleo (`plan.md` §6). No son parte del producto: no los usa el CLI ni el editor.

**Versión fija de Odin:** `dev-2026-11a` (`odin version` → `dev-2026-11-nightly:9a69916`), instalada con `winget install odin-lang.Odin --version dev-2026-11a`. Odin no tiene versión 1.0; si una nueva rompe el taller, se vuelve a esta.

## P1 · Del dibujo al volumen (pasos 1 a 3)

Silueta → transformada de distancia → altura → normales → sombreado por bandas con luz movible (pasos 1 y 2). La altura como malla 3D cerrada, con la espalda en espejo, que la cámara rodea (paso 3).

Se compila desde la raíz del repo; el `.exe` se puede abrir con doble clic (busca `muestras/` subiendo desde su carpeta):

```bash
odin build taller/p1 -o:speed -out:taller/p1/p1.exe
taller/p1/p1.exe                          # ventana con controles
taller/p1/p1.exe dibujo.png               # agrega una imagen propia (tinta oscura sobre claro o con transparencia)
taller/p1/p1.exe -lamina salidas/taller   # lámina de todas las figuras, tabla de tiempos y sale
taller/p1/p1.exe -lamina3d salidas/taller # la malla de cada figura girada de -90° a 90° y sale
taller/p1/p1.exe -medir                   # 300 cuadros de relieve y 300 de malla sin tope; imprime fps y guarda captura
```

En la ventana: en "Relieve", arrastrar sobre la figura mueve la luz; en "Malla 3D", la rodea (con "Limitar a ±30°" o sin límite).

| Archivo | Qué hace |
|---|---|
| `silueta.odin` | Siluetas (de imagen por umbral o generadas), transformada de distancia euclidiana exacta (Felzenszwalb y Huttenlocher), Poisson por gradiente conjugado y los tres perfiles de altura. |
| `sombreado.odin` | Normales por diferencias centrales y sombreado por bandas, brillo especular, luz de borde y contorno. |
| `malla.odin` | Malla cerrada (frente z = h, espalda z = −h, cosidas en el contorno con z = 0), shader de bandas en GLSL y contorno de casco invertido. |
| `main.odin` | Ventana con raylib y raygui, láminas y medición. |

La interfaz usa raygui en vez de microui (`plan.md` decía raylib y microui): raygui viene con raylib en `vendor:raylib` y dibuja sus controles solo, mientras que microui pide escribir aparte el dibujo de sus comandos con raylib.

Hallazgos en `plan.md` §8 (avance de P1).
