"""El personaje desarmado de la muestra de Kenney Modular Characters (CC0) en capas.

`sample.png` es la imagen de muestra del paquete (https://kenney.nl/assets/modular-characters,
dominio público). Cada pieza es una mancha que no es fondo azul; se escala ×4 y va
a su capa, en el orden de abajo a arriba de un muñeco. Sale `kenney.ora`.

    python muestras/kenney/partir.py
"""
import io
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

AQUI = Path(__file__).parent
ESCALA = 4
x0, y0, x1, y1 = 570, 40, 880, 450
fig = Image.open(AQUI / "sample.png").convert("RGB").crop((x0, y0, x1, y1))
fig = fig.resize((fig.width * ESCALA, fig.height * ESCALA), Image.LANCZOS)
a = np.array(fig).astype(int)
r, g, b = a[..., 0], a[..., 1], a[..., 2]
fondo = (b - g > 40) & (b - r > 80)
lab, _ = ndi.label(~fondo)


def en(x, y):
    """La pieza más presente cerca de este punto de `sample.png` (±6 px)."""
    cx, cy, r = (x - x0) * ESCALA, (y - y0) * ESCALA, 6 * ESCALA
    ventana = lab[cy - r : cy + r, cx - r : cx + r]
    ids, cuentas = np.unique(ventana[ventana > 0], return_counts=True)
    return lab == ids[np.argmax(cuentas)]


# De abajo a arriba, con un punto de cada pieza en coordenadas de `sample.png`.
piezas = [
    ("pierna izquierda", (679, 370)), ("pierna derecha", (755, 370)),
    ("zapato izquierdo", (662, 425)), ("zapato derecho", (772, 425)),
    ("cadera", (717, 315)), ("cuello", (717, 205)), ("torso", (717, 260)),
    ("brazo izquierdo", (636, 255)), ("brazo derecho", (797, 255)),
    ("mano izquierda", (597, 306)), ("mano derecha", (837, 306)),
    ("cabeza", (717, 150)), ("pelo", (719, 85)),
]
capas = []
for nombre, (x, y) in piezas:
    m = en(x, y)
    rgba = np.zeros((*m.shape, 4), np.uint8)
    rgba[m, :3] = a[m]
    rgba[m, 3] = 255
    capas.append((nombre, rgba))

h, w = lab.shape
xml = [f'<?xml version="1.0" encoding="UTF-8"?>\n<image version="0.0.3" w="{w}" h="{h}">\n <stack>']
with zipfile.ZipFile(AQUI / "kenney.ora", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr(zipfile.ZipInfo("mimetype"), "image/openraster")
    archivos = []
    for i, (nombre, rgba) in enumerate(reversed(capas)):
        buf = io.BytesIO()
        Image.fromarray(rgba, "RGBA").save(buf, "PNG")
        archivos.append((f"data/{i:02}.png", buf.getvalue()))
        xml.append(f'  <layer name="{nombre}" src="data/{i:02}.png" x="0" y="0" visibility="visible"/>')
    xml.append(" </stack>\n</image>\n")
    z.writestr("stack.xml", "\n".join(xml))
    for nombre, datos in archivos:
        z.writestr(nombre, datos)
print(f"{len(capas)} capas -> {AQUI / 'kenney.ora'}")
