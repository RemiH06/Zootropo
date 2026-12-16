"""Del boceto de líneas de Remi (Paint) a capas de piezas para Zootropo v2.

Las regiones que el trazo cierra (con el trazo engrosado 6 px para tapar huecos) dan
cabello, cabeza, mangas, piernas y zapatos; la camisa y la bata, cuyas líneas quedan
abiertas, van como polígonos trazados a mano sobre el boceto. Cada pieza se ensancha
para cubrir la línea y encimarse con sus vecinas; las líneas de la cara quedan como
detalles. Sale `personaje.ora`, de la capa de arriba a la de abajo como en Krita.

    python muestras/remi/colorear.py
"""
import io
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ndi

AQUI = Path(__file__).parent
linea = np.array(Image.open(AQUI / "boceto.png"))[..., 3]
H, W = linea.shape
tinta = linea > 100
CIERRE = 6
lab, _ = ndi.label(~ndi.binary_dilation(tinta, iterations=CIERRE))


def region_en(*puntos):
    """Unión de las regiones que contienen estos puntos (x, y)."""
    m = np.zeros_like(tinta)
    for x, y in puntos:
        assert lab[y, x] != 0, f"({x}, {y}) cae en la línea"
        m |= lab == lab[y, x]
    return m


def poligono(puntos):
    im = Image.new("L", (W, H), 0)
    ImageDraw.Draw(im).polygon(puntos, fill=255)
    return np.array(im) > 0


def pieza(m, extra=CIERRE + 3):
    """Rellena huecos y crece para tapar la línea y encimarse con la vecina."""
    return ndi.binary_dilation(ndi.binary_fill_holes(m), iterations=extra)


def caja(x0, y0, x1, y1):
    m = np.zeros_like(tinta)
    m[y0:y1, x0:x1] = True
    return m


fondo = lab == lab[0, 0]
mascaras = {}

# Cabello: todo lo encerrado arriba de los lentes que no es cara ni lente.
cara = region_en((560, 560))
lentes = region_en((460, 315), (640, 330))
arriba = np.zeros_like(tinta)
arriba[:390] = True
mascaras["cabello"] = pieza((lab > 0) & ~fondo & arriba & ~cara & ~lentes)
mascaras["cabeza"] = pieza(cara | lentes)

# El torso completo: lo que tapa la bata no está en el boceto, pero sin él el personaje
# no tiene cuerpo visto de lado. De frente solo se ve entre las dos mitades.
mascaras["camisa"] = pieza(poligono([(492, 612), (640, 606), (672, 700), (694, 800), (700, 900), (676, 948), (470, 948), (446, 900), (452, 800), (470, 700)]), 3)
mascaras["bata izquierda"] = pieza(poligono([(468, 604), (562, 612), (548, 700), (525, 800), (503, 920), (497, 962), (445, 958), (398, 945), (412, 880), (428, 800), (448, 700)]), 3)
mascaras["bata derecha"] = pieza(poligono([(580, 612), (658, 596), (708, 700), (758, 800), (803, 902), (810, 945), (735, 1002), (643, 1002), (630, 940), (604, 800)]), 3)
mascaras["manga izquierda"] = pieza(region_en((385, 965), (390, 1075)))
mascaras["manga derecha"] = pieza(region_en((860, 970)))

piernas = region_en((515, 1090))
zapato_arriba = caja(0, 1192, W, H)
mitad = caja(0, 0, 555, H)
mascaras["pierna izquierda"] = pieza(piernas & mitad)
mascaras["pierna derecha"] = pieza(piernas & ~mitad)
mascaras["zapato izquierdo"] = pieza((piernas & zapato_arriba & mitad) | region_en((500, 1255)))
mascaras["zapato derecho"] = pieza((piernas & zapato_arriba & ~mitad) | region_en((700, 1262)))

colores = {
    "cabello": (58, 51, 80),
    "cabeza": (239, 198, 164),
    "camisa": (125, 159, 200),
    "bata izquierda": (236, 235, 230),
    "bata derecha": (236, 235, 230),
    "manga izquierda": (226, 225, 220),
    "manga derecha": (226, 225, 220),
    "pierna izquierda": (84, 90, 112),
    "pierna derecha": (84, 90, 112),
    "zapato izquierdo": (58, 46, 42),
    "zapato derecho": (58, 46, 42),
}


def capa_plana(m, rgb):
    a = np.zeros((H, W, 4), np.uint8)
    a[m] = (*rgb, 255)
    return a


def detalle(zona, rellenos=()):
    """Las líneas originales de una zona, con rellenos (máscara, color) debajo."""
    a = np.zeros((H, W, 4), np.uint8)
    for m, rgb in rellenos:
        a[m] = (*rgb, 255)
    sobre = zona & (linea > 0)
    alfa = linea[sobre].astype(np.uint16)
    debajo = a[sobre][:, 3].astype(np.uint16)
    for k, c in enumerate((42, 32, 48)):
        a[..., k][sobre] = ((c * alfa + a[..., k][sobre] * (255 - alfa)) // 255).astype(np.uint8)
    a[..., 3][sobre] = np.maximum(alfa, debajo).astype(np.uint8)
    return a


# La boca cerrada y llena: fondo blanco para los dientes.
dientes = ndi.binary_fill_holes(ndi.binary_dilation(tinta & caja(440, 445, 630, 530), iterations=3))
detalles = {
    "detalle lentes": detalle(caja(392, 240, 700, 392), [(ndi.binary_dilation(lentes, iterations=CIERRE), (216, 238, 245))]),
    "detalle nariz": detalle(caja(512, 355, 560, 440)),
    "detalle boca": detalle(caja(440, 445, 630, 530), [(dientes, (250, 248, 240))]),
}

# De abajo a arriba (el orden del dibujo); el .ora va al revés.
orden = [
    "pierna izquierda", "pierna derecha", "zapato izquierdo", "zapato derecho", "camisa",
    "bata izquierda", "bata derecha", "manga izquierda", "manga derecha", "cabeza", "cabello",
]
# Los detalles van justo encima de la cabeza: se pegan a la pieza de abajo, y el
# cabello, encima de todo, tapa la frente.
capas = [(n, capa_plana(mascaras[n], colores[n])) for n in orden]
capas[orden.index("cabeza") + 1 : orden.index("cabeza") + 1] = list(detalles.items())

xml = [f'<?xml version="1.0" encoding="UTF-8"?>\n<image version="0.0.3" w="{W}" h="{H}">\n <stack>']
archivos = []
for i, (nombre, a) in enumerate(reversed(capas)):
    buf = io.BytesIO()
    Image.fromarray(a, "RGBA").save(buf, "PNG")
    archivos.append((f"data/{i:02}.png", buf.getvalue()))
    xml.append(f'  <layer name="{nombre}" src="data/{i:02}.png" x="0" y="0" opacity="1.0" visibility="visible"/>')
xml.append(" </stack>\n</image>\n")
with zipfile.ZipFile(AQUI / "personaje.ora", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr(zipfile.ZipInfo("mimetype"), "image/openraster")  # primero y sin comprimir
    z.writestr("stack.xml", "\n".join(xml))
    for nombre, datos in archivos:
        z.writestr(nombre, datos)

# Vista previa: todas las capas juntas, de abajo a arriba.
vista = Image.new("RGBA", (W, H), (246, 242, 234, 255))
for _, a in capas:
    vista.alpha_composite(Image.fromarray(a, "RGBA"))
vista.convert("RGB").save(AQUI / "personaje-capas.png")
print(f"{len(capas)} capas -> {AQUI / 'personaje.ora'}")
