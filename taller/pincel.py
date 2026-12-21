"""Pinceles sobre una capa: trazo con cuerpo, parche de piel y dos pinceles de pelo
(`mechon`, con hebras, y `mechones`, en bloques). La veladura es `Capa.velo`."""
import math

from PIL import ImageChops

from taller.lienzo import suave
from taller.paleta import mezcla


def parche(capa, piel, mascara):
    """La piel limpia con la orilla difusa. Se copia entera y la máscara va en el alfa:
    mezclada con una capa vacía, la orilla saldría gris."""
    capa.im.paste(piel, (0, 0))
    capa.im.putalpha(ImageChops.multiply(mascara, piel.getchannel("A")))


def trazo(capa, puntos, grueso, color, perfil=lambda t: math.sin(math.pi * t) ** 0.6, pasos=14):
    """Línea con cuerpo: el ancho sigue `perfil` (por omisión, fina en las dos puntas)."""
    p = suave(puntos, pasos, cerrada=False)
    izq, der = [], []
    for i, (x, y) in enumerate(p):
        a, b = p[max(i - 1, 0)], p[min(i + 1, len(p) - 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        l = math.hypot(dx, dy) or 1
        r = grueso / 2 * max(perfil(i / (len(p) - 1)), 0.02)
        izq.append((x - dy / l * r, y + dx / l * r))
        der.append((x + dy / l * r, y - dx / l * r))
    capa.forma(izq + der[::-1], color)


def mechon(capa, puntos, ancho, tonos, azar, hebras=9):
    """Un mechón con cuerpo que acaba en punta, y sus hebras encima."""
    oscuro, medio, claro = tonos
    def cuerpo(t):
        return min(1, 0.45 + 2.2 * t) * (1 - t ** 2.6)
    trazo(capa, puntos, ancho + 5, oscuro, cuerpo)
    trazo(capa, puntos, ancho, mezcla(medio, oscuro, azar.uniform(0, 0.45)), cuerpo)
    p = suave(puntos, 12, cerrada=False)
    for _ in range(hebras):
        lado = azar.uniform(-0.42, 0.42)
        a, b = sorted((azar.uniform(0, 0.55), azar.uniform(0.45, 0.97)))
        q = []
        for i in range(int(a * (len(p) - 1)), int(b * (len(p) - 1)) + 1, 6):
            x0, y0 = p[max(i - 1, 0)]
            x1, y1 = p[min(i + 1, len(p) - 1)]
            l = math.hypot(x1 - x0, y1 - y0) or 1
            r = lado * ancho * cuerpo(i / (len(p) - 1))
            q.append((p[i][0] - (y1 - y0) / l * r, p[i][1] + (x1 - x0) / l * r))
        if len(q) > 2:
            tono = mezcla(medio, claro, azar.uniform(0.25, 1)) if azar.random() < 0.55 else mezcla(medio, oscuro, azar.uniform(0.4, 1))
            trazo(capa, q, azar.uniform(1.6, 4.5), tono, pasos=6)


def perfil_mechon(t):
    """El ancho de un mechón en bloque, de la raíz a la punta."""
    return min(1, 0.5 + 2.4 * t) * (1 - t ** 2.1)


def mechones(capa, lista, tonos, azar):
    """Pelo en bloques con punta, no hebra por hebra: cada uno con su lado claro.
    `lista`: (puntos, ancho) de cada bloque."""
    oscuro, medio, claro = tonos
    perfil = perfil_mechon
    for puntos, ancho in lista:
        trazo(capa, puntos, ancho + 9, oscuro, perfil)
        trazo(capa, puntos, ancho, medio, perfil)
        for k in range(3):
            d = azar.uniform(-0.3, 0.3) * ancho
            q = [(x + d * (1 - i / len(puntos)), y + d * 0.5) for i, (x, y) in enumerate(puntos)]
            trazo(capa, q, azar.uniform(4, 10), mezcla(medio, claro, azar.uniform(0.3, 1)), pasos=8)
