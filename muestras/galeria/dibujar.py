"""Formas, capas y armado de dibujos hechos por código. Lo usan `retrato.py` y las
escenas de `muestras/escena/`.

Un `Motivo` se dibuja por capas (de abajo a arriba, sin línea en el borde) y dice cómo
se infla cada pieza y qué se anima. `escribir_ora` guarda sus capas en un `.ora`, como de
Krita. `escribir` hace el `.ora` y `ejemplos/galeria/<nombre>.zoo.json`, armado con
`zootropo importar`.
"""
import io
import json
import math
import subprocess
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
SALIDA = RAIZ / "ejemplos" / "galeria"
ZOOTROPO = RAIZ / "target" / "release" / "zootropo.exe"
SS = 2  # supermuestreo


def suave(puntos, pasos=10, cerrada=True):
    """Catmull-Rom por los puntos: con unos cuantos sale una forma orgánica."""
    n = len(puntos)
    salida = []
    for i in range(n if cerrada else n - 1):
        if cerrada:
            a, b, c, d = (puntos[(i + k) % n] for k in (-1, 0, 1, 2))
        else:
            a, b, c, d = (puntos[min(max(i + k, 0), n - 1)] for k in (-1, 0, 1, 2))
        for s in range(pasos):
            t = s / pasos
            salida.append(tuple(
                0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t
                       + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3)
                for k in (0, 1)))
    return salida if cerrada else salida + [puntos[-1]]


def girar(puntos, centro, grados):
    s, c = math.sin(math.radians(grados)), math.cos(math.radians(grados))
    return [(centro[0] + (x - centro[0]) * c - (y - centro[1]) * s,
             centro[1] + (x - centro[0]) * s + (y - centro[1]) * c) for x, y in puntos]


def elipse(cx, cy, rx, ry, n=48):
    return [(cx + rx * math.cos(2 * math.pi * i / n), cy + ry * math.sin(2 * math.pi * i / n)) for i in range(n)]


def bloque(x0, y0, x1, y1, r, n=8):
    """Rectángulo de esquinas redondas."""
    esquinas = [(x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)]
    return [(cx + r * math.cos(math.radians(a + 90 * k / n)), cy + r * math.sin(math.radians(a + 90 * k / n)))
            for cx, cy, a in esquinas for k in range(n + 1)]


def espejo(puntos, eje):
    return [(2 * eje - x, y) for x, y in reversed(puntos)]


