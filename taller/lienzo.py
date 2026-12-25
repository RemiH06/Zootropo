"""Formas y capas de un dibujo hecho por código.

Un `Motivo` se dibuja por capas (de abajo a arriba, sin línea en el borde) y dice cómo
se infla cada pieza y qué se anima. `Pluma` dibuja en una capa con su propia escala.
Guardarlo como `.ora` y armar el proyecto es de `taller.proyecto`.
"""
import math

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from taller.paleta import rgb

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
    """La imagen de una pieza: todo el lienzo o, con `x0` y `y0`, solo una caja de él que
    empieza ahí (lo que se pinte afuera se pierde)."""

    def __init__(self, ancho, alto, x0=0, y0=0):
        self.ancho, self.alto, self.x0, self.y0 = ancho, alto, x0, y0
        self.im = Image.new("RGBA", (ancho * SS, alto * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.im)

    def forma(self, puntos, color):
        self.d.polygon([((x - self.x0) * SS, (y - self.y0) * SS) for x, y in puntos], fill=color)
        return self

    def linea(self, puntos, grueso, color, afinar=False):
        """Trazo redondo; con `afinar`, termina en punta."""
        n = len(puntos)
        for i in range(n - 1):
            (x0, y0), (x1, y1) = puntos[i], puntos[i + 1]
            m = max(2, int(math.hypot(x1 - x0, y1 - y0)))
            for k in range(m + 1):
                t = k / m
                r = grueso / 2 * (max(0.12, 1 - (i + t) / (n - 1)) if afinar else 1)
                x, y = x0 + (x1 - x0) * t - self.x0, y0 + (y1 - y0) * t - self.y0
                self.d.ellipse([(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color)
        return self

    def velo(self, puntos, color, fuerza, radio):
        """Mancha difusa que no se sale de lo ya pintado."""
        q = [((x - self.x0) * SS, (y - self.y0) * SS) for x, y in puntos]
        r = max(0.3, radio * SS)
        # Solo la caja de la mancha: en un lienzo grande, lo demás es tiempo perdido.
        x0, y0 = (max(0, int(min(p[k] for p in q) - 3 * r)) for k in (0, 1))
        x1, y1 = (min(self.im.size[k], int(max(p[k] for p in q) + 3 * r) + 1) for k in (0, 1))
        if x1 <= x0 or y1 <= y0:
            return self
        zona = self.im.crop((x0, y0, x1, y1))
        m = Image.new("L", zona.size, 0)
        ImageDraw.Draw(m).polygon([(x - x0, y - y0) for x, y in q], fill=round(255 * fuerza))
        m = m.filter(ImageFilter.GaussianBlur(r))
        alfa = zona.getchannel("A")
        zona.paste((rgb(color) if isinstance(color, str) else tuple(color)) + (255,), (0, 0) + zona.size, ImageChops.multiply(m, alfa))
        zona.putalpha(alfa)
        self.im.paste(zona, (x0, y0))
        return self

    def pixeles(self):
        """(capa, k, ox, oy): un punto (x, y) del dibujo cae en el pixel
        ((ox + x k) SS, (oy + y k) SS) de la imagen de la capa."""
        return self, 1.0, 0.0 - self.x0, 0.0 - self.y0

    def dentro(self, dibujar):
        """Lo que pinte `dibujar` solo se queda donde la capa ya tenía pintura."""
        alfa = self.im.getchannel("A")
        dibujar()
        self.im.putalpha(alfa)
        return self


class Motivo:
    def __init__(self, ancho, alto, duracion=5.0, escala=0.85, fondo="#16141c"):
        self.ancho, self.alto = ancho, alto
        self.duracion, self.escala, self.fondo = duracion, escala, fondo
        self.capas, self.piezas, self.volumen, self.pistas = [], {}, {}, []

    def pieza(self, nombre, justa=False, **ajustes):
        """`justa`: con `malla`, su imagen solo cubre la caja de la malla (8 px de más),
        que es lo único que se lee de ella. Un lienzo entero por pieza no cabe en memoria
        con treinta piezas."""
        caja = (self.ancho, self.alto)
        if justa:
            xs, ys, _ = zip(*ajustes["malla"]["vertices"])
            x0, y0 = math.floor(min(xs)) - 8, math.floor(min(ys)) - 8
            caja = (math.ceil(max(xs)) + 8 - x0, math.ceil(max(ys)) + 8 - y0, x0, y0)
        c = Capa(*caja)
        self.capas.append((nombre, c))
        self.piezas[nombre.replace(" ", "-")] = ajustes
        return c

    def detalle(self, nombre):
        """Se pega a la pieza que se dibujó justo antes."""
        c = Capa(self.ancho, self.alto)
        self.capas.append((f"detalle {nombre}", c))
        return c

    def anima(self, parametro, *claves, pieza=None, curva="ease-in-out"):
        ks = [{"t": t * self.duracion, "valor": v, "curva": curva} for t, v in claves]
        self.pistas.append({"parametro": parametro, **({"pieza": pieza} if pieza else {}), "keyframes": ks})


class Pluma:
    """Una capa vista con su propia escala: el mismo dibujo sirve de lejos y de cerca.
    `ky` estira en vertical aparte (una pierna más larga); los gruesos siguen a `k`."""

    def __init__(self, capa, k=1.0, ox=0.0, oy=0.0, ky=None):
        self.capa, self.k, self.ox, self.oy = capa, k, ox, oy
        self.ky = k if ky is None else ky

    def _a(self, puntos):
        return [(self.ox + x * self.k, self.oy + y * self.ky) for x, y in puntos]

    def forma(self, puntos, color):
        self.capa.forma(self._a(puntos), color)
        return self

    def linea(self, puntos, grueso, color, afinar=False):
        self.capa.linea(self._a(puntos), grueso * self.k, color, afinar)
        return self

    def velo(self, puntos, color, fuerza, radio):
        self.capa.velo(self._a(puntos), color, fuerza, radio * self.k)
        return self

    def dentro(self, dibujar):
        self.capa.dentro(dibujar)
        return self

    def pixeles(self):
        assert self.ky == self.k, "la mano no se estira"
        return self.capa, self.k, self.ox - self.capa.x0, self.oy - self.capa.y0


def previa(m, ruta, fondo="#d8c070"):
    """Las capas de un motivo apiladas como están en el dibujo, y al lado su silueta en
    negro."""
    im = Image.new("RGBA", (m.ancho * SS, m.alto * SS), (0, 0, 0, 0))
    for _, c in m.capas:
        im.alpha_composite(c.im, (c.x0 * SS, c.y0 * SS))
    im = im.resize((m.ancho, m.alto), Image.LANCZOS)
    negro = Image.new("RGBA", im.size, (0, 0, 0, 255))
    negro.putalpha(im.getchannel("A"))
    hoja = Image.new("RGBA", (2 * m.ancho, m.alto), fondo)
    hoja.alpha_composite(im)
    hoja.alpha_composite(negro, (m.ancho, 0))
    hoja.convert("RGB").save(ruta)