class Capa:
    def __init__(self, ancho, alto, dx=0):
        self.dx = dx
        self.im = Image.new("RGBA", (ancho * SS, alto * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.im)

    def forma(self, puntos, color):
        self.d.polygon([((x + self.dx) * SS, y * SS) for x, y in puntos], fill=color)
        return self

    def linea(self, puntos, grueso, color, afinar=False):
        """Trazo redondo; con `afinar`, termina en punta."""
        n = len(puntos)
        puntos = [(x + self.dx, y) for x, y in puntos]
        for i in range(n - 1):
            (x0, y0), (x1, y1) = puntos[i], puntos[i + 1]
            m = max(2, int(math.hypot(x1 - x0, y1 - y0)))
            for k in range(m + 1):
                t = k / m
                r = grueso / 2 * (max(0.12, 1 - (i + t) / (n - 1)) if afinar else 1)
                x, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
                self.d.ellipse([(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color)
        return self

    def degradado(self, caja, arriba, abajo):
        x0, y0, x1, y1 = (v * SS for v in caja)
        for y in range(int(y0), int(y1)):
            t = (y - y0) / (y1 - y0)
            self.d.line([(x0, y), (x1, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(arriba, abajo)) + (255,))
        return self


class Motivo:
    def __init__(self, ancho, alto, duracion=5.0, escala=0.85, fondo="#16141c", dx=0):
        # `dx`: corre todo el dibujo a la derecha dentro del lienzo.
        self.ancho, self.alto, self.dx = ancho, alto, dx
        self.duracion, self.escala, self.fondo = duracion, escala, fondo
        self.capas, self.piezas, self.volumen, self.pistas = [], {}, {}, []

    def pieza(self, nombre, **ajustes):
        c = Capa(self.ancho, self.alto, self.dx)
        if "pivote" in ajustes:
            ajustes["pivote"] = [ajustes["pivote"][0] + self.dx, ajustes["pivote"][1]]
        self.capas.append((nombre, c))
        self.piezas[nombre.replace(" ", "-")] = ajustes
        return c

    def detalle(self, nombre):
        """Se pega a la pieza que se dibujó justo antes."""
        c = Capa(self.ancho, self.alto, self.dx)
        self.capas.append((f"detalle {nombre}", c))
        return c

    def anima(self, parametro, *claves, pieza=None, curva="ease-in-out"):
        ks = [{"t": t * self.duracion, "valor": v, "curva": curva} for t, v in claves]
        self.pistas.append({"parametro": parametro, **({"pieza": pieza} if pieza else {}), "keyframes": ks})


def recortar(m):
    """(nombre, [x, y], PNG) de cada capa, de abajo a arriba y al tamaño del lienzo."""
    salida = []
    for nombre, c in m.capas:
        im = c.im.resize((m.ancho, m.alto), Image.LANCZOS)
        caja = im.getbbox()
        if m.piezas.get(nombre.replace(" ", "-"), {}).get("completa"):
            im, caja = im.convert("RGB"), (0, 0, m.ancho, m.alto)
        buf = io.BytesIO()
        im.crop(caja).save(buf, "PNG", optimize=True)
        salida.append((nombre, list(caja[:2]), buf.getvalue()))
    return salida


def escribir_ora(ora, m, capas):
    """`capas`: las de `recortar`. En el archivo van de arriba a abajo, como en Krita."""
    xml = [f'<?xml version="1.0" encoding="UTF-8"?>\n<image version="0.0.3" w="{m.ancho}" h="{m.alto}">\n <stack>']
    archivos = []
    for i, (nombre, (x, y), png) in enumerate(reversed(capas)):
        archivos.append((f"data/{i:02}.png", png))
        xml.append(f'  <layer name="{nombre}" src="data/{i:02}.png" x="{x}" y="{y}" visibility="visible"/>')
    fecha = (2026, 12, 15, 0, 0, 0)  # fija: el mismo dibujo da el mismo archivo
    with zipfile.ZipFile(ora, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", fecha), "image/openraster")
        for n, datos in [("stack.xml", "\n".join(xml + [" </stack>\n</image>\n"]).encode())] + archivos:
            z.writestr(zipfile.ZipInfo(n, fecha), datos, zipfile.ZIP_DEFLATED)


def escribir(nombre, m):
    ora = AQUI / f"{nombre}.ora"
    escribir_ora(ora, m, recortar(m))
    ruta = SALIDA / f"{nombre}.zoo.json"
    SALIDA.mkdir(parents=True, exist_ok=True)
    ruta.unlink(missing_ok=True)
    subprocess.run([str(ZOOTROPO), "importar", str(ora), "-o", str(ruta), "--duracion", str(m.duracion)], check=True, stdout=subprocess.DEVNULL)
    p = json.loads(ruta.read_text(encoding="utf-8"))
    p["fondo"] = m.fondo
    capa = p["escenas"][0]["tomas"][0]["capas"][0]
    capa["parametros"]["escala"] = m.escala
    capa["volumen"].update(m.volumen)
    if m.pistas:
        capa["pistas"] = m.pistas
    usadas = set()
    for q in capa["volumen"]["piezas"]:
        if not q.get("detalle"):
            ajustes = m.piezas[q["id"]]
            usadas.add(q["id"])
            # El padre es el que se dijo, o ninguno: la profundidad a mano manda.
            q.pop("padre", None)
            q.update(ajustes)
    assert usadas == set(m.piezas), set(m.piezas) - usadas
    ruta.write_text(json.dumps(p, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{nombre}: {len(m.capas)} capas")
